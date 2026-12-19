"""Run after tools/movies.py. Exercise the real Win32 message loop."""
import ctypes as c
from ctypes import wintypes as wt
import os
from pathlib import Path
import subprocess
import sys
import time

u = c.windll.user32
u.SetProcessDPIAware()
log = Path("target/video.log").resolve()
log.write_text("")
exe = sys.argv[1] if len(sys.argv)>1 else "target/full/voyager.exe"
p = subprocess.Popen([exe, Path("target/movies/Vídeo 01.mp4").resolve()],
                     env=dict(os.environ, VP_LOG=str(log)))
handles = []

def find(h, _):
    pid = wt.DWORD()
    u.GetWindowThreadProcessId(h, c.byref(pid))
    if pid.value == p.pid and u.IsWindowVisible(h):
        handles.append(h)
    return True

def key(k):
    u.PostMessageW(h, 256, k, 0)
    time.sleep(.35)

class GuiThreadInfo(c.Structure):
    _fields_ = [("size", wt.DWORD), ("flags", wt.DWORD),
                ("active", wt.HWND), ("focus", wt.HWND), ("capture", wt.HWND),
                ("menu", wt.HWND), ("move", wt.HWND), ("caret", wt.HWND),
                ("rect", wt.RECT)]

def drag(offset, bottom, dx, dy, expect_capture):
    x = int(r.right/2 + offset*d)
    y = int(r.bottom - bottom*d)
    dest = int(x+dx*d) + (int(y+dy*d) << 16)
    u.PostMessageW(h, 513, 1, x + (y << 16))
    time.sleep(.15)
    info = GuiThreadInfo()
    info.size = c.sizeof(info)
    assert u.GetGUIThreadInfo(u.GetWindowThreadProcessId(h, None), c.byref(info))
    u.PostMessageW(h, 512, 1, dest)
    u.PostMessageW(h, 514, 0, dest)
    time.sleep(.15)
    assert (info.capture == h) == expect_capture, (offset, bottom, info.capture)

def click(offset):
    x = int(r.right/2 + offset*d)
    y = int(r.bottom - 100*d)
    u.PostMessageW(h, 512, 0, x+y*65536)
    time.sleep(.08)
    u.PostMessageW(h, 513, 1, x+y*65536)
    u.PostMessageW(h, 514, 0, x+y*65536)
    time.sleep(1.2)
    assert p.poll() is None

try:
    time.sleep(1.8)
    u.EnumWindows(c.WINFUNCTYPE(c.c_bool, wt.HWND, wt.LPARAM)(find), 0)
    h = handles[0]
    assert "content," in log.read_text()
    key(32)
    log.write_text("")
    time.sleep(.5)
    assert log.read_text().count("frame,") < 4
    r = wt.RECT()
    u.GetClientRect(h, c.byref(r))
    d = u.GetDpiForWindow(h)/96.
    # The glass must ignore dragging. Both sliders must still capture the mouse.
    drag(94, 100, -60, -125, False)
    drag(-165, 100, 25, 0, True)
    drag(0, 61, -150, 0, True)
    key(39)
    key(32)
    time.sleep(.5)
    assert log.read_text().count("frame,") > 6
    click(180)
    click(142)
    key(122)
    key(27)
    assert p.poll() is None and "video_error" not in log.read_text()
    print("MP4 OK", log.read_text().count("frame,"), "frames")
finally:
    p.terminate()
    p.wait()
