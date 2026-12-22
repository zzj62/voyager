use super::*;
use std::os::windows::ffi::OsStringExt;
use windows::Win32::{
    Graphics::Dwm::DwmFlush,
    System::{DataExchange::*, Memory::*},
    UI::{Controls::Dialogs::*, Shell::*},
};

// Wait for composition away from the input thread. A draw can request at most
// one pending refresh. With no active spring the worker sleeps on recv().
pub fn animation_clock(hwnd: HWND) -> SyncSender<()> {
    let (tx, rx) = sync_channel(1);
    let window = hwnd.0 as usize;
    std::thread::spawn(move || {
        while rx.recv().is_ok() {
            let start = Instant::now();
            if unsafe { DwmFlush() }.is_err() || start.elapsed().as_micros() < 500 {
                // Some remote or noncomposited sessions return immediately.
                std::thread::sleep(std::time::Duration::from_millis(8));
            }
            if !unsafe { InvalidateRect(Some(HWND(window as _)), None, false) }.as_bool() {
                break;
            }
        }
    });
    tx
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub unsafe fn dialog(hwnd: HWND, save: bool) -> Option<PathBuf> {
    pick(hwnd, save, false)
}
pub unsafe fn pick(hwnd: HWND, save: bool, pdf: bool) -> Option<PathBuf> {
    let mut buf = vec![0; 32768];
    let mut o = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as _,
        hwndOwner: hwnd,
        lpstrFile: PWSTR(buf.as_mut_ptr()),
        nMaxFile: 32768,
        Flags: OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | if save {
                OFN_OVERWRITEPROMPT
            } else {
                OFN_FILEMUSTEXIST
            },
        lpstrFilter: if pdf {
            w!("PDF\0*.pdf\0\0")
        } else if save {
            w!("PNG\0*.png\0JPEG\0*.jpg\0\0")
        } else {
            w!("Imágenes, vídeos y PDF\0*.jpg;*.jpeg;*.jpe;*.jfif;*.jif;*.jfi;*.png;*.apng;*.bmp;*.dib;*.gif;*.ico;*.tif;*.tiff;*.webp;*.svg;*.psd;*.wdp;*.hdp;*.jxr;*.avif;*.heic;*.heif;*.hif;*.3fr;*.ari;*.arw;*.bay;*.cr2;*.cr3;*.crw;*.dcs;*.dcr;*.drf;*.dng;*.erf;*.fff;*.iiq;*.k25;*.kdc;*.mef;*.mos;*.mrw;*.nef;*.nrw;*.orf;*.ori;*.pef;*.raf;*.raw;*.rw2;*.rwl;*.sr2;*.srf;*.srw;*.x3f;*.pdf;*.mp4;*.m4v;*.mov;*.mkv;*.avi;*.wmv;*.webm;*.mpg;*.mpeg;*.3gp;*.3g2;*.m2ts;*.mts;*.asf\0Vídeos\0*.mp4;*.m4v;*.mov;*.mkv;*.avi;*.wmv;*.webm;*.mpg;*.mpeg;*.3gp;*.3g2;*.m2ts;*.mts;*.asf\0Todos\0*.*\0\0")
        },
        lpstrDefExt: if pdf {
            w!("pdf")
        } else if save {
            w!("png")
        } else {
            PCWSTR::null()
        },
        ..Default::default()
    };
    if (if save {
        GetSaveFileNameW(&mut o)
    } else {
        GetOpenFileNameW(&mut o)
    })
    .as_bool()
    {
        Some(std::ffi::OsString::from_wide(&buf[..buf.iter().position(|v| *v == 0)?]).into())
    } else {
        None
    }
}
pub unsafe fn copy(hwnd: HWND, s: &str) -> Result<()> {
    let v = wide(s);
    OpenClipboard(Some(hwnd))?;
    let r = (|| {
        EmptyClipboard()?;
        let m = GlobalAlloc(GMEM_MOVEABLE, v.len() * 2)?;
        let p = GlobalLock(m);
        if p.is_null() {
            return Err(Error::from_thread());
        }
        std::ptr::copy_nonoverlapping(v.as_ptr(), p.cast(), v.len());
        let _ = GlobalUnlock(m);
        SetClipboardData(13, Some(HANDLE(m.0)))?;
        Ok(())
    })();
    let _ = CloseClipboard();
    r
}
pub unsafe fn drops(h: HDROP) -> Vec<PathBuf> {
    let files = (0..DragQueryFileW(h, u32::MAX, None))
        .map(|i| {
            let mut b = vec![0; DragQueryFileW(h, i, None) as usize + 1];
            let n = DragQueryFileW(h, i, Some(&mut b));
            std::ffi::OsString::from_wide(&b[..n as usize]).into()
        })
        .collect();
    DragFinish(h);
    files
}
pub unsafe fn menu(hwnd: HWND, pdf: bool, dark: bool) -> usize {
    let Ok(m) = CreatePopupMenu() else { return 0 };
    for (id, s) in [
        (10, "Abrir…    Ctrl+O"),
        (11, "Exportar imagen…    Ctrl+Mayús+S"),
        (12, "Copiar ruta"),
        (81, "Copiar imagen"),
        (13, "Mostrar en el Explorador"),
        (14, "Imprimir original con Windows    Ctrl+P"),
        (15, "Reconocer y copiar texto"),
        (16, "Modo oscuro\tCtrl+D"),
        (17, "Interpolación lineal / píxeles"),
        (18, "Pantalla completa    F11"),
        (19, "Ajustar    Ctrl+0"),
        (20, "Tamaño real    Ctrl+1"),
        (21, "Girar    Ctrl+R"),
        (22, "Marcado"),
        (23, "Fondo de transparencia"),
        (24, "Anterior"),
        (25, "Siguiente"),
    ] {
        let flags = if id == 16 && dark {
            MF_CHECKED
        } else {
            MF_STRING
        };
        let _ = AppendMenuW(m, flags, id, &HSTRING::from(s));
    }
    if pdf {
        let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
        for (id, label) in [
            (59, "Índice del documento…"),
            (56, "Una página"),
            (57, "Desplazamiento continuo"),
            (58, "Dos páginas"),
            (50, "Buscar en PDF…    Ctrl+F"),
            (51, "Copiar texto de página    Ctrl+C"),
            (52, "Extraer página como PDF…"),
            (53, "Guardar PDF sin esta página…"),
            (54, "Combinar con otro PDF…"),
            (55, "Mover página al principio y guardar…"),
        ] {
            let _ = AppendMenuW(m, MF_STRING, id, &HSTRING::from(label));
        }
    }
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    let id = TrackPopupMenu(
        m,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        p.x,
        p.y,
        Some(0),
        hwnd,
        None,
    )
    .0;
    let _ = DestroyMenu(m);
    id as usize
}
pub unsafe fn print(hwnd: HWND, p: &std::path::Path) {
    if ShellExecuteW(
        Some(hwnd),
        w!("print"),
        &HSTRING::from(p.as_os_str()),
        None,
        None,
        SW_SHOW,
    )
    .0 as usize
        <= 32
    {
        alert(
            hwnd,
            "Windows no encontró una aplicación con la acción Imprimir para este formato.",
        )
    }
}
pub unsafe fn alert(hwnd: HWND, s: &str) {
    let _ = MessageBoxW(Some(hwnd), &HSTRING::from(s), w!("voyager"), MB_OK);
}
pub unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_NCCALCSIZE if w.0 != 0 => {
            if IsZoomed(h).as_bool() {
                let p = &mut *(l.0 as *mut NCCALCSIZE_PARAMS);
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as _,
                    ..Default::default()
                };
                if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi)
                    .as_bool()
                {
                    p.rgrc[0] = mi.rcWork
                }
            }
            return LRESULT(0);
        }
        WM_NCHITTEST => {
            let mut p = POINT {
                x: l.0 as i16 as i32,
                y: (l.0 >> 16) as i16 as i32,
            };
            let _ = ScreenToClient(h, &mut p);
            let mut r = RECT::default();
            let _ = GetClientRect(h, &mut r);
            let d = GetDpiForWindow(h) as f32 / 96.;
            let (x, y, b) = (p.x as f32 / d, p.y as f32 / d, r.right as f32 / d);
            let edge = if IsZoomed(h).as_bool() {
                0
            } else {
                match (x < 6., x > b - 6., y < 6., p.y > r.bottom - (6. * d) as i32) {
                    (true, _, true, _) => HTTOPLEFT,
                    (_, true, true, _) => HTTOPRIGHT,
                    (true, _, _, true) => HTBOTTOMLEFT,
                    (_, true, _, true) => HTBOTTOMRIGHT,
                    (true, _, _, _) => HTLEFT,
                    (_, true, _, _) => HTRIGHT,
                    (_, _, true, _) => HTTOP,
                    (_, _, _, true) => HTBOTTOM,
                    _ => 0,
                }
            };
            return LRESULT(if edge != 0 {
                edge
            } else if y < 59. && x > 135. && x < toolbar_start(b) - 8. {
                HTCAPTION
            } else {
                HTCLIENT
            } as isize);
        }
        WM_GETMINMAXINFO => {
            let d = GetDpiForWindow(h) as i32;
            (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT {
                x: 390 * d / 96,
                y: 260 * d / 96,
            };
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            let r = *(l.0 as *const RECT);
            let _ = SetWindowPos(
                h,
                None,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER,
            );
            return LRESULT(0);
        }
        WM_SIZE => {
            if GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_LAYERED.0 == 0 {
                let d = (GetDpiForWindow(h) * 36 / 96) as i32;
                let region = if w.0 == SIZE_MAXIMIZED as usize {
                    None
                } else {
                    Some(CreateRoundRectRgn(
                        0,
                        0,
                        (l.0 & 65535) as i32 + 1,
                        (l.0 >> 16) as i32 + 1,
                        d,
                        d,
                    ))
                };
                SetWindowRgn(h, region, true);
            }
            let _ = InvalidateRect(Some(h), None, false);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_CLOSE => {
            let _ = PostMessageW(Some(h), WM_APP, WPARAM(0), LPARAM(0));
            return LRESULT(0);
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(h, m, w, l)
}

pub unsafe fn outline_menu(hwnd: HWND, entries: &[(String, usize)]) -> Option<usize> {
    let menu = CreatePopupMenu().ok()?;
    for (i, (title, _)) in entries.iter().enumerate() {
        let _ = AppendMenuW(menu, MF_STRING, i + 1, &HSTRING::from(title));
    }
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    let id = TrackPopupMenu(menu, TPM_RETURNCMD, p.x, p.y, Some(0), hwnd, None).0;
    let _ = DestroyMenu(menu);
    entries.get((id as usize).checked_sub(1)?).map(|v| v.1)
}

pub unsafe fn copy_image(hwnd: HWND, f: &Frame) -> Result<()> {
    let n = std::mem::size_of::<BITMAPINFOHEADER>();
    let m = GlobalAlloc(GMEM_MOVEABLE, n + f.data.len())?;
    let p = GlobalLock(m).cast::<u8>();
    if p.is_null() {
        let _ = GlobalFree(Some(m));
        return Err(Error::from_thread());
    }
    let header = BITMAPINFOHEADER {
        biSize: n as _,
        biWidth: f.w as i32,
        biHeight: -(f.h as i32),
        biPlanes: 1,
        biBitCount: 32,
        ..Default::default()
    };
    p.cast::<BITMAPINFOHEADER>().write(header);
    for (src, dst) in f
        .data
        .chunks_exact(4)
        .zip(std::slice::from_raw_parts_mut(p.add(n), f.data.len()).chunks_exact_mut(4))
    {
        for i in 0..3 {
            dst[i] = src[i].saturating_add(255 - src[3])
        }
        dst[3] = 255;
    }
    let _ = GlobalUnlock(m);
    let r = (|| {
        OpenClipboard(Some(hwnd))?;
        let result = EmptyClipboard().and_then(|_| SetClipboardData(8, Some(HANDLE(m.0))));
        let _ = CloseClipboard();
        result.map(|_| ())
    })();
    if r.is_err() {
        let _ = GlobalFree(Some(m));
    }
    r
}
