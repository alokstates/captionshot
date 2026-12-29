"""Windows only: opens the installed Chrome and Edge and checks that the window chooser finds the
page inside each one, below the tabs and address bar.

Run:  py tests\\check_browsers.py
"""
import os
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import captionshot as cs  # noqa: E402

BROWSERS = {"Chrome": r"Google\Chrome\Application\chrome.exe", "Edge": r"Microsoft\Edge\Application\msedge.exe"}


def find_page(before):
    """(page, window) for a browser window that wasn't there before, or None."""
    now = cs.visible_windows()
    for page, window in zip(now, now[1:]):
        inside = page[0] >= window[0] and page[2] <= window[2] and page[3] <= window[3]
        if page not in before and window not in before and inside and page[1] - window[1] >= 40:
            return page, window


def main():
    cs.user32.SetProcessDPIAware()
    failed = checked = 0
    for name, rel in BROWSERS.items():
        roots = [os.environ.get(v, "") for v in ("ProgramFiles", "ProgramFiles(x86)", "LocalAppData")]
        exe = next((p for p in (os.path.join(r, rel) for r in roots) if os.path.exists(p)), None)
        if not exe:
            print("SKIP", name, "is not installed")
            continue
        checked += 1
        before = cs.visible_windows()
        proc = subprocess.Popen([exe, f"--user-data-dir={tempfile.mkdtemp()}", "--no-first-run",
                                 "--no-default-browser-check", "--window-position=40,40",
                                 "--window-size=900,650", "data:text/html,<h1>CaptionShot</h1>"])
        found, end = None, time.time() + 40
        while not found and time.time() < end:
            time.sleep(1)
            found = find_page(before)
        print("PASS" if found else "FAIL", name, found or cs.visible_windows())
        failed += not found
        subprocess.run(["taskkill", "/F", "/T", "/PID", str(proc.pid)], capture_output=True)
        time.sleep(2)
    return 1 if failed or not checked else 0


if __name__ == "__main__":
    sys.exit(main())
