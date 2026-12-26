//! HDR açık monitörde BitBlt renkleri soluk ya da patlak verir. Burada o monitörün görüntüsü masaüstü kopyalama
//! arabiriminden 16 bit kayan noktalı alınır ve SDR beyazına göre sRGB'ye çevrilir. HDR yoksa hiçbir kitaplık yüklenmez.
use crate::geom::*;
use std::{cell::RefCell, time::{Duration, Instant}};
use windows::core::*;
use windows::Win32::{Devices::Display::*, Foundation::*, Graphics::{Direct3D::*, Direct3D11::*, Dxgi::{Common::*, *}}, System::LibraryLoader::*};

/// Bir çıkışın açık kopyalama oturumu. `last`: ekran değişmediyse yeniden kullanılacak son parça.
struct Cap { b: IR, ctx: ID3D11DeviceContext, dev: ID3D11Device, dup: IDXGIOutputDuplication, rot: DXGI_MODE_ROTATION, last: Option<(IR, Vec<u8>)> }
#[derive(Default)] struct St { seen: Option<Instant>, mons: Vec<(IR, f32)>, caps: Vec<Cap>, lut: Option<(u32, Vec<u8>)> }
thread_local! { static S: RefCell<St> = Default::default(); }

/// HDR açık monitörler ve SDR beyazlarının scRGB karşılığı (1 = 80 nit).
pub fn monitors() -> Vec<(IR, f32)> { unsafe {
    let (mut np, mut nm) = (0, 0); if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm).is_err() { return vec![]; }
    let (mut ps, mut ms) = (vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize], vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize]); if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut np, ps.as_mut_ptr(), &mut nm, ms.as_mut_ptr(), None).is_err() { return vec![]; }
    /// Windows 11 24H2: otomatik renk yönetimini HDR'den ayırır.
    #[repr(C)] #[derive(Default)] struct Info2 { h: DISPLAYCONFIG_DEVICE_INFO_HEADER, v: u32, enc: i32, bits: u32, mode: i32 }
    let mut o = vec![];
    for p in &ps[..np as usize] {
        let head = |t: i32, n: usize| DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(t), size: n as u32, adapterId: p.targetInfo.adapterId, id: p.targetInfo.id };
        let mut i2 = Info2 { h: head(15, size_of::<Info2>()), ..Default::default() };
        let on = if DisplayConfigGetDeviceInfo(&mut i2.h) == 0 { i2.mode == 2 } else { let mut i = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO { header: head(9, size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>()), ..Default::default() }; DisplayConfigGetDeviceInfo(&mut i.header) == 0 && i.Anonymous.value & 2 != 0 };
        if !on { continue; } let Some(m) = ms.get(p.sourceInfo.Anonymous.modeInfoIdx as usize).filter(|m| m.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE) else { continue }; let s = m.Anonymous.sourceMode;
        let mut w = DISPLAYCONFIG_SDR_WHITE_LEVEL { header: head(11, size_of::<DISPLAYCONFIG_SDR_WHITE_LEVEL>()), ..Default::default() }; let white = if DisplayConfigGetDeviceInfo(&mut w.header) == 0 && w.SDRWhiteLevel > 0 { w.SDRWhiteLevel as f32 / 1000. } else { 2.5 };
        o.push((ir(s.position.x, s.position.y, s.width as i32, s.height as i32), white));
    } o
} }

/// `q` bölgesinin BGRA pikselleri `px` içindedir; HDR monitöre düşen bölümler doğru renkle değiştirilir. Olmazsa olduğu gibi kalır.
pub fn fix(q: IR, px: &mut [u8]) {
    let mons = S.with_borrow_mut(|s| { if s.seen.is_none_or(|t| t.elapsed() > Duration::from_secs(2)) { s.mons = monitors(); s.seen = Some(Instant::now()); } s.mons.clone() });
    for (b, white) in mons { capture(b, white, q, px); }
}
/// Ekran kartı belleğini bırakır.
pub fn release() { S.with_borrow_mut(|s| { s.caps.clear(); s.lut = None; s.seen = None; }); }

/// `b` monitörünün `q` ile kesişen bölümünü yakalayıp `px`e yazar. Başarısızsa `px`e dokunmaz.
pub fn capture(b: IR, white: f32, q: IR, px: &mut [u8]) -> bool {
    let (x0, y0, x1, y1) = (q.x.max(b.x), q.y.max(b.y), q.right().min(b.right()), q.bottom().min(b.bottom())); if x1 <= x0 || y1 <= y0 { return false; } let z = ir(x0, y0, x1 - x0, y1 - y0);
    S.with_borrow_mut(|s| {
        if s.lut.as_ref().is_none_or(|l| l.0 != white.to_bits()) { s.lut = Some((white.to_bits(), lut(white))); } let lut = &s.lut.as_ref().unwrap().1;
        for _ in 0..2 { // ekran kipi değişince oturum geçersizleşir: bir kez yenilenir
            let i = match s.caps.iter().position(|c| c.b == b) { Some(i) => i, None => match open(b) { Ok(c) => { s.caps.push(c); s.caps.len() - 1 } Err(_) => return false } };
            match s.caps[i].frame(z, white, lut) { Ok(v) => { let n = z.w as usize * 4; let dark = |p: &[u8]| p.chunks_exact(4).all(|p| p[..3] == [0, 0, 0]);
                if dark(&v) && !(z.y..z.bottom()).all(|y| { let o = ((y - q.y) as usize * q.w as usize + (z.x - q.x) as usize) * 4; dark(&px[o..o + n]) }) { s.caps.remove(i); continue; } /* boş ilk kare */ for (y, r) in v.chunks_exact(n).enumerate() { let o = ((y as i32 + z.y - q.y) as usize * q.w as usize + (z.x - q.x) as usize) * 4; px[o..o + n].copy_from_slice(r); } return true; } Err(_) => { s.caps.remove(i); } }
        } false
    })
}

/// Kitaplıklar yalnız burada yüklenir: arka plan süreci ve SDR ekranlar hiç bedel ödemez.
fn open(b: IR) -> Result<Cap> { unsafe {
    let f = |dll: PCWSTR, name: PCSTR| -> Result<_> { let h = LoadLibraryExW(dll, None, LOAD_LIBRARY_SEARCH_SYSTEM32)?; GetProcAddress(h, name).ok_or(Error::from_hresult(E_NOINTERFACE)) };
    let mk: unsafe extern "system" fn(*const GUID, *mut *mut std::ffi::c_void) -> HRESULT = std::mem::transmute(f(w!("dxgi.dll"), s!("CreateDXGIFactory1"))?); type Vp = *mut std::ffi::c_void; let new: unsafe extern "system" fn(Vp, i32, Vp, u32, Vp, u32, u32, *mut Vp, Vp, *mut Vp) -> HRESULT = std::mem::transmute(f(w!("d3d11.dll"), s!("D3D11CreateDevice"))?);
    let mut p = std::ptr::null_mut(); mk(&IDXGIFactory1::IID, &mut p).ok()?; let fac = IDXGIFactory1::from_raw(p); let mut n = 0;
    while let Ok(a) = fac.EnumAdapters1(n) {
        n += 1; let mut m = 0;
        while let Ok(o) = a.EnumOutputs(m) {
            m += 1; let d = o.GetDesc()?; if crate::win::rc(d.DesktopCoordinates) != b { continue; }
            let (mut dev, mut ctx) = (None::<ID3D11Device>, None::<ID3D11DeviceContext>); let a: IDXGIAdapter = a.cast()?;
            new(a.as_raw(), D3D_DRIVER_TYPE_UNKNOWN.0, std::ptr::null_mut(), D3D11_CREATE_DEVICE_BGRA_SUPPORT.0, std::ptr::null_mut(), 0, D3D11_SDK_VERSION, &mut dev as *mut _ as _, std::ptr::null_mut(), &mut ctx as *mut _ as _).ok()?;
            let (dev, ctx) = (dev.ok_or(Error::from_hresult(E_FAIL))?, ctx.ok_or(Error::from_hresult(E_FAIL))?);
            let dup = o.cast::<IDXGIOutput5>()?.DuplicateOutput1(&dev, 0, &[DXGI_FORMAT_R16G16B16A16_FLOAT])?; return Ok(Cap { b, ctx, dev, dup, rot: d.Rotation, last: None });
        }
    } Err(Error::from_hresult(E_FAIL))
} }
impl Cap {
    fn frame(&mut self, z: IR, white: f32, lut: &[u8]) -> Result<Vec<u8>> { unsafe {
        for _ in 0..6 {
            let (mut i, mut r) = (DXGI_OUTDUPL_FRAME_INFO::default(), None);
            match self.dup.AcquireNextFrame(40, &mut i, &mut r) { Ok(_) => {} Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => { if let Some((q, v)) = &self.last { if *q == z { return Ok(v.clone()); } } continue; } Err(e) => return Err(e) }
            if i.LastPresentTime == 0 && self.last.is_none() { let _ = self.dup.ReleaseFrame(); continue; } // yalnız imleç haberi: görüntü henüz yok
            let v = r.ok_or(Error::from_hresult(E_FAIL)).and_then(|r| self.read(&r.cast()?, z, white, lut)); let _ = self.dup.ReleaseFrame(); let v = v?; self.last = Some((z, v.clone())); return Ok(v);
        } Err(Error::from_hresult(E_FAIL))
    } }
    /// Dokuyu dar şeritlerle okur: 4K ekranda bile ek bellek birkaç MB'ta kalır.
    fn read(&self, t: &ID3D11Texture2D, z: IR, white: f32, lut: &[u8]) -> Result<Vec<u8>> { unsafe {
        let mut d = D3D11_TEXTURE2D_DESC::default(); t.GetDesc(&mut d); if d.Format != DXGI_FORMAT_R16G16B16A16_FLOAT { return Err(Error::from_hresult(E_FAIL)); }
        const N: u32 = 128; let (tw, th) = (d.Width, d.Height); let (w, h) = (self.b.w, self.b.h); let (x0, y0, x1, y1) = (z.x - self.b.x, z.y - self.b.y, z.right() - self.b.x, z.bottom() - self.b.y);
        let d = D3D11_TEXTURE2D_DESC { Width: tw, Height: N, MipLevels: 1, ArraySize: 1, Format: d.Format, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_STAGING, BindFlags: 0, CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, MiscFlags: 0 };
        let mut st = None; self.dev.CreateTexture2D(&d, None, Some(&mut st))?; let st = st.ok_or(Error::from_hresult(E_FAIL))?; let mut o = vec![255u8; z.w as usize * z.h as usize * 4]; let turned = self.rot.0 > 1; let mut top = if turned { 0 } else { y0 as u32 }; let end = if turned { th } else { (y1 as u32).min(th) };
        while top < end {
            let n = N.min(end - top); self.ctx.CopySubresourceRegion(&st, 0, 0, 0, 0, t, 0, Some(&D3D11_BOX { left: 0, top, front: 0, right: tw, bottom: top + n, back: 1 }));
            let mut m = D3D11_MAPPED_SUBRESOURCE::default(); self.ctx.Map(&st, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            for i in 0..n {
                let row = std::slice::from_raw_parts((m.pData as *const u8).add(i as usize * m.RowPitch as usize) as *const [u16; 4], tw as usize); let sy = (top + i) as i32;
                if !turned { let k = (sy - y0) as usize * z.w as usize * 4; for (s, d) in row[x0 as usize..(x1 as usize).min(row.len())].iter().zip(o[k..].chunks_exact_mut(4)) { pixel(*s, white, lut, d); } continue; }
                for (sx, s) in row.iter().enumerate() { let sx = sx as i32; let (x, y) = match self.rot.0 { 2 => (w - 1 - sy, sx), 3 => (w - 1 - sx, h - 1 - sy), _ => (sy, h - 1 - sx) }; if x >= x0 && x < x1 && y >= y0 && y < y1 { let k = ((y - y0) as usize * z.w as usize + (x - x0) as usize) * 4; pixel(*s, white, lut, &mut o[k..k + 4]); } }
            }
            self.ctx.Unmap(&st, 0); top += n;
        } Ok(o)
    } }
}

fn half(h: u16) -> f32 { let (s, e, m) = (if h & 0x8000 != 0 { -1f32 } else { 1. }, (h >> 10 & 31) as i32, (h & 1023) as f32); s * match e { 0 => m * 2f32.powi(-24), 31 => if m == 0. { 65504. } else { 0. }, _ => (1. + m / 1024.) * 2f32.powi(e - 15) } }
fn srgb(v: f32) -> u8 { let v = v.clamp(0., 1.); ((if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1. / 2.4) - 0.055 }) * 255. + 0.5) as u8 }
/// 16 bit değerden doğrudan sRGB baytına: SDR içerik (≤ beyaz) tek aramayla ve kayıpsız döner.
pub fn lut(white: f32) -> Vec<u8> { (0..=65535u16).map(|h| srgb(half(h) / white)).collect() }
/// Beyazı aşan ışıkta renk tonu korunur, parlaklık arttıkça beyaza yaklaşır.
#[inline] pub fn pixel(s: [u16; 4], white: f32, lut: &[u8], d: &mut [u8]) {
    let c = [lut[s[0] as usize], lut[s[1] as usize], lut[s[2] as usize]]; if c[0] < 255 && c[1] < 255 && c[2] < 255 { d[0] = c[2]; d[1] = c[1]; d[2] = c[0]; return; }
    let v = [s[0], s[1], s[2]].map(|h| (half(h) / white).max(0.)); let m = v[0].max(v[1]).max(v[2]); if m <= 1. { d[0] = c[2]; d[1] = c[1]; d[2] = c[0]; return; } let t = 1. - 1. / (1. + 0.35 * (m - 1.)); let f = |x: f32| { let x = x / m; srgb(x + (1. - x) * t) }; d[0] = f(v[2]); d[1] = f(v[1]); d[2] = f(v[0]);
}
