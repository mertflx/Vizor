//! Pano, dosya, sürükle-bırak ve yazdırma çıktıları (Output.cs karşılığı).
use crate::geom::*;
use std::ffi::c_void;
use std::mem::size_of;
use std::os::windows::{ffi::OsStringExt, process::CommandExt};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::time::{Duration, SystemTime};
use windows::core::{w, Interface, GUID, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Foundation::{GlobalFree, CO_E_NOTINITIALIZED, ERROR_CANCELLED, HANDLE, HGLOBAL, HWND};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::Storage::Xps::{EndDoc, EndPage, StartDocW, StartPage, DOCINFOW};
use windows::Win32::System::Com::StructuredStorage::{IPropertyBag2, PROPBAG2};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, IDataObject, IStream, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize, CF_DIB, CF_HDROP, CF_UNICODETEXT, DROPEFFECT_COPY, DROPEFFECT_NONE, IDropSource};
use windows::Win32::System::Variant::{VARIANT, VT_R4};
use windows::Win32::UI::Controls::Dialogs::{PrintDlgW, PD_NOPAGENUMS, PD_NOSELECTION, PD_RETURNDC, PD_USEDEVMODECOPIESANDCOLLATE, PRINTDLGW};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

fn fail(what: &str) -> impl Fn(windows::core::Error) -> String + '_ { move |e| format!("{what}: {}", e.message()) }

// ---------------------------------------------------------------- WIC

pub(crate) fn wic() -> Result<IWICImagingFactory, String> {
    unsafe {
        let make = || CoCreateInstance::<_, IWICImagingFactory>(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER);
        match make() {
            Err(e) if e.code() == CO_E_NOTINITIALIZED => { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); make() }
            x => x,
        }.map_err(fail("Görüntü bileşeni açılamadı"))
    }
}

/// WIC ile yeniden boyutlandırır. `fmt` kaynağın (ve sonucun) piksel biçimidir.
pub(crate) fn scale(px: &[u8], w: i32, h: i32, nw: i32, nh: i32, fmt: &GUID, mode: WICBitmapInterpolationMode) -> Result<Vec<u8>, String> {
    let f = wic()?;
    let mut out = vec![0u8; nw as usize * nh as usize * 4];
    unsafe {
        let mut run = || -> windows::core::Result<()> {
            let src = f.CreateBitmapFromMemory(w as u32, h as u32, fmt, w as u32 * 4, px)?;
            let s = f.CreateBitmapScaler()?;
            s.Initialize(&src, nw as u32, nh as u32, mode)?;
            s.CopyPixels(null(), nw as u32 * 4, &mut out)
        };
        run().map_err(fail("Görüntü boyutlandırılamadı"))?;
    }
    Ok(out)
}

fn encode_wic(container: &GUID, format: GUID, w: i32, h: i32, stride: u32, px: &[u8], quality: Option<f32>) -> Result<Vec<u8>, String> {
    let f = wic()?;
    let run = || -> windows::core::Result<Vec<u8>> {
        unsafe {
            let stream: IStream = SHCreateMemStream(None).ok_or_else(windows::core::Error::from_thread)?;
            let enc = f.CreateEncoder(container, null())?;
            enc.Initialize(&stream, WICBitmapEncoderNoCache)?;
            let (mut frame, mut bag): (Option<IWICBitmapFrameEncode>, Option<IPropertyBag2>) = (None, None);
            enc.CreateNewFrame(&mut frame, &mut bag)?;
            let frame = frame.ok_or_else(windows::core::Error::from_thread)?;
            if let (Some(q), Some(bag)) = (quality, &bag) {
                let mut name: Vec<u16> = "ImageQuality\0".encode_utf16().collect();
                let opt = PROPBAG2 { pstrName: PWSTR(name.as_mut_ptr()), ..Default::default() };
                let mut v = VARIANT::default();
                let inner = &mut *v.Anonymous.Anonymous;
                inner.vt = VT_R4;
                inner.Anonymous.fltVal = q;
                bag.Write(1, &opt, &v)?;
            }
            frame.Initialize(bag.as_ref())?;
            frame.SetSize(w as u32, h as u32)?;
            frame.SetResolution(96.0, 96.0)?;
            let mut got = format;
            frame.SetPixelFormat(&mut got)?;
            if got != format { return Err(windows::Win32::Foundation::E_FAIL.into()); }
            frame.WritePixels(h as u32, stride, px)?;
            frame.Commit()?;
            enc.Commit()?;
            let mut st = STATSTG::default();
            stream.Stat(&mut st, STATFLAG_NONAME)?;
            let mut out = vec![0u8; st.cbSize as usize];
            stream.Seek(0, STREAM_SEEK_SET, None)?;
            let mut n = 0u32;
            stream.Read(out.as_mut_ptr() as *mut c_void, out.len() as u32, Some(&mut n)).ok()?;
            out.truncate(n as usize);
            Ok(out)
        }
    };
    run().map_err(fail("Görüntü kodlanamadı"))
}

pub fn png(r: &Raster) -> Result<Vec<u8>, String> {
    encode_wic(&GUID_ContainerFormatPng, GUID_WICPixelFormat32bppBGRA, r.w, r.h, r.w as u32 * 4, &r.px, None)
}

/// Oturum dosyası için.
pub fn png_fast(r: &Raster) -> Result<Vec<u8>, String> { png(r) }
/// Yüksek kaliteli yeniden boyutlandırma.
pub fn resample(r: &Raster, w: i32, h: i32) -> Img { match scale(&r.px, r.w, r.h, w, h, &GUID_WICPixelFormat32bppBGRA, WICBitmapInterpolationModeFant) { Ok(p) => Raster::new(w, h, p), Err(_) => r.crop(r.rect()) } }

/// Beyaz zemine düzleştirilmiş 24 bit BGR, satırlar 4 bayta hizalı.
fn flatten_bgr(r: &Raster) -> (usize, Vec<u8>) {
    let (w, stride) = (r.w as usize, (r.w as usize * 3 + 3) & !3);
    let mut out = vec![0u8; stride * r.h as usize];
    for (src, dst) in r.px.chunks_exact(w * 4).zip(out.chunks_exact_mut(stride)) {
        for (s, d) in src.chunks_exact(4).zip(dst.chunks_exact_mut(3)) {
            let a = s[3] as u32;
            for i in 0..3 { d[i] = ((s[i] as u32 * a + 255 * (255 - a) + 127) / 255) as u8; }
        }
    }
    (stride, out)
}

pub fn jpg(r: &Raster, q: u32) -> Result<Vec<u8>, String> {
    let (stride, px) = flatten_bgr(r);
    encode_wic(&GUID_ContainerFormatJpeg, GUID_WICPixelFormat24bppBGR, r.w, r.h, stride as u32, &px, Some(q as f32 / 100.0))
}

/// Ayardaki biçime göre kodlar: "png" | "jpg" | "auto". Dönen uzantı noktalıdır.
pub fn encode(r: &Raster, format: &str) -> Result<(Vec<u8>, &'static str), String> {
    Ok(match format {
        "jpg" => (jpg(r, 92)?, ".jpg"),
        "auto" => {
            let p = png(r)?;
            if p.len() < 600_000 { return Ok((p, ".png")); }
            let j = jpg(r, 92)?;
            if j.len() * 3 < p.len() { (j, ".jpg") } else { (p, ".png") }
        }
        _ => (png(r)?, ".png"),
    })
}

pub fn load_bytes(data: &[u8]) -> Result<Img, String> {
    let f = wic()?;
    let run = || -> windows::core::Result<Option<(i32, i32, Vec<u8>)>> {
        unsafe {
            let stream = SHCreateMemStream(Some(data)).ok_or_else(windows::core::Error::from_thread)?;
            let dec = f.CreateDecoderFromStream(&stream, null(), WICDecodeMetadataCacheOnDemand)?;
            let frame = dec.GetFrame(0)?;
            let conv = f.CreateFormatConverter()?;
            conv.Initialize(&frame, &GUID_WICPixelFormat32bppBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
            let (mut w, mut h) = (0u32, 0u32);
            conv.GetSize(&mut w, &mut h)?;
            // 1 GB üstü görüntü açılmaz (bellek ayırma hatası süreci düşürür).
            if w == 0 || h == 0 || w as u64 * h as u64 > 1 << 28 { return Ok(None); }
            let mut px = vec![0u8; w as usize * h as usize * 4];
            conv.CopyPixels(null(), w * 4, &mut px)?;
            Ok(Some((w as i32, h as i32, px)))
        }
    };
    let (w, h, px) = run().map_err(fail("Görüntü açılamadı"))?.ok_or("Görüntü boyutu desteklenmiyor")?;
    Ok(Raster::new(w, h, px))
}

pub fn load_file(path: &Path) -> Result<Img, String> {
    load_bytes(&std::fs::read(path).map_err(|e| format!("Dosya okunamadı: {e}"))?)
}

pub fn is_image(path: impl AsRef<Path>) -> bool {
    let ext = path.as_ref().extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    ["png", "jpg", "jpeg", "bmp", "gif", "tif", "tiff", "webp"].contains(&ext.as_str())
}

// ---------------------------------------------------------------- Pano

/// Açık pano; kapsam bitince kapanır.
struct Clip;
impl Clip {
    fn open() -> Option<Clip> {
        for i in 0..8 {
            if unsafe { OpenClipboard(None) }.is_ok() { return Some(Clip); }
            if i < 7 { std::thread::sleep(Duration::from_millis(40)); }
        }
        None
    }
}
impl Drop for Clip { fn drop(&mut self) { unsafe { let _ = CloseClipboard(); } } }

/// Başarılıysa belleğin sahibi pano olur; süreç kapansa da veri kalır.
unsafe fn put(format: u32, data: &[u8]) -> bool {
    let Ok(h) = GlobalAlloc(GMEM_MOVEABLE, data.len()) else { return false };
    let p = GlobalLock(h) as *mut u8;
    if !p.is_null() {
        std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len());
        let _ = GlobalUnlock(h);
        if SetClipboardData(format, Some(HANDLE(h.0))).is_ok() { return true; }
    }
    let _ = GlobalFree(Some(h));
    false
}

/// Açık panodaki biçimin kopyası.
unsafe fn get(format: u32) -> Option<Vec<u8>> {
    let h = HGLOBAL(GetClipboardData(format).ok()?.0);
    let p = GlobalLock(h) as *const u8;
    if p.is_null() { return None; }
    let v = std::slice::from_raw_parts(p, GlobalSize(h)).to_vec();
    let _ = GlobalUnlock(h);
    Some(v)
}

fn png_format() -> u32 { unsafe { RegisterClipboardFormatW(w!("PNG")) } }

pub fn copy_image(r: &Raster) -> bool {
    let Ok(png) = png(r) else { return false };
    let head = BITMAPINFOHEADER { biSize: 40, biWidth: r.w, biHeight: r.h, biPlanes: 1, biBitCount: 32, biSizeImage: r.px.len() as u32, ..Default::default() };
    let mut dib = Vec::with_capacity(40 + r.px.len());
    dib.extend_from_slice(unsafe { std::slice::from_raw_parts(&head as *const _ as *const u8, 40) });
    for row in r.px.chunks_exact(r.w as usize * 4).rev() { dib.extend_from_slice(row); }
    let Some(_clip) = Clip::open() else { return false };
    unsafe { EmptyClipboard().is_ok() && put(CF_DIB.0 as u32, &dib) && put(png_format(), &png) }
}

pub fn copy_text(s: &str) -> bool {
    let s = s.replace("\r\n", "\n").replace('\n', "\r\n");
    let data: Vec<u8> = s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
    let Some(_clip) = Clip::open() else { return false };
    unsafe { EmptyClipboard().is_ok() && put(CF_UNICODETEXT.0 as u32, &data) }
}

pub fn clear_clipboard() {
    if let Some(_clip) = Clip::open() { unsafe { let _ = EmptyClipboard(); } }
}

pub fn clipboard_text() -> Option<String> {
    let _clip = Clip::open()?;
    let b = unsafe { get(CF_UNICODETEXT.0 as u32)? };
    let u: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    Some(String::from_utf16_lossy(&u))
}

enum Found { Png(Vec<u8>), File(PathBuf), Dib(Vec<u8>) }

fn find_image() -> Option<Found> {
    let _clip = Clip::open()?;
    unsafe {
        if let Some(b) = get(png_format()) { return Some(Found::Png(b)); }
        if let Ok(h) = GetClipboardData(CF_HDROP.0 as u32) {
            let drop = HDROP(h.0);
            for i in 0..DragQueryFileW(drop, u32::MAX, None) {
                let mut buf = vec![0u16; DragQueryFileW(drop, i, None) as usize + 1];
                let n = DragQueryFileW(drop, i, Some(&mut buf)) as usize;
                let p = PathBuf::from(std::ffi::OsString::from_wide(&buf[..n]));
                if is_image(&p) { return Some(Found::File(p)); }
            }
        }
        get(CF_DIB.0 as u32).map(Found::Dib)
    }
}

pub fn read_clipboard() -> Option<Img> {
    // Çözme işi pano kapandıktan sonra yapılır.
    match find_image()? {
        Found::Png(b) => load_bytes(&b).ok(),
        Found::File(p) => load_file(&p).ok(),
        Found::Dib(b) => decode_dib(&b),
    }
}

/// Paketli DIB'i (her bit derinliği, bit alanları, RLE, iki yön) GDI ile 32 bite çizer. Alfa yok sayılır.
fn decode_dib(d: &[u8]) -> Option<Img> {
    let u32at = |i: usize| d.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let size = u32at(0)? as usize;
    if size < 40 || size > d.len() { return None; }
    let (w, h) = (u32at(4)? as i32, (u32at(8)? as i32).unsigned_abs() as i32);
    let bits = u32at(14)? & 0xFFFF;
    let comp = u32at(16)?;
    let used = u32at(32)? as usize;
    if w <= 0 || h <= 0 || w as u64 * h as u64 > 1 << 28 || bits == 0 || bits > 32 || used > 1 << 16 { return None; }
    let colors = if used > 0 { used } else if bits <= 8 { 1 << bits } else { 0 };
    let masks = match (size, comp) { (40, 3) => 12, (40, 6) => 16, _ => 0 };
    let off = size + masks + colors * 4;
    let need = match comp {
        0 | 3 | 6 => (w as usize * bits as usize + 31) / 32 * 4 * h as usize,
        1 | 2 => u32at(20)? as usize,
        _ => return None,
    };
    if off.checked_add(need)? > d.len() { return None; }
    unsafe {
        let dc = CreateCompatibleDC(None);
        let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut ptr = null_mut();
        let mut out = None;
        if let Ok(bmp) = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut ptr, None, 0) {
            let old = SelectObject(dc, bmp.into());
            let lines = StretchDIBits(dc, 0, 0, w, h, 0, 0, w, h, Some(d[off..].as_ptr() as *const c_void), d.as_ptr() as *const BITMAPINFO, DIB_RGB_COLORS, SRCCOPY);
            let _ = GdiFlush();
            if lines != 0 && lines != GDI_ERROR {
                let mut px = std::slice::from_raw_parts(ptr as *const u8, w as usize * h as usize * 4).to_vec();
                for p in px.chunks_exact_mut(4) { p[3] = 255; }
                out = Some(Raster::new(w, h, px));
            }
            SelectObject(dc, old);
            let _ = DeleteObject(bmp.into());
        }
        let _ = DeleteDC(dc);
        out
    }
}

// ---------------------------------------------------------------- Dosya

fn unique(dir: &Path, name: &str, ext: &str) -> PathBuf {
    let mut f = dir.join(format!("{name}{ext}"));
    let mut i = 2;
    while f.is_file() { f = dir.join(format!("{name} ({i}){ext}")); i += 1; }
    f
}

fn write(path: &Path, data: &[u8]) -> Result<(), String> {
    std::fs::write(path, data).map_err(|e| format!("Dosya yazılamadı: {e}"))
}

/// Klasöre kaydeder, tam yolu döndürür.
pub fn save(r: &Raster, folder: impl AsRef<Path>, name: &str, format: &str) -> Result<PathBuf, String> {
    let dir = folder.as_ref();
    std::fs::create_dir_all(dir).map_err(|e| format!("Klasör oluşturulamadı: {e}"))?;
    let (data, ext) = encode(r, format)?;
    let f = unique(dir, name, ext);
    write(&f, &data)?;
    Ok(f)
}

// ---------------------------------------------------------------- Pencereler

fn shell_item(path: &Path) -> windows::core::Result<IShellItem> {
    unsafe { SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None) }
}

/// Dosya penceresini açar; iptal edilirse None.
unsafe fn show(dlg: &IFileDialog, owner: HWND) -> windows::core::Result<Option<PathBuf>> {
    match dlg.Show((!owner.is_invalid()).then_some(owner)) {
        Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => return Ok(None),
        x => x?,
    }
    let s = dlg.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
    let p = PathBuf::from(std::ffi::OsString::from_wide(s.as_wide()));
    CoTaskMemFree(Some(s.0 as *const c_void));
    Ok(Some(p))
}

unsafe fn dialog<T: Interface>(class: &GUID) -> windows::core::Result<T> {
    let make = || CoCreateInstance::<_, T>(class, None, CLSCTX_INPROC_SERVER);
    match make() {
        Err(e) if e.code() == CO_E_NOTINITIALIZED => { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); make() }
        x => x,
    }
}

/// Farklı kaydet penceresi; iptal edilirse None.
pub fn save_as(r: &Raster, owner: HWND, folder: impl AsRef<Path>, name: &str) -> Result<Option<PathBuf>, String> {
    let ask = || -> windows::core::Result<Option<PathBuf>> {
        unsafe {
            let dlg: IFileSaveDialog = dialog(&FileSaveDialog)?;
            dlg.SetFileTypes(&[
                COMDLG_FILTERSPEC { pszName: w!("PNG"), pszSpec: w!("*.png") },
                COMDLG_FILTERSPEC { pszName: w!("JPEG"), pszSpec: w!("*.jpg;*.jpeg") },
            ])?;
            dlg.SetDefaultExtension(w!("png"))?;
            dlg.SetFileName(&HSTRING::from(name))?;
            if folder.as_ref().is_dir() { if let Ok(i) = shell_item(folder.as_ref()) { dlg.SetFolder(&i)?; } }
            show(&dlg.cast()?, owner)
        }
    };
    let Some(f) = ask().map_err(fail("Kaydetme penceresi açılamadı"))? else { return Ok(None) };
    let ext = f.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let data = if ext == "jpg" || ext == "jpeg" { jpg(r, 92)? } else { png(r)? };
    write(&f, &data)?;
    Ok(Some(f))
}

pub fn open_dialog(owner: HWND) -> Option<PathBuf> {
    unsafe {
        let dlg: IFileOpenDialog = dialog(&FileOpenDialog).ok()?;
        dlg.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: w!("Görseller"), pszSpec: w!("*.png;*.jpg;*.jpeg;*.bmp;*.gif;*.tif;*.tiff;*.webp") }]).ok()?;
        show(&dlg.cast().ok()?, owner).ok()?
    }
}

pub fn pick_folder(owner: HWND, start: impl AsRef<Path>) -> Option<PathBuf> {
    unsafe {
        let dlg: IFileOpenDialog = dialog(&FileOpenDialog).ok()?;
        dlg.SetOptions(dlg.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        if start.as_ref().is_dir() { if let Ok(i) = shell_item(start.as_ref()) { let _ = dlg.SetFolder(&i); } }
        show(&dlg.cast().ok()?, owner).ok()?
    }
}

/// Görüntüyü dosya olarak başka uygulamaya sürükler (fare basılıyken, arayüz iş parçacığından çağrılmalı).
pub fn drag_out(owner: HWND, r: &Raster, name: &str, format: &str) -> Result<bool, String> {
    let dir = std::env::temp_dir().join("Vizor");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Klasör oluşturulamadı: {e}"))?;
    if let (Some(limit), Ok(list)) = (SystemTime::now().checked_sub(Duration::from_secs(86_400)), std::fs::read_dir(&dir)) {
        for e in list.flatten() {
            if e.metadata().is_ok_and(|m| m.is_file() && m.modified().is_ok_and(|t| t < limit)) { let _ = std::fs::remove_file(e.path()); }
        }
    }
    let (data, ext) = encode(r, format)?;
    let f = unique(&dir, name, ext);
    write(&f, &data)?;
    unsafe {
        OleInitialize(None).map_err(fail("Sürükleme başlatılamadı"))?;
        let run = || -> windows::core::Result<bool> {
            let obj: IDataObject = shell_item(&f)?.BindToHandler(None, &BHID_DataObject)?;
            let effect = SHDoDragDrop((!owner.is_invalid()).then_some(owner), &obj, None::<&IDropSource>, DROPEFFECT_COPY)?;
            Ok(effect != DROPEFFECT_NONE)
        };
        let res = run().map_err(fail("Sürükleme başarısız"));
        OleUninitialize();
        res
    }
}

fn shell_open(target: &str) -> Result<(), String> {
    let h = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(target), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    if h.0 as isize > 32 { Ok(()) } else { Err(format!("Açılamadı (hata {})", h.0 as isize)) }
}

pub fn open_url(url: &str) -> Result<(), String> { shell_open(url) }

/// Dosyayı Gezgin'de seçili gösterir.
pub fn reveal(path: &Path) {
    let _ = std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", path.display())).spawn();
}

/// Yazdırma penceresi; görüntü sayfaya sığdırılır (büyütülmez, 1 piksel = 1/96 inç) ve ortalanır.
pub fn print(owner: HWND, r: &Raster) -> Result<(), String> {
    let mut pd = PRINTDLGW { lStructSize: size_of::<PRINTDLGW>() as u32, hwndOwner: owner, Flags: PD_RETURNDC | PD_NOPAGENUMS | PD_NOSELECTION | PD_USEDEVMODECOPIESANDCOLLATE, nCopies: 1, ..Default::default() };
    unsafe {
        if !PrintDlgW(&mut pd).as_bool() { return Ok(()); }
        let (dc, mode, names) = (pd.hDC, pd.hDevMode, pd.hDevNames);
        let (_, px) = flatten_bgr(r);
        let cap = |i| GetDeviceCaps(Some(dc), i) as f64;
        let (aw, ah) = (cap(HORZRES), cap(VERTRES));
        let (kx, ky) = (cap(LOGPIXELSX) / 96.0, cap(LOGPIXELSY) / 96.0);
        let f = (aw / kx / r.w as f64).min(ah / ky / r.h as f64).min(1.0);
        let (dw, dh) = (r.w as f64 * f * kx, r.h as f64 * f * ky);
        let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: r.w, biHeight: -r.h, biPlanes: 1, biBitCount: 24, ..Default::default() }, ..Default::default() };
        let doc = DOCINFOW { cbSize: size_of::<DOCINFOW>() as i32, lpszDocName: w!("Vizor"), ..Default::default() };
        let mut ok = StartDocW(dc, &doc) > 0;
        if ok {
            ok = StartPage(dc) > 0;
            SetStretchBltMode(dc, HALFTONE);
            let _ = SetBrushOrgEx(dc, 0, 0, None);
            let lines = StretchDIBits(dc, ((aw - dw) / 2.0) as i32, ((ah - dh) / 2.0) as i32, dw as i32, dh as i32, 0, 0, r.w, r.h, Some(px.as_ptr() as *const c_void), &bi, DIB_RGB_COLORS, SRCCOPY);
            ok &= lines != 0 && lines != GDI_ERROR;
            ok &= EndPage(dc) > 0;
            ok &= EndDoc(dc) > 0;
        }
        let _ = DeleteDC(dc);
        for h in [mode, names] { if !h.is_invalid() { let _ = GlobalFree(Some(h)); } }
        if ok { Ok(()) } else { Err("Yazdırılamadı".into()) }
    }
}
