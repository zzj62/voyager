"""Windows regression test. Run on a free desktop with Python and Pillow."""
import ctypes as c
from ctypes import wintypes as wt
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

from PIL import Image, ImageGrab

user = c.windll.user32
user.SetProcessDpiAwarenessContext(c.c_void_p(-4))


class Monitor(c.Structure):
    _fields_ = [('size', wt.DWORD), ('bounds', wt.RECT), ('work', wt.RECT), ('flags', wt.DWORD)]


def rect(r):
    return r.left, r.top, r.right, r.bottom


def displays():
    work = []

    @c.WINFUNCTYPE(wt.BOOL, wt.HANDLE, wt.HDC, c.POINTER(wt.RECT), wt.LPARAM)
    def collect(monitor, dc, bounds, data):
        info = Monitor(c.sizeof(Monitor))
        assert user.GetMonitorInfoW(wt.HANDLE(monitor), c.byref(info))
        work.append(rect(info.work))
        return True

    assert user.EnumDisplayMonitors(None, None, collect, 0) and work
    return work


def find_window(proc):
    found = []

    @c.WINFUNCTYPE(wt.BOOL, wt.HWND, wt.LPARAM)
    def check(hwnd, data):
        pid = wt.DWORD()
        user.GetWindowThreadProcessId(hwnd, c.byref(pid))
        if pid.value == proc.pid and user.IsWindowVisible(hwnd):
            name = c.create_unicode_buffer(128)
            user.GetClassNameW(hwnd, name, len(name))
            if name.value == 'VistaPreviaNative':
                found.append(hwnd)
        return True

    for _ in range(160):
        user.EnumWindows(check, 0)
        if found:
            return found[0]
        assert proc.poll() is None
        time.sleep(.025)
    raise TimeoutError('Voyager did not open')


def geometry(hwnd):
    outer, client = wt.RECT(), wt.RECT()
    assert user.GetWindowRect(hwnd, c.byref(outer))
    assert user.GetClientRect(hwnd, c.byref(client))
    user.MapWindowPoints(hwnd, 0, c.byref(client), 2)
    return rect(outer), rect(client), user.GetDpiForWindow(hwnd), bool(user.IsZoomed(hwnd))


def check_zoom(hwnd, work):
    left, top, right, bottom = work
    x, y = (left + right) // 2, (top + bottom) // 2
    assert user.SetWindowPos(hwnd, wt.HWND(-1), x - 350, y - 180, 700, 360, 0)
    time.sleep(.35)
    normal = geometry(hwnd)
    scale = normal[2] / 96
    # Exercise Voyager's green maximize button, not an external window resize.
    button = round(64 * scale) | (round(30 * scale) << 16)
    user.PostMessageW(hwnd, 0x201, 1, button)
    time.sleep(.04)
    user.PostMessageW(hwnd, 0x202, 0, button)
    time.sleep(.45)
    maximized = geometry(hwnd)
    assert maximized[3] and maximized[1] == work, (maximized, work)

    def stripe():
        # Sample only the synthetic image. The inner stripe expands over
        # this point after five wheel steps and retreats on zoom out.
        px = x + 100
        assert user.WindowFromPoint(wt.POINT(px, y)) == hwnd
        image = ImageGrab.grab((px, y, px + 1, y + 1), include_layered_windows=True,
                               all_screens=True)
        return image.getpixel((0, 0))[0] > 160

    assert not stripe()
    for delta in (120, -120):
        for _ in range(5):
            user.PostMessageW(hwnd, 0x20A, (delta & 65535) << 16, (x & 65535) | ((y & 65535) << 16))
            time.sleep(.065)
            assert geometry(hwnd) == maximized, geometry(hwnd)
        time.sleep(.3)
        assert geometry(hwnd) == maximized
        assert stripe() == (delta > 0)
    user.PostMessageW(hwnd, 0x112, 0xF120, 0)  # SC_RESTORE
    time.sleep(.35)
    assert geometry(hwnd) == normal, (normal, geometry(hwnd))
    print('Zoom and restore OK', work, normal[2], 'DPI')


def main(exe):
    with tempfile.TemporaryDirectory(prefix='voyager-zoom-') as tmp:
        path = Path(tmp) / 'zoom.png'
        image = Image.new('RGB', (640, 300), '#105678')
        image.paste('#f4b662', (250, 0, 390, 300))
        image.save(path)
        env = dict(os.environ, LOCALAPPDATA=tmp, VP_LOG=str(Path(tmp) / 'events.csv'))
        proc = subprocess.Popen([exe, path], env=env)
        hwnd = None
        try:
            hwnd = find_window(proc)
            time.sleep(.35)
            for work in displays():
                check_zoom(hwnd, work)
        finally:
            if hwnd and proc.poll() is None:
                user.PostMessageW(hwnd, 0x10, 0, 0)
            try:
                proc.wait(3)
            except subprocess.TimeoutExpired:
                proc.terminate()
                proc.wait()


if __name__ == '__main__':
    main(Path(sys.argv[1] if len(sys.argv) > 1 else 'dist/voyager.exe').resolve())
