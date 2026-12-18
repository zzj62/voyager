//! PDFium se carga exclusivamente al abrir un PDF. Todas las llamadas se serializan.
use super::{Frame, Key};
use libloading::Library;
use std::{
    ffi::c_void,
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};
type Ptr = *mut c_void;
static LIB: OnceLock<Option<Library>> = OnceLock::new();
static LOCK: Mutex<()> = Mutex::new(());
static PASSWORD: Mutex<Option<(PathBuf, std::ffi::CString)>> = Mutex::new(None);
thread_local! {static PROTECTED:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub fn needs_password() -> bool {
    PROTECTED.with(|v| v.replace(false))
}
pub fn password(p: &Path, value: String) {
    *PASSWORD.lock().unwrap() = std::ffi::CString::new(value)
        .ok()
        .map(|s| (p.to_path_buf(), s))
}
pub fn clear_password() {
    *PASSWORD.lock().unwrap() = None
}

fn engine() -> Option<&'static Library> {
    LIB.get_or_init(|| unsafe {
        if std::env::var_os("VP_SYSTEM_PDF").is_some() {
            return None;
        }
        #[cfg(test)]
        let path = std::path::absolute("dist/pdfium.dll").ok()?;
        #[cfg(not(test))]
        let path = std::env::current_exe().ok()?.with_file_name("pdfium.dll");
        use sha2::{Digest, Sha256};
        use std::os::windows::fs::OpenOptionsExt;
        let mut f = File::options().read(true).share_mode(1).open(&path).ok()?;
        let mut hash = Sha256::new();
        std::io::copy(&mut f, &mut hash).ok()?;
        if format!("{:X}", hash.finalize())
            != "42D87F68957D745CE9377DFB1D8D63691E19082A7EC29FF421D22779D3142B29"
        {
            return None;
        }
        let lib = Library::new(path).ok()?;
        lib.get::<unsafe extern "C" fn()>(b"FPDF_InitLibrary")
            .ok()?();
        Some(lib)
    })
    .as_ref()
}
macro_rules! api{($name:ident($($ty:ty),*) -> $out:ty)=>{*engine()?.get::<unsafe extern "C" fn($($ty),*)->$out>(stringify!($name).as_bytes()).ok()?}}
#[repr(C)]
struct Access {
    len: u32,
    read: unsafe extern "C" fn(Ptr, u32, *mut u8, u32) -> i32,
    ctx: Ptr,
}
unsafe extern "C" fn read(ctx: Ptr, pos: u32, out: *mut u8, n: u32) -> i32 {
    if n == 0 {
        return 1;
    }
    if out.is_null() {
        return 0;
    }
    let f = &mut *ctx.cast::<File>();
    (f.seek(SeekFrom::Start(pos as u64)).is_ok()
        && f.read_exact(std::slice::from_raw_parts_mut(out, n as usize))
            .is_ok()) as i32
}
struct Handle(Ptr, unsafe extern "C" fn(Ptr));
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { (self.1)(self.0) }
    }
}
fn handle(p: Ptr, close: unsafe extern "C" fn(Ptr)) -> Option<Handle> {
    if p.is_null() {
        None
    } else {
        Some(Handle(p, close))
    }
}
struct Doc {
    doc: Handle,
    _access: Box<Access>,
    _file: Box<File>,
    path: PathBuf,
    stamp: Option<std::time::SystemTime>,
    count: u32,
}
impl Doc {
    unsafe fn open(path: &Path) -> Option<Self> {
        let mut file = Box::new(File::open(path).ok()?);
        let meta = file.metadata().ok()?;
        let mut access = Box::new(Access {
            len: meta.len().try_into().ok()?,
            read,
            ctx: (&mut *file as *mut File).cast(),
        });
        let password = PASSWORD.lock().ok()?;
        let pass = password
            .as_ref()
            .filter(|v| v.0 == path)
            .map_or(std::ptr::null(), |v| v.1.as_ptr().cast::<u8>());
        let raw = api!(FPDF_LoadCustomDocument(*mut Access, *const u8) -> Ptr)(&mut *access, pass);
        drop(password);
        if raw.is_null() && api!(FPDF_GetLastError()->u32)() == 4 {
            PROTECTED.with(|v| v.set(true));
        }
        let doc = handle(raw, api!(FPDF_CloseDocument(Ptr)->()))?;
        let count = api!(FPDF_GetPageCount(Ptr)->i32)(raw);
        if count <= 0 {
            return None;
        }
        Some(Self {
            doc,
            _access: access,
            _file: file,
            path: path.into(),
            stamp: meta.modified().ok(),
            count: count as u32,
        })
    }
    unsafe fn page(&self, i: u32) -> Option<Handle> {
        if i >= self.count {
            return None;
        }
        handle(
            api!(FPDF_LoadPage(Ptr,i32)->Ptr)(self.doc.0, i as i32),
            api!(FPDF_ClosePage(Ptr)->()),
        )
    }
    unsafe fn text(&self, i: u32) -> Option<String> {
        if api!(FPDF_GetDocPermissions(Ptr)->u32)(self.doc.0) & 16 == 0 {
            return None;
        }
        let p = self.page(i)?;
        let text = handle(
            api!(FPDFText_LoadPage(Ptr)->Ptr)(p.0),
            api!(FPDFText_ClosePage(Ptr)->()),
        )?;
        let n = api!(FPDFText_CountChars(Ptr)->i32)(text.0);
        if !(0..=2000000).contains(&n) {
            return None;
        }
        let mut buf = vec![0u16; n as usize * 2 + 2];
        let used =
            api!(FPDFText_GetText(Ptr, i32, i32, *mut u16) -> i32)(text.0, 0, n, buf.as_mut_ptr());
        Some(String::from_utf16_lossy(&buf[..used.max(1) as usize - 1]))
    }
}
#[derive(Default)]
pub struct Reader(Option<Doc>);
impl Drop for Reader {
    fn drop(&mut self) {
        let _guard = LOCK.lock().unwrap();
        self.0.take();
    }
}
impl Reader {
    pub fn render(&mut self, k: &Key) -> Option<Frame> {
        unsafe {
            let _guard = LOCK.lock().ok()?;
            needs_password();
            if self.0.as_ref().is_none_or(|d| {
                d.path != k.0 || d.stamp != k.0.metadata().ok().and_then(|v| v.modified().ok())
            }) {
                self.0 = Doc::open(&k.0)
            }
            let doc = self.0.as_ref()?;
            let page = doc.page(k.1)?;
            let width = api!(FPDF_GetPageWidthF(Ptr)->f32)(page.0);
            let height = api!(FPDF_GetPageHeightF(Ptr)->f32)(page.0);
            if !width.is_finite() || !height.is_finite() || width <= 0. || height <= 0. {
                return None;
            }
            let edge = if k.2 == 0 { 1600 } else { k.2.min(4096) } as f32;
            let w = ((width / width.max(height) * edge).round() as i32).max(1);
            let h = ((height / width.max(height) * edge).round() as i32).max(1);
            let mut data = vec![255; (w * h * 4) as usize];
            let bitmap = handle(
                api!(FPDFBitmap_CreateEx(i32,i32,i32,Ptr,i32)->Ptr)(
                    w,
                    h,
                    4,
                    data.as_mut_ptr().cast(),
                    w * 4,
                ),
                api!(FPDFBitmap_Destroy(Ptr)->()),
            )?;
            api!(FPDF_RenderPageBitmap(Ptr,Ptr,i32,i32,i32,i32,i32,i32)->())(
                bitmap.0, page.0, 0, 0, w, h, 0, 1,
            );
            drop(bitmap);
            Some(Frame {
                original: None,
                data,
                w: w as _,
                h: h as _,
                full: true,
                count: doc.count,
            })
        }
    }
}
pub fn text(k: &Key) -> Option<String> {
    let _guard = LOCK.lock().ok()?;
    unsafe { Doc::open(&k.0)?.text(k.1) }
}
pub fn find(k: &Key, query: &str, cancel: impl Fn() -> bool) -> Option<u32> {
    let needle = query.to_lowercase();
    let doc = {
        let _guard = LOCK.lock().ok()?;
        unsafe { Doc::open(&k.0)? }
    };
    let mut found = None;
    for n in 1..=doc.count {
        if cancel() {
            break;
        }
        let i = (k.1 + n) % doc.count;
        let _guard = LOCK.lock().ok()?;
        if unsafe { doc.text(i) }.is_some_and(|s| s.to_lowercase().contains(&needle)) {
            found = Some(i);
            break;
        }
    }
    let _guard = LOCK.lock().ok()?;
    drop(doc);
    found
}
#[repr(C)]
struct Sink {
    version: i32,
    write: unsafe extern "C" fn(*mut Sink, *const u8, u32) -> i32,
    file: File,
}
unsafe extern "C" fn write(s: *mut Sink, bytes: *const u8, n: u32) -> i32 {
    if n == 0 {
        return 1;
    }
    (*s).file
        .write_all(std::slice::from_raw_parts(bytes, n as usize))
        .is_ok() as i32
}
pub fn export(sources: &[(PathBuf, Vec<i32>)], out: &Path) -> Option<()> {
    let _guard = LOCK.lock().ok()?;
    unsafe {
        let docs: Vec<Doc> = sources
            .iter()
            .map(|(p, _)| Doc::open(p))
            .collect::<Option<_>>()?;
        let dest = handle(
            api!(FPDF_CreateNewDocument()->Ptr)(),
            api!(FPDF_CloseDocument(Ptr)->()),
        )?;
        let mut index = 0;
        for (doc, (_, pages)) in docs.iter().zip(sources) {
            if api!(FPDF_GetDocPermissions(Ptr)->u32)(doc.doc.0) & 1024 == 0 {
                return None;
            }
            let list = if pages.is_empty() {
                (0..doc.count as i32).collect::<Vec<_>>()
            } else {
                pages.clone()
            };
            if api!(FPDF_ImportPagesByIndex(Ptr, Ptr, *const i32, u32, i32) -> i32)(
                dest.0,
                doc.doc.0,
                list.as_ptr(),
                list.len() as u32,
                index,
            ) == 0
            {
                return None;
            }
            index += list.len() as i32;
        }
        let temp = out.with_extension(format!("{}.tmp", std::process::id()));
        let mut sink = Sink {
            version: 1,
            write,
            file: File::create_new(&temp).ok()?,
        };
        let ok = api!(FPDF_SaveAsCopy(Ptr, *mut Sink, u32) -> i32)(dest.0, &mut sink, 0) != 0
            && sink.file.sync_all().is_ok();
        drop(sink);
        if !ok {
            let _ = std::fs::remove_file(temp);
            return None;
        }
        std::fs::rename(temp, out).ok()
    }
}

pub fn bounded(k: &Key, rect: [f64; 4]) -> Option<String> {
    let _guard = LOCK.lock().ok()?;
    unsafe {
        let d = Doc::open(&k.0)?;
        if api!(FPDF_GetDocPermissions(Ptr)->u32)(d.doc.0) & 16 == 0 {
            return None;
        }
        let page = d.page(k.1)?;
        let text = handle(
            api!(FPDFText_LoadPage(Ptr)->Ptr)(page.0),
            api!(FPDFText_ClosePage(Ptr)->()),
        )?;
        let w = api!(FPDF_GetPageWidthF(Ptr)->f32)(page.0) as f64;
        let h = api!(FPDF_GetPageHeightF(Ptr)->f32)(page.0) as f64;
        let [x, y, u, v] = rect;
        let read = api!(FPDFText_GetBoundedText(Ptr, f64, f64, f64, f64, *mut u16, i32) -> i32);
        let mut buf = vec![0u16; 65536];
        let n = read(
            text.0,
            x * w,
            (1. - y) * h,
            u * w,
            (1. - v) * h,
            buf.as_mut_ptr(),
            buf.len() as i32,
        );
        if n <= 0 || n > buf.len() as i32 {
            return None;
        }
        Some(
            String::from_utf16_lossy(&buf[..n as usize])
                .trim_end_matches('\0')
                .to_owned(),
        )
    }
}

pub fn outline(path: &Path) -> Option<Vec<(String, usize)>> {
    let _guard = LOCK.lock().ok()?;
    unsafe {
        let doc = Doc::open(path)?;
        let d = doc.doc.0;
        let child = api!(FPDFBookmark_GetFirstChild(Ptr,Ptr)->Ptr);
        let sibling = api!(FPDFBookmark_GetNextSibling(Ptr,Ptr)->Ptr);
        let mut stack = vec![(child(d, std::ptr::null_mut()), 0usize)];
        let mut seen = std::collections::HashSet::new();
        let mut entries = vec![];
        while let Some((b, level)) = stack.pop() {
            if b.is_null() || !seen.insert(b) {
                continue;
            }
            if seen.len() > 2048 {
                break;
            }
            stack.push((sibling(d, b), level));
            stack.push((child(d, b), level + 1));
            let dest = api!(FPDFBookmark_GetDest(Ptr,Ptr)->Ptr)(d, b);
            if dest.is_null() {
                continue;
            }
            let page = api!(FPDFDest_GetDestPageIndex(Ptr,Ptr)->i32)(d, dest);
            if page < 0 || page >= doc.count as i32 {
                continue;
            }
            let title = api!(FPDFBookmark_GetTitle(Ptr,Ptr,u32)->u32);
            let n = title(b, std::ptr::null_mut(), 0);
            if !(2..=16384).contains(&n) {
                continue;
            }
            let mut buf = vec![0u16; n as usize / 2 + 1];
            title(b, buf.as_mut_ptr().cast(), n);
            let name = String::from_utf16_lossy(&buf)
                .trim_end_matches('\0')
                .replace('&', "&&");
            entries.push((
                format!(
                    "{}{}    {}",
                    "   ".repeat(level.min(6)),
                    name.chars().take(72).collect::<String>(),
                    page + 1
                ),
                page as usize,
            ));
        }
        Some(entries)
    }
}
