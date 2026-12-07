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
