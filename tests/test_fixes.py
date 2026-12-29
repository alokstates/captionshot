"""Checks for the 9 bug fixes that can run without a real screen.

Run:  python tests/test_fixes.py
Uses Qt's offscreen platform (no windows on screen, no GPU), and never writes the real
settings file (save_settings is replaced by a recorder).
"""
import os
import sys
import traceback

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))

import captionshot as cs  # noqa: E402
from PySide6.QtCore import QPoint, QPointF, QRect, Qt, QEvent  # noqa: E402
from PySide6.QtGui import QColor, QGuiApplication, QMouseEvent, QPixmap  # noqa: E402
from PySide6.QtWidgets import QApplication  # noqa: E402

app = QApplication.instance() or QApplication(sys.argv)
cs.load_fonts()
saved = []
cs.save_settings = lambda s: saved.append(dict(s))   # never touch the user's settings file


class Ctl:
    """Minimal stand-in for the Controller (no tray, no hotkey)."""
    def __init__(self):
        self.settings = dict(cs.DEFAULTS, sizes=dict(cs.DEFAULTS["sizes"]))
        self.overlay, self.session, self.composer, self.collect_bar, self.bulk = None, [], None, None, False
        self.overall_text = ""
        self._toasts = []
    def toast(self, *a, **k): pass
    def notify(self, *a, **k): pass
    def pause_collection(self): pass
    def open_composer(self): pass
    def hide_collect_bar(self): pass


def overlay(edit_index=None):
    scr = QGuiApplication.primaryScreen()
    pm = QPixmap(scr.geometry().size())
    pm.fill(QColor("#888888"))
    ov = cs.Overlay(Ctl(), scr, pm, "stamp", edit_index=edit_index)
    ov.sel, ov.state = QRect(200, 150, 400, 300), "ready"
    return ov


def mouse(ov, kind, x, y, buttons=Qt.LeftButton):
    btn = Qt.LeftButton if kind != QEvent.MouseMove else Qt.NoButton
    e = QMouseEvent(kind, QPointF(x, y), QPointF(x, y), btn, buttons, Qt.NoModifier)
    {QEvent.MouseButtonPress: ov.mousePressEvent, QEvent.MouseMove: ov.mouseMoveEvent,
     QEvent.MouseButtonRelease: ov.mouseReleaseEvent}[kind](e)


def test_bug5_save_as_suggests_a_file_name_when_folder_is_missing():
    p = cs.suggest_save_path(r"C:\no\such\folder\for\captionshot", "Login button broken")
    assert p.lower().endswith(".cs.png"), p
    assert os.path.dirname(p) == os.path.expanduser("~"), p


def test_bug7_outer_half_of_a_handle_resizes():
    ov = overlay()
    br = ov.sel.bottomRight()
    mouse(ov, QEvent.MouseButtonPress, br.x() + 5, br.y() + 5)    # outside the box, on the knob
    assert ov.drag == "br", ov.drag


def test_bug8_click_outside_keeps_the_box():
    ov = overlay()
    before = QRect(ov.sel)
    mouse(ov, QEvent.MouseButtonPress, 50, 50)
    assert ov.drag == "pending" and ov.state == "ready", (ov.drag, ov.state)
    mouse(ov, QEvent.MouseButtonRelease, 50, 50, Qt.NoButton)
    assert ov.sel == before and ov.state == "ready"


def test_bug8_drag_outside_starts_a_new_box():
    ov = overlay()
    mouse(ov, QEvent.MouseButtonPress, 50, 50)
    mouse(ov, QEvent.MouseMove, 150, 120, Qt.LeftButton)
    assert ov.drag == "new" and ov.sel == QRect(QPoint(50, 50), QPoint(150, 120)).normalized(), (ov.drag, ov.sel)


def test_bug8_editing_never_replaces_the_area():
    ov = overlay(edit_index=0)
    before = QRect(ov.sel)
    mouse(ov, QEvent.MouseButtonPress, 50, 50)
    mouse(ov, QEvent.MouseMove, 150, 120, Qt.LeftButton)
    mouse(ov, QEvent.MouseButtonRelease, 150, 120, Qt.NoButton)
    assert ov.sel == before, ov.sel


def test_bug2_kept_shot_keeps_its_own_size():
    pm = QPixmap(1000, 600)
    pm.setDevicePixelRatio(2.0)                       # a 500x300 logical screen at 200 %
    pm.fill(QColor("#336699"))
    shot = cs.Shot(pm, None, QRect(10, 10, 100, 50), [], "", "", {}, "#e53935")
    assert (shot.logical_size().width(), shot.logical_size().height()) == (500, 300)
    img = shot.image()
    assert (img.width(), img.height()) == (200, 100), (img.width(), img.height())
    ctl = Ctl()
    ctl.session = [shot]                              # its monitor (None) is not connected
    cs.Controller.edit_shot(ctl, 0)
    g = ctl.overlay.geometry()
    assert (g.width(), g.height()) == (500, 300), g


def test_bug3_composer_hindi_toggle_is_saved():
    ctl = Ctl()
    pm = QPixmap(400, 300)
    pm.fill(QColor("#ffffff"))
    ctl.session = [cs.Shot(pm, None, QRect(0, 0, 200, 100), [], "a", "", {}, "#e53935")]
    c = cs.Composer(ctl)
    saved.clear()
    c.toggle_hindi(True)
    assert ctl.settings["hindi_mode"] is True and saved and saved[-1]["hindi_mode"] is True


def test_bug4_caption_for_all_survives_closing_the_composer():
    ctl = Ctl()
    pm = QPixmap(400, 300)
    pm.fill(QColor("#ffffff"))
    ctl.session = [cs.Shot(pm, None, QRect(0, 0, 200, 100), [], "a", "", {}, "#e53935")]
    c = cs.Composer(ctl)
    c.overall.setPlainText("Fix both cards before Friday")
    c.close()
    assert ctl.overall_text == "Fix both cards before Friday", ctl.overall_text
    c2 = cs.Composer(ctl)
    assert c2.overall.toPlainText() == "Fix both cards before Friday"


def test_bug6_toasts_stack_upward():
    ctl = Ctl()
    scr = QGuiApplication.primaryScreen()
    cs.Controller.toast(ctl, "first", scr)
    cs.Controller.toast(ctl, "second", scr)
    a, b = ctl._toasts
    assert b.y() < a.y() and b.geometry().bottom() - 20 < a.geometry().top() + 8, (a.geometry(), b.geometry())




def test_full_screen_shot_caption_opens_on_screen():
    """A shot as big as the screen has no room outside it: the chat button must still open the
    caption, inside the shot and fully on screen."""
    ov = overlay()
    ov.resize(QGuiApplication.primaryScreen().geometry().size())
    ov.sel = ov.rect()
    ov.caption_open = True
    ov.show_widgets(True)
    assert not ov.caption_open and not ov.bubble.isHidden()       # starts folded, as before
    ov.expand_caption()
    assert ov.caption_open and not ov.caption.isHidden(), (ov.caption_open, ov.caption_place)
    for w in (ov.caption, ov.stamp, ov.actions):
        assert ov.rect().contains(w.geometry()), (w, w.geometry(), ov.rect())
    ov.caption.setPlainText("A long note " * 60)                  # growing text stays on screen
    ov.layout_widgets()
    assert ov.caption_open and ov.rect().contains(ov.actions.geometry()), ov.actions.geometry()
    ov.collapse_caption()                                          # click on the shot: folds again
    assert not ov.caption_open


def test_no_stray_caption_card_when_capture_opens():
    """Pressing the hotkey must show only the shot: the caption's white card stays hidden until a
    selection places it (it used to show as a small white pill in the top-left corner)."""
    ov = overlay()
    ov.sel, ov.state = QRect(), "idle"         # as the hotkey opens it: nothing selected yet
    ov.show()
    QApplication.processEvents()
    assert ov.state == "idle" and ov.card.isHidden(), ov.card.geometry()
    ov.close()


def chooser(windows=((100, 100, 500, 400, False), (50, 50, 700, 500, False), (0, 560, 800, 600, True))):
    """A fresh capture (front window, a bigger one behind it, the taskbar), hotkey pressed again."""
    scr = QGuiApplication.primaryScreen()
    pm = QPixmap(scr.geometry().size())
    pm.fill(QColor("#888888"))
    ctl = Ctl()
    ov = ctl.overlay = cs.Overlay(ctl, scr, pm, "stamp", windows=windows)
    cs.Controller.capture(ctl)
    assert ov.picking and ov.state == "idle"
    return ov


def click(ov, x, y):
    mouse(ov, QEvent.MouseButtonPress, x, y)
    mouse(ov, QEvent.MouseButtonRelease, x, y, Qt.NoButton)


def test_hotkey_again_picks_the_window_under_the_pointer():
    for (x, y), want in (((200, 200), QRect(100, 100, 400, 300)),      # the front one wins
                         ((600, 450), QRect(50, 50, 650, 450)),
                         ((400, 580), None), ((780, 20), None)):       # taskbar, wallpaper: all
        ov = chooser()
        mouse(ov, QEvent.MouseMove, x, y, Qt.NoButton)
        assert ov.pick == (want or ov.rect()), ov.pick
        assert not ov.grab().isNull()
        click(ov, x, y)
        assert ov.state == "ready" and ov.sel == (want or ov.rect()), (ov.state, ov.sel)
        cs.Controller.capture(ov.ctl)                                  # selected: hotkey keeps it
        assert ov.state == "ready" and ov.sel == (want or ov.rect())


def test_browser_page_wins_over_its_window_and_the_toolbar_takes_the_window():
    page, window = QRect(100, 200, 600, 300), QRect(100, 80, 600, 420)
    for y, want in ((350, page), (120, window)):
        ov = chooser(windows=((100, 200, 700, 500, False), (100, 80, 700, 500, False)))
        click(ov, 300, y)
        assert ov.sel == want, (y, ov.sel)


def test_hotkey_a_third_time_returns_to_the_crosshair():
    ov = chooser()
    cs.Controller.capture(ov.ctl)
    assert not ov.picking
    click(ov, 200, 200)
    assert ov.state == "idle" and ov.sel.isNull()


def test_dragging_in_the_chooser_still_selects_freely():
    ov = chooser()
    mouse(ov, QEvent.MouseButtonPress, 200, 200)
    mouse(ov, QEvent.MouseMove, 320, 290, Qt.LeftButton)
    mouse(ov, QEvent.MouseButtonRelease, 320, 290, Qt.NoButton)
    assert ov.state == "ready" and ov.sel == QRect(QPoint(200, 200), QPoint(320, 290)), ov.sel


def test_window_areas_on_a_scaled_second_monitor():
    bounds = QRect(0, 0, 1280, 720)                                    # 1920x1080 at 150 %
    got = cs.windows_on_screen([(1921, 1, 2220, 301, False), (0, 0, 1900, 1000, False),
                                (1800, 900, 2070, 1200, False)], QPoint(1920, 0), 1.5, bounds)
    assert [a for a, _ in got] == [QRect(1, 1, 199, 199), QRect(0, 600, 100, 120)], got


def test_update_version_and_checksum_parsing():
    assert cs.version_tuple("v2.2.0") == (2, 2, 0) and cs.version_tuple("2.10") == (2, 10, 0)
    assert cs.version_tuple("v2.2.0-beta") is None and cs.version_tuple("") is None
    assert cs.version_tuple("v2.10.0") > cs.version_tuple("2.9.9")
    h = "ab" * 32
    sums = f"{'cd' * 32}  other.exe\n{h}  {cs.UPDATE_ASSET}\n"
    assert cs.sha256_from_sums(sums, cs.UPDATE_ASSET) == h
    assert cs.sha256_from_sums("nothing here", cs.UPDATE_ASSET) is None


def _fake_github(tag, installer, sums_for=None):
    """A local stand-in for GitHub: release JSON, the installer and SHA256SUMS.txt."""
    import hashlib, http.server, json as _json, threading as _th
    files = {}

    class H(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            body = files.get(self.path)
            self.send_response(200 if body is not None else 404)
            self.send_header("Content-Length", str(len(body or b"")))
            self.end_headers()
            self.wfile.write(body or b"")

        def log_message(self, *a):
            pass

    srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H)
    base = f"http://127.0.0.1:{srv.server_address[1]}"
    dl = base + "/dl/"
    digest = hashlib.sha256(sums_for if sums_for is not None else installer).hexdigest()
    files["/api"] = _json.dumps({"tag_name": tag, "assets": [
        {"name": cs.UPDATE_ASSET, "browser_download_url": dl + cs.UPDATE_ASSET},
        {"name": cs.UPDATE_SUMS, "browser_download_url": dl + cs.UPDATE_SUMS}]}).encode()
    files["/dl/" + cs.UPDATE_ASSET] = installer
    files["/dl/" + cs.UPDATE_SUMS] = f"{digest}  {cs.UPDATE_ASSET}\n".encode()
    _th.Thread(target=srv.serve_forever, daemon=True).start()
    return srv, base, dl


def _run_updater(tag, installer, sums_for=None, download=True):
    from PySide6.QtCore import QEventLoop, QTimer
    srv, base, dl = _fake_github(tag, installer, sums_for)
    old = cs.UPDATE_DL, cs.can_self_update
    cs.UPDATE_DL, cs.can_self_update = dl, (lambda: True)
    try:
        u = cs.Updater(api=base + "/api")
        seen = []
        loop = QEventLoop()

        def on(kind, text):
            seen.append(kind)
            if kind == "available" and download:
                u.download()
            elif kind in ("latest", "ready", "error") or (kind == "available" and not download):
                loop.quit()
        u.changed.connect(on)
        QTimer.singleShot(15000, loop.quit)
        u.check()
        loop.exec()
        return u, seen
    finally:
        cs.UPDATE_DL, cs.can_self_update = old
        srv.shutdown()


def test_update_downloads_and_verifies_a_newer_release():
    blob = os.urandom(300_000)
    u, seen = _run_updater("v99.0.0", blob)
    assert seen[-1] == "ready", seen
    with open(u.path, "rb") as f:
        assert f.read() == blob
    assert u.path.endswith("CaptionShot-Setup-99.0.0.exe"), u.path
    os.remove(u.path)


def test_update_refuses_a_download_that_fails_its_checksum():
    u, seen = _run_updater("v99.0.0", b"tampered", sums_for=b"original")
    assert seen[-1] == "error", seen


def test_update_same_or_older_release_is_latest():
    for tag in (f"v{cs.APP_VERSION}", "v2.0.0"):
        u, seen = _run_updater(tag, b"x")
        assert seen[-1] == "latest", (tag, seen)


def test_update_ignores_downloads_from_other_hosts():
    """Asset links must point at the project's own GitHub releases, or Update opens the web page."""
    from PySide6.QtCore import QEventLoop, QTimer
    srv, base, dl = _fake_github("v99.0.0", b"x")
    try:
        u = cs.Updater(api=base + "/api")          # cs.UPDATE_DL is still github.com
        loop = QEventLoop()
        seen = []
        u.changed.connect(lambda k, t: (seen.append(k), loop.quit() if k != "busy" else None))
        QTimer.singleShot(15000, loop.quit)
        u.check()
        loop.exec()
        assert seen[-1] == "available" and u.asset_url is None and u.sums_url is None, (seen, u.asset_url)
    finally:
        srv.shutdown()


def test_settings_shows_the_update_row():
    d = cs.SettingsDialog(Ctl())
    assert d.upd_btn.text() == "Check for updates" and cs.APP_VERSION in d.upd_lbl.text()
    d._update_state("available", "Version 99.0.0 is ready to install.")
    assert d.upd_btn.objectName() == "primary" and d.upd_btn.isEnabled()
    d._update_state("progress", "Downloading… 40%")
    assert not d.upd_btn.isEnabled()


if __name__ == "__main__":
    failed = 0
    for name, fn in list(globals().items()):
        if name.startswith("test_"):
            try:
                fn()
                print("PASS", name)
            except Exception:
                failed += 1
                print("FAIL", name)
                traceback.print_exc(limit=2)
    print(f"{failed} failed")
    sys.exit(1 if failed else 0)
