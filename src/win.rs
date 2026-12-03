//! Win32 glue: hotkey thread, screen capture, foreground forcing, window styles, registry,
//! single-instance mutex, key names and native alerts.
#![allow(clippy::missing_safety_doc)]

use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::HiDpi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

// ---------------------------------------------------------------- monitors and capture
/// A monitor in physical pixels, with its scale (1.0 = 96 dpi).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Monitor {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub scale: f32,
    pub work: (i32, i32, i32, i32), // work area x, y, w, h (physical)
}

pub fn cursor_pos() -> (i32, i32) {
    let mut p = POINT { x: 0, y: 0 };
    unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}

fn monitor_info(hm: HMONITOR) -> Option<Monitor> {
    unsafe {
        let mut mi: MONITORINFO = std::mem::zeroed();
        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(hm, &mut mi) == 0 {
            return None;
        }
        let (mut dx, mut dy) = (96u32, 96u32);
        if GetDpiForMonitor(hm, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) != 0 {
            dx = 96;
        }
        let r = mi.rcMonitor;
        let w = mi.rcWork;
        Some(Monitor {
            x: r.left,
            y: r.top,
            w: r.right - r.left,
            h: r.bottom - r.top,
            scale: dx.max(48) as f32 / 96.0,
            work: (w.left, w.top, w.right - w.left, w.bottom - w.top),
        })
    }
}

/// The monitor under the mouse pointer (or the primary one).
pub fn monitor_at_cursor() -> Monitor {
    let (x, y) = cursor_pos();
    unsafe {
        let hm = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTOPRIMARY);
        monitor_info(hm).unwrap_or(Monitor { x: 0, y: 0, w: 1920, h: 1080, scale: 1.0, work: (0, 0, 1920, 1040) })
    }
}

/// Every monitor (to find whether a kept shot's monitor still exists).
pub fn monitors() -> Vec<Monitor> {
    unsafe extern "system" fn cb(hm: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> windows_sys::core::BOOL {
        let v = unsafe { &mut *(data as *mut Vec<Monitor>) };
        if let Some(m) = monitor_info(hm) {
            v.push(m);
        }
        1
    }
    let mut v: Vec<Monitor> = Vec::new();
    unsafe { EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(cb), &mut v as *mut _ as LPARAM) };
    v
}

/// Capture one monitor as RGBA (physical pixels). None on failure.
pub fn capture(m: &Monitor) -> Option<image::RgbaImage> {
    unsafe {
        let screen = GetDC(std::ptr::null_mut());
        if screen.is_null() {
            return None;
        }
        let mem = CreateCompatibleDC(screen);
        let bmp = CreateCompatibleBitmap(screen, m.w, m.h);
        let old = SelectObject(mem, bmp as HGDIOBJ);
        let ok = BitBlt(mem, 0, 0, m.w, m.h, screen, m.x, m.y, SRCCOPY | CAPTUREBLT) != 0;
        SelectObject(mem, old);
        let mut out = None;
        if ok {
            let mut bi: BITMAPINFO = std::mem::zeroed();
            bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = m.w;
            bi.bmiHeader.biHeight = -m.h; // top-down
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            bi.bmiHeader.biCompression = BI_RGB as u32;
            let mut buf = vec![0u8; (m.w * m.h * 4) as usize];
            let lines = GetDIBits(mem, bmp, 0, m.h as u32, buf.as_mut_ptr() as *mut c_void, &mut bi, DIB_RGB_COLORS);
            if lines == m.h {
                for px in buf.chunks_exact_mut(4) {
                    px.swap(0, 2); // BGRA -> RGBA
                    px[3] = 255;
                }
                out = image::RgbaImage::from_raw(m.w as u32, m.h as u32, buf);
            }
        }
        DeleteObject(bmp as HGDIOBJ);
        DeleteDC(mem);
        ReleaseDC(std::ptr::null_mut(), screen);
        out
    }
}

// ---------------------------------------------------------------- foreground window
pub fn foreground_title() -> String {
    unsafe {
        let h = GetForegroundWindow();
        if h.is_null() {
            return String::new();
        }
        let n = GetWindowTextLengthW(h);
        if n <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; n as usize + 1];
        let got = GetWindowTextW(h, buf.as_mut_ptr(), n + 1);
        String::from_utf16_lossy(&buf[..got.max(0) as usize])
    }
}

/// Give a window keyboard focus even when another app owns the foreground.
pub fn force_foreground(hwnd: isize) {
    let hwnd = hwnd as HWND;
    unsafe {
        let fg = GetForegroundWindow();
        let fg_tid = if fg.is_null() { 0 } else { GetWindowThreadProcessId(fg, std::ptr::null_mut()) };
        let me = GetCurrentThreadId();
        let attached = fg_tid != 0 && fg_tid != me && AttachThreadInput(fg_tid, me, 1) != 0;
        BringWindowToTop(hwnd);
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);
        if attached {
            AttachThreadInput(fg_tid, me, 0);
        }
    }
}

/// Move/size a window to a physical rectangle and keep it above everything.
pub fn place_topmost(hwnd: isize, x: i32, y: i32, w: i32, h: i32) {
    unsafe {
        SetWindowPos(hwnd as HWND, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE);
    }
}


/// Floating bars and toasts: never take focus, no taskbar button; `click_through` lets the mouse pass.
pub fn make_floating(hwnd: isize, click_through: bool) {
    unsafe {
        let h = hwnd as HWND;
        let mut ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        ex |= (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST) as isize;
        ex &= !(WS_EX_APPWINDOW as isize);
        if click_through {
            ex |= (WS_EX_TRANSPARENT | WS_EX_LAYERED) as isize;
        }
        SetWindowLongPtrW(h, GWL_EXSTYLE, ex);
        SetWindowPos(h, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED);
    }
}

/// The overlay: tool window (no taskbar button, no Alt+Tab entry), topmost.
pub fn make_overlay(hwnd: isize) {
    unsafe {
        let h = hwnd as HWND;
        let mut ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        ex |= (WS_EX_TOOLWINDOW | WS_EX_TOPMOST) as isize;
        ex &= !(WS_EX_APPWINDOW as isize);
        SetWindowLongPtrW(h, GWL_EXSTYLE, ex);
    }
}

pub fn show_no_activate(hwnd: isize) {
    unsafe {
        ShowWindow(hwnd as HWND, SW_SHOWNOACTIVATE);
        SetWindowPos(hwnd as HWND, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
}

pub fn show(hwnd: isize) {
    unsafe {
        ShowWindow(hwnd as HWND, SW_SHOW);
    }
}

pub fn hide(hwnd: isize) {
    unsafe {
        ShowWindow(hwnd as HWND, SW_HIDE);
    }
}

pub fn is_visible(hwnd: isize) -> bool {
    unsafe { IsWindowVisible(hwnd as HWND) != 0 }
}


// ---------------------------------------------------------------- hotkey thread
pub const MOD_ALT_: u32 = 0x1;
pub const MOD_CONTROL_: u32 = 0x2;
pub const MOD_SHIFT_: u32 = 0x4;
pub const MOD_WIN_: u32 = 0x8;
const MOD_NOREPEAT_: u32 = 0x4000;

static HOTKEY_TID: AtomicU32 = AtomicU32::new(0);

/// Start (or restart) the hotkey listener. `on_event(true)` = pressed, `on_event(false)` = registration failed.
pub fn start_hotkey(vk: u32, mods: u32, on_event: impl Fn(bool) + Send + 'static) {
    stop_hotkey();
    let (ready_tx, ready_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || unsafe {
        let tid = GetCurrentThreadId();
        // Make sure the thread has a message queue before anyone posts to it.
        let mut msg: MSG = std::mem::zeroed();
        PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
        HOTKEY_TID.store(tid, Ordering::SeqCst);
        let ok = RegisterHotKey(std::ptr::null_mut(), 1, mods | MOD_NOREPEAT_, vk) != 0;
        let _ = ready_tx.send(());
        if !ok {
            on_event(false);
            let _ = HOTKEY_TID.compare_exchange(tid, 0, Ordering::SeqCst, Ordering::SeqCst);
            return;
        }
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if msg.message == WM_HOTKEY {
                AllowSetForegroundWindow(ASFW_ANY); // this thread received the input
                on_event(true);
            }
        }
        UnregisterHotKey(std::ptr::null_mut(), 1);
    });
    let _ = ready_rx.recv_timeout(std::time::Duration::from_secs(2));
}

pub fn stop_hotkey() {
    let tid = HOTKEY_TID.swap(0, Ordering::SeqCst);
    if tid != 0 {
        unsafe { PostThreadMessageW(tid, WM_QUIT, 0, 0) };
        // Give the thread a moment to unregister so a re-register of the same key succeeds.
        std::thread::sleep(std::time::Duration::from_millis(60));
    }
}

/// Human name for a key + modifiers, like "Ctrl+Shift+S" or "Print Screen".
pub fn key_name(vk: u32, mods: u32) -> String {
    let mut s = String::new();
    if mods & MOD_CONTROL_ != 0 {
        s.push_str("Ctrl+");
    }
    if mods & MOD_ALT_ != 0 {
        s.push_str("Alt+");
    }
    if mods & MOD_SHIFT_ != 0 {
        s.push_str("Shift+");
    }
    if mods & MOD_WIN_ != 0 {
        s.push_str("Win+");
    }
    let named = match vk {
        0x2C => Some("Print Screen".to_string()),
        0x13 => Some("Pause".to_string()),
        0x91 => Some("Scroll Lock".to_string()),
        0x70..=0x87 => Some(format!("F{}", vk - 0x6F)),
        0x30..=0x39 | 0x41..=0x5A => Some(((vk as u8) as char).to_string()),
        _ => None,
    };
    let name = named.unwrap_or_else(|| unsafe {
        let mut sc = MapVirtualKeyW(vk, MAPVK_VK_TO_VSC);
        // extended keys (arrows, Insert, Delete, Home, End, PgUp, PgDn) need the extended bit
        if matches!(vk, 0x21..=0x28 | 0x2D | 0x2E) {
            sc |= 0x100;
        }
        let mut buf = [0u16; 64];
        let n = GetKeyNameTextW(((sc as i32) << 16) as i32, buf.as_mut_ptr(), 64);
        if n > 0 { String::from_utf16_lossy(&buf[..n as usize]) } else { format!("Key {vk}") }
    });
    s.push_str(&name);
    s
}

// ---------------------------------------------------------------- key capture (Settings > hotkey)
// A low-level keyboard hook sees every key, including Print Screen, which windows often get only
// on release. It runs on its own thread with its own message loop (on iced's thread it got no
// calls), and tracks the modifiers from the hook's own events.
type KeyCb = Box<dyn Fn(u32, u32) -> bool + Send>;
static HOOK_CB: std::sync::Mutex<Option<KeyCb>> = std::sync::Mutex::new(None);
static HOOK_TID: AtomicU32 = AtomicU32::new(0);
static HOOK_MODS: AtomicU32 = AtomicU32::new(0);

fn mod_bit(vk: u32) -> u32 {
    match vk {
        0x11 | 0xA2 | 0xA3 => MOD_CONTROL_,
        0x10 | 0xA0 | 0xA1 => MOD_SHIFT_,
        0x12 | 0xA4 | 0xA5 => MOD_ALT_,
        0x5B | 0x5C => MOD_WIN_,
        _ => 0,
    }
}

unsafe extern "system" fn ll_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        if code == HC_ACTION as i32 {
            let k = &*(lp as *const KBDLLHOOKSTRUCT);
            let vk = k.vkCode;
            crate::app::log(&format!("hook key {vk:#x} wp={wp:#x}"));
            let down = wp == WM_KEYDOWN as usize || wp == WM_SYSKEYDOWN as usize;
            let bit = mod_bit(vk);
            if bit != 0 {
                if down {
                    HOOK_MODS.fetch_or(bit, Ordering::SeqCst);
                } else {
                    HOOK_MODS.fetch_and(!bit, Ordering::SeqCst);
                }
            } else if down {
                let mods = HOOK_MODS.load(Ordering::SeqCst);
                if let Some(cb) = HOOK_CB.lock().unwrap().as_ref() {
                    if cb(vk, mods) {
                        return 1; // swallow it: the key belongs to the picker
                    }
                }
            }
        }
        CallNextHookEx(std::ptr::null_mut(), code, wp, lp)
    }
}

/// Install the key-picker hook. The callback returns true to swallow the key.
pub fn start_key_hook(cb: impl Fn(u32, u32) -> bool + Send + 'static) {
    stop_key_hook();
    *HOOK_CB.lock().unwrap() = Some(Box::new(cb));
    let mut mods = 0;
    for (vk, bit) in [(0x11, MOD_CONTROL_), (0x10, MOD_SHIFT_), (0x12, MOD_ALT_), (0x5B, MOD_WIN_), (0x5C, MOD_WIN_)] {
        if is_key_down(vk) {
            mods |= bit;
        }
    }
    HOOK_MODS.store(mods, Ordering::SeqCst);
    std::thread::spawn(|| unsafe {
        let mut msg: MSG = std::mem::zeroed();
        PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
        HOOK_TID.store(GetCurrentThreadId(), Ordering::SeqCst);
        let module = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null());
        let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(ll_proc), module, 0);
        if hook.is_null() {
            crate::app::log(&format!("key hook failed: {}", GetLastError()));
            return;
        }
        crate::app::log("key hook installed");
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {}
        UnhookWindowsHookEx(hook);
        crate::app::log("key hook removed");
    });
}

pub fn stop_key_hook() {
    let tid = HOOK_TID.swap(0, Ordering::SeqCst);
    if tid != 0 {
        unsafe { PostThreadMessageW(tid, WM_QUIT, 0, 0) };
    }
    *HOOK_CB.lock().unwrap() = None;
}

// ---------------------------------------------------------------- registry
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const PRTSC_KEY: &str = r"Control Panel\Keyboard";
const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

fn reg_get_dword(path: &str, name: &str) -> Option<u32> {
    let (p, n) = (wide(path), wide(name));
    let mut v: u32 = 0;
    let mut sz = 4u32;
    let r = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, p.as_ptr(), n.as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(),
                     &mut v as *mut u32 as *mut c_void, &mut sz)
    };
    (r == 0).then_some(v)
}

fn reg_exists(path: &str, name: &str) -> bool {
    let (p, n) = (wide(path), wide(name));
    let r = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, p.as_ptr(), n.as_ptr(), RRF_RT_ANY, std::ptr::null_mut(),
                     std::ptr::null_mut(), std::ptr::null_mut())
    };
    r == 0
}

fn reg_open_write(path: &str) -> Result<HKEY, String> {
    let p = wide(path);
    let mut k: HKEY = std::ptr::null_mut();
    let r = unsafe {
        RegCreateKeyExW(HKEY_CURRENT_USER, p.as_ptr(), 0, std::ptr::null(), 0, KEY_SET_VALUE, std::ptr::null(),
                        &mut k, std::ptr::null_mut())
    };
    if r != 0 { Err(format!("Registry error {r} opening {path}")) } else { Ok(k) }
}

/// True when Windows sends Print Screen to Snipping Tool (the Windows 11 default).
pub fn prtsc_owned_by_snipping() -> bool {
    reg_get_dword(PRTSC_KEY, "PrintScreenKeyForSnippingEnabled").map(|v| v != 0).unwrap_or(true)
}

pub fn free_prtsc() -> Result<(), String> {
    let k = reg_open_write(PRTSC_KEY)?;
    let v: u32 = 0;
    let n = wide("PrintScreenKeyForSnippingEnabled");
    let r = unsafe { RegSetValueExW(k, n.as_ptr(), 0, REG_DWORD, &v as *const u32 as *const u8, 4) };
    unsafe { RegCloseKey(k) };
    if r != 0 { Err(format!("Registry error {r}")) } else { Ok(()) }
}

pub fn autostart_enabled() -> bool {
    reg_exists(RUN_KEY, "CaptionShot")
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    let k = reg_open_write(RUN_KEY)?;
    let n = wide("CaptionShot");
    let r = if on {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let cmd = wide(&format!("\"{}\"", exe.display()));
        unsafe { RegSetValueExW(k, n.as_ptr(), 0, REG_SZ, cmd.as_ptr() as *const u8, (cmd.len() * 2) as u32) }
    } else {
        let r = unsafe { RegDeleteValueW(k, n.as_ptr()) };
        if r == ERROR_FILE_NOT_FOUND { 0 } else { r }
    };
    unsafe { RegCloseKey(k) };
    if r != 0 { Err(format!("Registry error {r}")) } else { Ok(()) }
}

pub fn reduce_transparency() -> bool {
    reg_get_dword(PERSONALIZE, "EnableTransparency").map(|v| v == 0).unwrap_or(false)
}

pub fn system_dark() -> bool {
    reg_get_dword(PERSONALIZE, "AppsUseLightTheme").map(|v| v == 0).unwrap_or(false)
}

// ---------------------------------------------------------------- single instance
pub const MUTEX_NAME: &str = "Local\\CaptionShot_single_instance";

/// Returns false when another copy already holds the mutex. The handle is kept for the process' life.
pub fn single_instance() -> bool {
    let n = wide(MUTEX_NAME);
    unsafe {
        let h = CreateMutexW(std::ptr::null(), 0, n.as_ptr());
        let err = GetLastError();
        if h.is_null() {
            return true; // can't tell: don't block the user
        }
        err != ERROR_ALREADY_EXISTS
    }
}

// ---------------------------------------------------------------- misc
/// Native alert. Returns true when OK/Yes was chosen.
pub fn alert(title: &str, text: &str, confirm: bool) -> bool {
    let (t, x) = (wide(title), wide(text));
    let flags = MB_TOPMOST | MB_SETFOREGROUND | if confirm { MB_OKCANCEL | MB_ICONWARNING | MB_DEFBUTTON2 } else { MB_OK | MB_ICONINFORMATION };
    let r = unsafe { MessageBoxW(std::ptr::null_mut(), x.as_ptr(), t.as_ptr(), flags) };
    r == IDOK
}

pub fn open_folder(path: &std::path::Path) {
    let p = wide(&path.display().to_string());
    let op = wide("open");
    unsafe {
        ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), p.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL);
    }
}

pub fn is_key_down(vk: i32) -> bool {
    unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
}

/// Windows 11 rounded corners + system shadow for borderless bars, toasts and windows.
pub fn round_corners(hwnd: isize) {
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    let pref: u32 = 2; // DWMWCP_ROUND
    unsafe {
        DwmSetWindowAttribute(hwnd as HWND, 33 /* DWMWA_WINDOW_CORNER_PREFERENCE */, &pref as *const u32 as *const c_void, 4);
    }
}

pub fn move_window(hwnd: isize, x: i32, y: i32, w: i32, h: i32) {
    unsafe {
        SetWindowPos(hwnd as HWND, std::ptr::null_mut(), x, y, w, h, SWP_NOACTIVATE | SWP_NOZORDER);
    }
}

/// A Win32 window as a parent for native file dialogs (so they open above the overlay).
pub struct Parent(pub isize);

impl iced::window::raw_window_handle::HasWindowHandle for Parent {
    fn window_handle(&self) -> Result<iced::window::raw_window_handle::WindowHandle<'_>, iced::window::raw_window_handle::HandleError> {
        use iced::window::raw_window_handle::*;
        let nz = std::num::NonZeroIsize::new(self.0).ok_or(HandleError::Unavailable)?;
        let raw = RawWindowHandle::Win32(Win32WindowHandle::new(nz));
        Ok(unsafe { WindowHandle::borrow_raw(raw) })
    }
}

impl iced::window::raw_window_handle::HasDisplayHandle for Parent {
    fn display_handle(&self) -> Result<iced::window::raw_window_handle::DisplayHandle<'_>, iced::window::raw_window_handle::HandleError> {
        Ok(iced::window::raw_window_handle::DisplayHandle::windows())
    }
}
