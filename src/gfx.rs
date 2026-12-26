//! Direct2D/DirectWrite çizim katmanı. Ekran kartı kullanılmaz: yazılımla çizmek pencereyi ~200 ms önce açar ve ~50 MB az yer tutar.
use crate::{geom::*, pixels};
use std::{cell::{Cell, RefCell}, collections::HashMap, rc::Rc};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::{Direct2D::{Common::*, *}, DirectWrite::*, Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM, Gdi::*};
use windows_numerics::{Matrix3x2, Vector2};

pub type Geo = ID2D1Geometry;
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)] pub enum Font { Ui, Plain, Hand }
#[derive(Clone, Copy, PartialEq)] pub enum Pen { Flat, Round, Icon, Dash, Dot, DashLine, DotLine }

pub struct Gx { pub d2: ID2D1Factory, pub dw: IDWriteFactory, pens: Vec<ID2D1StrokeStyle>, ui: HSTRING, icons: RefCell<HashMap<usize, Geo>>, fmts: RefCell<HashMap<(Font, u32, i32), IDWriteTextFormat>> }
thread_local! { static GX: std::cell::OnceCell<Rc<Gx>> = const { std::cell::OnceCell::new() }; }
pub fn gx() -> Rc<Gx> { GX.with(|g| g.get_or_init(|| { let g = Rc::new(Gx::new().expect("Direct2D açılamadı")); std::mem::forget(g.clone()); g /* çıkışta TLS yıkımında D2D bırakmak süreci çökertiyor */ }).clone()) }

pub fn v2(p: Pt) -> Vector2 { Vector2 { X: p.x as f32, Y: p.y as f32 } }
pub fn rf(q: R) -> D2D_RECT_F { D2D_RECT_F { left: q.x as f32, top: q.y as f32, right: q.right() as f32, bottom: q.bottom() as f32 } }
pub fn cf(c: Col) -> D2D1_COLOR_F { D2D1_COLOR_F { r: c.r as f32 / 255., g: c.g as f32 / 255., b: c.b as f32 / 255., a: c.a as f32 / 255. } }
fn rr(q: R, rad: f64) -> D2D1_ROUNDED_RECT { let x = rad.min(q.w / 2.).max(0.) as f32; let y = rad.min(q.h / 2.).max(0.) as f32; D2D1_ROUNDED_RECT { rect: rf(q), radiusX: x, radiusY: y } }

impl Gx {
    fn new() -> Result<Gx> { unsafe {
        let d2: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?; let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let st = |cap, join, miter: f32, dc, dash: Option<&[f32]>| d2.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES { startCap: cap, endCap: cap, dashCap: dc, lineJoin: join, miterLimit: miter, dashStyle: if dash.is_some() { D2D1_DASH_STYLE_CUSTOM } else { D2D1_DASH_STYLE_SOLID }, dashOffset: 0. }, dash);
        let (fl, rd, sq) = (D2D1_CAP_STYLE_FLAT, D2D1_CAP_STYLE_ROUND, D2D1_CAP_STYLE_SQUARE); let (mi, rj) = (D2D1_LINE_JOIN_MITER, D2D1_LINE_JOIN_ROUND);
        let pens = vec![st(fl, mi, 10., fl, None)?, st(rd, rj, 10., rd, None)?, st(sq, mi, 4., sq, None)?, st(fl, mi, 10., fl, Some(&[4., 3.]))?, st(fl, mi, 10., fl, Some(&[2., 4.]))?, st(rd, rj, 10., rd, Some(&[2.5, 2.5]))?, st(rd, rj, 10., rd, Some(&[0., 2.]))?];
        let mut fc = None; dw.GetSystemFontCollection(&mut fc, false)?; let (mut i, mut ok) = (0, BOOL(0)); fc.unwrap().FindFamilyName(w!("Segoe UI Variable Text"), &mut i, &mut ok)?;
        Ok(Gx { d2, dw, pens, ui: if ok.as_bool() { "Segoe UI Variable Text".into() } else { "Segoe UI".into() }, icons: Default::default(), fmts: Default::default() })
    } }
    fn fmt(&self, f: Font, size: f64, weight: i32) -> IDWriteTextFormat {
        self.fmts.borrow_mut().entry((f, (size as f32).to_bits(), weight)).or_insert_with(|| unsafe {
            let plain = HSTRING::from("Segoe UI"); let hand = HSTRING::from("Segoe Print"); let n = match f { Font::Ui => &self.ui, Font::Plain => &plain, Font::Hand => &hand };
            self.dw.CreateTextFormat(n, None, DWRITE_FONT_WEIGHT(weight), DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, (size as f32).max(0.5), w!("tr-TR")).unwrap()
        }).clone()
    }
    /// SVG benzeri yol; sonuç önbellekte kalır (metin sabit olmalı).
    pub fn icon(&self, d: &'static str) -> Geo { self.icons.borrow_mut().entry(d.as_ptr() as usize).or_insert_with(|| svg(d)).clone() }
}

// ---- Geometri ----
pub fn path(f: impl FnOnce(&ID2D1GeometrySink)) -> Geo { unsafe { let g = gx().d2.CreatePathGeometry().unwrap(); let s = g.Open().unwrap(); f(&s); let _ = s.Close(); g.into() } }
pub fn poly(p: &[Pt], closed: bool) -> Geo {
    path(|s| unsafe { s.BeginFigure(v2(p[0]), if closed { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW }); for q in &p[1..] { s.AddLine(v2(*q)); } s.EndFigure(if closed { D2D1_FIGURE_END_CLOSED } else { D2D1_FIGURE_END_OPEN }); })
}
pub fn quad(s: &ID2D1GeometrySink, c: Pt, e: Pt) { unsafe { s.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: v2(c), point2: v2(e) }) } }
/// Noktalardan geçen yumuşak eğri (serbest çizim).
pub fn smooth(p: &[Pt]) -> Geo {
    if p.len() == 1 { return poly(&[p[0], p[0] + pt(0.1, 0.)], false); } if p.len() == 2 { return poly(p, false); }
    path(|s| unsafe { s.BeginFigure(v2(p[0]), D2D1_FIGURE_BEGIN_HOLLOW); for i in 1..p.len() - 1 { quad(s, p[i], (p[i] + p[i + 1]) / 2.); } s.AddLine(v2(p[p.len() - 1])); s.EndFigure(D2D1_FIGURE_END_OPEN); })
}
pub fn g_rr(q: R, rad: f64) -> Geo { unsafe { gx().d2.CreateRoundedRectangleGeometry(&rr(q, rad)).unwrap().into() } }
pub fn g_rect(q: R) -> Geo { unsafe { gx().d2.CreateRectangleGeometry(&rf(q)).unwrap().into() } }
pub fn g_el(c: Pt, rx: f64, ry: f64) -> Geo { unsafe { gx().d2.CreateEllipseGeometry(&D2D1_ELLIPSE { point: v2(c), radiusX: rx as f32, radiusY: ry as f32 }).unwrap().into() } }
pub fn g_union(a: &Geo, b: &Geo) -> Geo { combine(a, b, D2D1_COMBINE_MODE_UNION) }
pub fn g_minus(a: &Geo, b: &Geo) -> Geo { combine(a, b, D2D1_COMBINE_MODE_EXCLUDE) }
fn combine(a: &Geo, b: &Geo, m: D2D1_COMBINE_MODE) -> Geo { path(|s| unsafe { let _ = a.CombineWithGeometry(b, m, None, 0.1, s); }) }
/// Kalemin kapladığı alan (kendi üstüne binen yerler bir kez sayılır).
pub fn g_widen(g: &Geo, w: f64, round: bool) -> Geo {
    let x = gx(); let st = unsafe { x.d2.CreateStrokeStyle(&D2D1_STROKE_STYLE_PROPERTIES { startCap: if round { D2D1_CAP_STYLE_ROUND } else { D2D1_CAP_STYLE_FLAT }, endCap: if round { D2D1_CAP_STYLE_ROUND } else { D2D1_CAP_STYLE_FLAT }, lineJoin: D2D1_LINE_JOIN_ROUND, miterLimit: 10., ..Default::default() }, None).unwrap() };
    let wide = path(|s| unsafe { s.SetFillMode(D2D1_FILL_MODE_WINDING); let _ = g.Widen(w as f32, &st, None, 0.2, s); }); path(|s| unsafe { let _ = wide.Outline(None, 0.2, s); })
}
pub fn fill_has(g: &Geo, p: Pt) -> bool { unsafe { g.FillContainsPoint(v2(p), None, 0.2).map(|b| b.as_bool()).unwrap_or(false) } }
pub fn stroke_has(g: &Geo, w: f64, p: Pt) -> bool { unsafe { g.StrokeContainsPoint(v2(p), w as f32, &gx().pens[Pen::Round as usize], None, 0.2).map(|b| b.as_bool()).unwrap_or(false) } }

fn svg(d: &str) -> Geo {
    let mut t: Vec<(char, Vec<f64>)> = vec![]; let mut n = String::new();
    let flush = |n: &mut String, t: &mut Vec<(char, Vec<f64>)>| { if let Ok(v) = n.parse() { t.last_mut().unwrap().1.push(v); } n.clear(); };
    for c in d.chars() { match c { 'A'..='Z' => { flush(&mut n, &mut t); t.push((c, vec![])); } ' ' | ',' => flush(&mut n, &mut t), '-' if !n.is_empty() => { flush(&mut n, &mut t); n.push(c); } _ => n.push(c) } } flush(&mut n, &mut t);
    let filled = !t.iter().any(|c| c.0 == 'M') || t.iter().filter(|c| c.0 == 'Z').count() == t.iter().filter(|c| c.0 == 'M').count();
    path(|s| unsafe {
        let mut p = pt(0., 0.); let mut open = false; let mut start = p;
        for (c, a) in &t { match c {
            'M' => { if open { s.EndFigure(D2D1_FIGURE_END_OPEN); } p = pt(a[0], a[1]); start = p; s.BeginFigure(v2(p), if filled { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW }); open = true; }
            'L' => for q in a.chunks(2) { p = pt(q[0], q[1]); s.AddLine(v2(p)); }, 'H' => for x in a { p.x = *x; s.AddLine(v2(p)); }, 'V' => for y in a { p.y = *y; s.AddLine(v2(p)); },
            'C' => for q in a.chunks(6) { p = pt(q[4], q[5]); s.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v2(pt(q[0], q[1])), point2: v2(pt(q[2], q[3])), point3: v2(p) }); },
            'A' => for q in a.chunks(7) { p = pt(q[5], q[6]); s.AddArc(&D2D1_ARC_SEGMENT { point: v2(p), size: D2D_SIZE_F { width: q[0] as f32, height: q[1] as f32 }, rotationAngle: q[2] as f32, arcSize: if q[3] > 0. { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL }, sweepDirection: if q[4] > 0. { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE } }); },
            'Z' => { s.EndFigure(D2D1_FIGURE_END_CLOSED); open = false; p = start; } _ => {}
        } }
        if open { s.EndFigure(D2D1_FIGURE_END_OPEN); }
    })
}

// ---- Yazı ----
#[derive(Clone)] pub struct Text { pub l: IDWriteTextLayout, pub w: f64, pub wt: f64, pub h: f64 } // w: sondaki boşluksuz, wt: boşluklu genişlik
pub fn text(s: &str, f: Font, size: f64, weight: i32) -> Text { text16(&s.encode_utf16().collect::<Vec<_>>(), f, size, weight, None) }
/// `wrap`: verilirse o genişlikte satır kaydırır.
pub fn text16(s: &[u16], f: Font, size: f64, weight: i32, wrap: Option<f64>) -> Text { unsafe {
    let x = gx(); let l = x.dw.CreateTextLayout(s, &x.fmt(f, size, weight), wrap.unwrap_or(1e6) as f32, 1e6).unwrap(); if wrap.is_none() { let _ = l.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP); }
    measure(l)
} }
fn measure(l: IDWriteTextLayout) -> Text { let mut m = DWRITE_TEXT_METRICS::default(); unsafe { let _ = l.GetMetrics(&mut m); } Text { l, w: m.width as f64, wt: m.widthIncludingTrailingWhitespace as f64, h: m.height as f64 } }
impl Text {
    pub fn lines(&self) -> usize { let mut n = 0; unsafe { let _ = self.l.GetLineMetrics(None, &mut n); } n as usize }
    /// Sabit satır aralığı (WPF BlockLineHeight).
    pub fn line_height(self, h: f64) -> Text { unsafe { let _ = self.l.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, h as f32, h as f32 * 0.8); } measure(self.l) }
    pub fn bold(self, from: u32, n: u32, w: i32) -> Text { unsafe { let _ = self.l.SetFontWeight(DWRITE_FONT_WEIGHT(w), DWRITE_TEXT_RANGE { startPosition: from, length: n }); } measure(self.l) }
    /// Sığmayanı … ile keser.
    pub fn trim(self, w: f64, h: f64) -> Text { unsafe {
        if let Ok(e) = gx().dw.CreateEllipsisTrimmingSign(&self.l) { let _ = self.l.SetTrimming(&DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 }, &e); }
        let _ = self.l.SetMaxWidth(w as f32); let _ = self.l.SetMaxHeight(h as f32); let mut t = measure(self.l); t.w = t.w.min(w); t.h = t.h.min(h); t
    } }
    /// İmlecin sol üstü ve satır yüksekliği.
    pub fn caret(&self, i: usize) -> (Pt, f64) { let (mut x, mut y, mut m) = (0., 0., DWRITE_HIT_TEST_METRICS::default()); unsafe { let _ = self.l.HitTestTextPosition(i as u32, false, &mut x, &mut y, &mut m); } (pt(x as f64, y as f64), m.height as f64) }
    pub fn hit(&self, p: Pt) -> usize { let (mut t, mut i, mut m) = (BOOL(0), BOOL(0), DWRITE_HIT_TEST_METRICS::default()); unsafe { let _ = self.l.HitTestPoint(p.x as f32, p.y as f32, &mut t, &mut i, &mut m); } m.textPosition as usize + if t.as_bool() { m.length as usize } else { 0 } }
    pub fn ranges(&self, a: usize, b: usize) -> Vec<R> { unsafe {
        let mut n = 0; let _ = self.l.HitTestTextRange(a as u32, (b - a) as u32, 0., 0., None, &mut n); let mut v = vec![DWRITE_HIT_TEST_METRICS::default(); n as usize];
        if n == 0 || self.l.HitTestTextRange(a as u32, (b - a) as u32, 0., 0., Some(&mut v), &mut n).is_err() { return vec![]; } v.iter().map(|m| r(m.left as f64, m.top as f64, m.width as f64, m.height as f64)).collect()
    } }
    /// Harflerin dış çizgisi (yazı halesi için).
    pub fn outline(&self, at: Pt) -> Geo {
        let gs: Rc<RefCell<Vec<Option<Geo>>>> = Default::default(); let re: IDWriteTextRenderer = Outliner(gs.clone()).into(); unsafe { let _ = self.l.Draw(None, &re, at.x as f32, at.y as f32); }
        let v = gs.borrow(); unsafe { gx().d2.CreateGeometryGroup(D2D1_FILL_MODE_WINDING, &v).unwrap().into() }
    }
}
#[implement(IDWriteTextRenderer)] struct Outliner(Rc<RefCell<Vec<Option<Geo>>>>);
impl IDWritePixelSnapping_Impl for Outliner_Impl {
    fn IsPixelSnappingDisabled(&self, _: *const core::ffi::c_void) -> Result<BOOL> { Ok(BOOL(1)) }
    fn GetCurrentTransform(&self, _: *const core::ffi::c_void, t: *mut DWRITE_MATRIX) -> Result<()> { unsafe { *t = DWRITE_MATRIX { m11: 1., m22: 1., ..Default::default() }; } Ok(()) }
    fn GetPixelsPerDip(&self, _: *const core::ffi::c_void) -> Result<f32> { Ok(1.) }
}
impl IDWriteTextRenderer_Impl for Outliner_Impl {
    fn DrawGlyphRun(&self, _: *const core::ffi::c_void, x: f32, y: f32, _: DWRITE_MEASURING_MODE, run: *const DWRITE_GLYPH_RUN, _: *const DWRITE_GLYPH_RUN_DESCRIPTION, _: Ref<'_, IUnknown>) -> Result<()> { unsafe {
        let u = &*run; let Some(face) = &*u.fontFace else { return Ok(()) };
        let g = path(|s| { s.SetFillMode(D2D1_FILL_MODE_WINDING); let _ = face.GetGlyphRunOutline(u.fontEmSize, u.glyphIndices, Some(u.glyphAdvances), Some(u.glyphOffsets), u.glyphCount, u.isSideways.as_bool(), u.bidiLevel % 2 == 1, s); });
        self.0.borrow_mut().push(Some(gx().d2.CreateTransformedGeometry(&g, &Matrix3x2::translation(x, y))?.into())); Ok(())
    } }
    fn DrawUnderline(&self, _: *const core::ffi::c_void, _: f32, _: f32, _: *const DWRITE_UNDERLINE, _: Ref<'_, IUnknown>) -> Result<()> { Ok(()) }
    fn DrawStrikethrough(&self, _: *const core::ffi::c_void, _: f32, _: f32, _: *const DWRITE_STRIKETHROUGH, _: Ref<'_, IUnknown>) -> Result<()> { Ok(()) }
    fn DrawInlineObject(&self, _: *const core::ffi::c_void, _: f32, _: f32, _: Ref<'_, IDWriteInlineObject>, _: BOOL, _: BOOL, _: Ref<'_, IUnknown>) -> Result<()> { Ok(()) }
}

// ---- Yüzey ----
/// Bellekteki çizim alanı. `opaque` değilse pikseller alfayla çarpılmış BGRA'dır (katmanlı pencere, dışa aktarma).
pub struct Surface { pub w: i32, pub h: i32, pub dc: HDC, bmp: HBITMAP, old: HGDIOBJ, bits: *mut u8, rt: ID2D1DCRenderTarget, br: ID2D1SolidColorBrush, imgs: RefCell<Vec<(Key, ID2D1Bitmap, bool)>>, partial: Cell<bool>, bound: Cell<IR> }
type Key = (u64, u64, i64, i64, IR);
impl Surface {
    pub fn new(w: i32, h: i32, opaque: bool) -> Surface { unsafe {
        let (w, h) = (w.max(1), h.max(1)); let dc = CreateCompatibleDC(None);
        let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let mut bits = std::ptr::null_mut(); let bmp = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0).expect("Çizim belleği ayrılamadı"); let old = SelectObject(dc, bmp.into());
        let x = gx(); let rt = x.d2.CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES { r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE, pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: if opaque { D2D1_ALPHA_MODE_IGNORE } else { D2D1_ALPHA_MODE_PREMULTIPLIED } }, dpiX: 96., dpiY: 96., ..Default::default() }).unwrap();
        if !opaque { rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE); }
        rt.BindDC(dc, &RECT { left: 0, top: 0, right: w, bottom: h }).unwrap(); let br = rt.CreateSolidColorBrush(&cf(BLACK), None).unwrap();
        Surface { w, h, dc, bmp, old, bits: bits as _, rt, br, imgs: Default::default(), partial: Cell::new(false), bound: Cell::new(ir(0, 0, w, h)) }
    } }
    pub fn px(&mut self) -> &mut [u8] { unsafe { let _ = GdiFlush(); std::slice::from_raw_parts_mut(self.bits, (self.w as usize) * (self.h as usize) * 4) } }
    pub fn draw(&self, f: impl FnOnce(&P)) { self.draw_in(ir(0, 0, self.w, self.h), f) }
    /// Yalnız `q` içine çizer; koordinatlar yine tüm yüzeye göredir. Direct2D her çizimde bağlı alanın tümünü taşır:
    /// büyük yüzeyde küçük bir parça için bu, `draw`dan kat kat hızlıdır.
    pub fn draw_in(&self, q: IR, f: impl FnOnce(&P)) {
        let (x, y) = (q.x.clamp(0, self.w), q.y.clamp(0, self.h)); let q = ir(x, y, q.right().clamp(x, self.w) - x, q.bottom().clamp(y, self.h) - y); if q.w < 1 || q.h < 1 { return; }
        if self.bound.replace(q) != q { unsafe { let _ = self.rt.BindDC(self.dc, &RECT { left: q.x, top: q.y, right: q.right(), bottom: q.bottom() }); } }
        unsafe { self.rt.BeginDraw(); } let p = P { s: self, z: Cell::new((1., 0., 0.)), stack: Default::default(), soft: Cell::new(false) }; p.set(1., 0., 0.); f(&p); while p.pop() {}
        unsafe { let _ = self.rt.EndDraw(None, None); } if self.partial.take() { return; } let mut m = self.imgs.borrow_mut(); m.retain(|e| e.2); m.iter_mut().for_each(|e| e.2 = false);
    }
    /// Düz (çarpılmamış) BGRA kopya.
    pub fn to_img(&mut self) -> Img {
        let (w, h) = (self.w, self.h); let mut v = self.px().to_vec();
        for q in v.chunks_exact_mut(4) { let a = q[3] as u32; if a != 255 && a != 0 { for c in &mut q[..3] { *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8; } } } Raster::new(w, h, v)
    }
}
impl Drop for Surface { fn drop(&mut self) { unsafe { SelectObject(self.dc, self.old); let _ = DeleteObject(self.bmp.into()); let _ = DeleteDC(self.dc); } } }

enum Clip { Axis, Layer }
/// Çizici. `set(z, ox, oy)`: sonraki her şey cihaz = nokta * z + o ile yerleşir.
pub struct P<'a> { s: &'a Surface, z: Cell<(f64, f64, f64)>, stack: RefCell<Vec<Clip>>, /** Büyüteç yumuşatılsın mı (dosyaya çıktı)? */ pub soft: Cell<bool> }
impl P<'_> {
    pub fn set(&self, z: f64, ox: f64, oy: f64) { self.z.set((z, ox, oy)); unsafe { self.s.rt.SetTransform(&Matrix3x2 { M11: z as f32, M12: 0., M21: 0., M22: z as f32, M31: (ox - self.s.bound.get().x as f64) as f32, M32: (oy - self.s.bound.get().y as f64) as f32 }); } }
    pub fn view(&self) -> (f64, f64, f64) { self.z.get() }
    pub fn size(&self) -> (i32, i32) { (self.s.w, self.s.h) }
    /// Bu boyama yalnız pencerenin bir bölümünü tazeliyor: görüntü önbelleği boşaltılmasın.
    pub fn partial(&self) { self.s.partial.set(true); }
    /// Dama deseni (saydam bölgeler için). Cihaz pikseliyle çalışır.
    pub fn checker(&self, q: R, cell: i32, a: Col, b: Col) { unsafe {
        let n = cell * 2; let px: Vec<u8> = (0..n * n).flat_map(|i| { let c = if (i % n < cell) == (i / n < cell) { b } else { a }; [c.b, c.g, c.r, 255] }).collect(); let bmp = self.upload(&px, n, n); let old = self.z.get(); self.set(1., 0., 0.);
        if let Ok(br) = self.s.rt.CreateBitmapBrush(&bmp, Some(&D2D1_BITMAP_BRUSH_PROPERTIES { extendModeX: D2D1_EXTEND_MODE_WRAP, extendModeY: D2D1_EXTEND_MODE_WRAP, interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_NEAREST_NEIGHBOR }), None) { self.s.rt.FillRectangle(&rf(q), &br); } self.set(old.0, old.1, old.2);
    } }
    fn b(&self, c: Col) -> &ID2D1SolidColorBrush { unsafe { self.s.br.SetColor(&cf(c)); } &self.s.br }
    pub fn clear(&self, c: Col) { unsafe { self.s.rt.Clear(Some(&cf(c))); } }
    pub fn rect(&self, q: R, c: Col) { unsafe { self.s.rt.FillRectangle(&rf(q), self.b(c)); } }
    pub fn rr(&self, q: R, rad: f64, c: Col) { unsafe { self.s.rt.FillRoundedRectangle(&rr(q, rad), self.b(c)); } }
    pub fn el(&self, o: Pt, rx: f64, ry: f64, c: Col) { unsafe { self.s.rt.FillEllipse(&D2D1_ELLIPSE { point: v2(o), radiusX: rx as f32, radiusY: ry as f32 }, self.b(c)); } }
    pub fn s_rect(&self, q: R, c: Col, w: f64) { unsafe { self.s.rt.DrawRectangle(&rf(q), self.b(c), w as f32, None); } }
    pub fn s_rr(&self, q: R, rad: f64, c: Col, w: f64) { unsafe { self.s.rt.DrawRoundedRectangle(&rr(q, rad), self.b(c), w as f32, None); } }
    pub fn s_el(&self, o: Pt, rx: f64, ry: f64, c: Col, w: f64) { unsafe { self.s.rt.DrawEllipse(&D2D1_ELLIPSE { point: v2(o), radiusX: rx as f32, radiusY: ry as f32 }, self.b(c), w as f32, None); } }
    /// WPF Border gibi: kenarlık kutunun içinde kalır.
    pub fn border(&self, q: R, rad: f64, fill: Col, line: Col) { self.rr(q.inflate(-0.5, -0.5), rad - 0.5, fill); self.edge(q, rad, line); }
    /// Kutunun içinde, tam sayıda piksel kalınlığında 1 birimlik çizgi.
    pub fn edge(&self, q: R, rad: f64, line: Col) { let z = self.z.get().0; let t = z.round_ties_even().max(1.) / z; self.s_rr(q.inflate(-t / 2., -t / 2.), rad - t / 2., line, t); }
    pub fn line(&self, a: Pt, b: Pt, c: Col, w: f64, p: Pen) { unsafe { self.s.rt.DrawLine(v2(a), v2(b), self.b(c), w as f32, &gx().pens[p as usize]); } }
    pub fn geo(&self, g: &Geo, c: Col) { unsafe { self.s.rt.FillGeometry(g, self.b(c), None); } }
    pub fn s_geo(&self, g: &Geo, c: Col, w: f64, p: Pen) { unsafe { self.s.rt.DrawGeometry(g, self.b(c), w as f32, &gx().pens[p as usize]); } }
    pub fn text(&self, t: &Text, at: Pt, c: Col) { unsafe { self.s.rt.DrawTextLayout(v2(at), &t.l, self.b(c), D2D1_DRAW_TEXT_OPTIONS_CLIP); } }
    /// 24 birimlik simgeyi `box_` içine çizer.
    pub fn icon(&self, d: &'static str, at: Pt, size: f64, c: Col) { let (z, ox, oy) = self.z.get(); let k = size / 24.; self.set(z * k, ox + at.x * z, oy + at.y * z); self.s_geo(&gx().icon(d), c, 2., Pen::Icon); self.set(z, ox, oy); }
    /// Marka gibi dolu yolları `h` yüksekliğine ölçekler (`top`: yolun en üst y'si, `full`: toplam yüksekliği).
    pub fn mark(&self, d: &'static str, at: Pt, h: f64, top: f64, full: f64, c: Col) { let (z, ox, oy) = self.z.get(); let k = h / full; self.set(z * k, ox + at.x * z, oy + (at.y - top * k) * z); self.geo(&gx().icon(d), c); self.set(z, ox, oy); }
    fn grad_brush(&self, a: Pt, b: Pt, c0: Col, c1: Col) -> ID2D1LinearGradientBrush { unsafe {
        let st = [D2D1_GRADIENT_STOP { position: 0., color: cf(c0) }, D2D1_GRADIENT_STOP { position: 1., color: cf(c1) }]; let sc = self.s.rt.CreateGradientStopCollection(&st, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).unwrap();
        self.s.rt.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: v2(a), endPoint: v2(b) }, None, &sc).unwrap()
    } }
    /// Açılı geçişle dolu yuvarlak kutu (WPF'teki göreli başlangıç/bitiş noktaları).
    pub fn grad(&self, q: R, rad: f64, c0: Col, c1: Col, p0: Pt, p1: Pt) { let f = |p: Pt| pt(q.x + p.x * q.w, q.y + p.y * q.h); let b = self.grad_brush(f(p0), f(p1), c0, c1); unsafe { self.s.rt.FillRoundedRectangle(&rr(q, rad), &b); } }
    pub fn clip(&self, q: R) { unsafe { self.s.rt.PushAxisAlignedClip(&rf(q), D2D1_ANTIALIAS_MODE_ALIASED); } self.stack.borrow_mut().push(Clip::Axis); }
    pub fn clip_geo(&self, g: &Geo, opacity: f64) { self.layer(Some(g), opacity) }
    fn layer(&self, g: Option<&Geo>, opacity: f64) { unsafe {
        let lp = D2D1_LAYER_PARAMETERS { contentBounds: D2D_RECT_F { left: f32::MIN / 4., top: f32::MIN / 4., right: f32::MAX / 4., bottom: f32::MAX / 4. }, geometricMask: std::mem::ManuallyDrop::new(g.cloned()), maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, maskTransform: Matrix3x2::identity(), opacity: opacity as f32, opacityBrush: std::mem::ManuallyDrop::new(None), layerOptions: D2D1_LAYER_OPTIONS_NONE };
        self.s.rt.PushLayer(&lp, None); let mut lp = lp; std::mem::ManuallyDrop::drop(&mut lp.geometricMask); self.stack.borrow_mut().push(Clip::Layer);
    } }
    pub fn pop(&self) -> bool { let c = self.stack.borrow_mut().pop(); unsafe { match c { Some(Clip::Axis) => self.s.rt.PopAxisAlignedClip(), Some(Clip::Layer) => self.s.rt.PopLayer(), None => return false } } true }
    fn upload(&self, px: &[u8], w: i32, h: i32) -> ID2D1Bitmap { unsafe { self.s.rt.CreateBitmap(D2D_SIZE_U { width: w as u32, height: h as u32 }, Some(px.as_ptr() as _), w as u32 * 4, &D2D1_BITMAP_PROPERTIES { pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96., dpiY: 96. }).unwrap() } }
    /// `i`nin `src` bölümünü büyütürken yumuşatarak çizer (büyüteç).
    pub fn img_soft(&self, i: &Raster, src: IR, dst: R) {
        let b = self.upload(&i.crop(src).px, src.w, src.h); unsafe { self.s.rt.DrawBitmap(&b, Some(&rf(dst)), 1., D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None); }
    }
    /// Görüntüyü `dst` kutusuna çizer. `clip` (çizim koordinatı) dışına düşen kısım hesaplanmaz.
    pub fn img(&self, i: &Raster, dst: R, opacity: f64, clip: Option<R>) {
        let (z, ox, oy) = self.z.get(); let dev = |q: R| r(q.x * z + ox, q.y * z + oy, q.w * z, q.h * z); let d = dev(dst); let Some(mut v) = d.intersect(r(0., 0., self.s.w as f64, self.s.h as f64)) else { return };
        if let Some(c) = clip { match v.intersect(dev(c)) { Some(q) => v = q, None => return } }
        let view = ir(v.x.floor() as i32, v.y.floor() as i32, 0, 0); let view = IR { w: v.right().ceil() as i32 - view.x, h: v.bottom().ceil() as i32 - view.y, ..view }; if view.w < 1 || view.h < 1 { return; }
        let zz = d.w / i.w as f64; let even = (zz - d.h / i.h as f64).abs() * i.h as f64 <= 0.75; self.set(1., 0., 0.); let im = D2D1_BITMAP_INTERPOLATION_MODE_LINEAR;
        // Eşit oranlı ölçek kendi (alan ortalamalı) ölçekleyicimizden geçer; yalnız görünen kısım belleğe alınır
        let key: Key = if even { (i.id, zz.to_bits(), (d.x * 64.) as i64, (d.y * 64.) as i64, view) } else { (i.id, 0, 0, 0, IR::default()) };
        let bmp = self.s.imgs.borrow_mut().iter_mut().find(|e| e.0 == key).map(|e| { e.2 = true; e.1.clone() });
        let bmp = bmp.unwrap_or_else(|| { let b = if even { self.upload(&pixels::scale_view(i, zz, d.x, d.y, view), view.w, view.h) } else { self.upload(&pixels::scale_view(i, 1., 0., 0., i.rect()), i.w, i.h) }; self.s.imgs.borrow_mut().push((key, b.clone(), true)); b });
        unsafe { if even { self.s.rt.DrawBitmap(&bmp, Some(&rf(view.rf())), opacity as f32, im, None); } else { self.s.rt.DrawBitmap(&bmp, Some(&rf(d)), opacity as f32, im, None); } } self.set(z, ox, oy);
    }
}

/// Yumuşak gölgeyi doğrudan piksellere (siyah, çarpılmış alfa) yazar. Ölçüler cihaz pikselidir.
pub fn shadow(px: &mut [u8], w: i32, h: i32, q: R, rad: f64, blur: f64, dx: f64, dy: f64, opacity: f64) {
    let q = q.offset(dx, dy); let sig = blur / 3.; let n = ((((12. * sig * sig / 3. + 1.).sqrt() - 1.) / 2.).round() as usize).max(1);
    // Büyük kutuda orta sütun ve satırlar birbirinin aynıdır: küçüğü hesaplanıp çoğaltılır
    let same = |at: f64, size: f64, len: i32| { let (e, m) = (3 * n as i32 + 1, rad + 3. * n as f64 + 2.); let lo = ((at + m).floor() as i32).max(e); let hi = ((at + size - m - 1.).floor() as i32).min(len - e); (lo.max(0) as usize, (hi - lo - 1).max(0) as usize) };
    let ((xm, cx), (ym, cy)) = (same(q.x, q.w, w), same(q.y, q.h, h));
    let (fw, w, h, q) = (w as usize, w as usize - cx, h as usize - cy, r(q.x, q.y, q.w - cx as f64, q.h - cy as f64)); let mut a = vec![0f32; w * h];
    for y in 0..h { for x in 0..w { // yuvarlak kutuya işaretli uzaklık → kenar yumuşatması
        let c = q.center(); let e = pt((x as f64 + 0.5 - c.x).abs() - q.w / 2. + rad, (y as f64 + 0.5 - c.y).abs() - q.h / 2. + rad); let d = pt(e.x.max(0.), e.y.max(0.)).len() + e.x.max(e.y).min(0.) - rad; a[y * w + x] = (0.5 - d).clamp(0., 1.) as f32;
    } }
    let mut b = vec![0f32; w * h];
    let pass = |s: &[f32], d: &mut [f32], lines: usize, len: usize, st: usize, sd: usize| for l in 0..lines { let g = |i: isize| if i < 0 || i >= len as isize { 0. } else { s[l * sd + i as usize * st] }; let mut t: f32 = (0..=n as isize).map(g).sum(); for i in 0..len { d[l * sd + i * st] = t / (2 * n + 1) as f32; t += g((i + n + 1) as isize) - g(i as isize - n as isize); } };
    for _ in 0..3 { pass(&a, &mut b, h, w, 1, w); pass(&b, &mut a, w, h, w, 1); }
    for (y, row) in px.chunks_exact_mut(fw * 4).enumerate() {
        let sy = if y < ym { y } else if y <= ym + cy { ym } else { y - cy }; let s = &a[sy * w..][..w];
        for (x, o) in row.chunks_exact_mut(4).enumerate() { let v = s[if x < xm { x } else if x <= xm + cx { xm } else { x - cx }]; o[0] = 0; o[1] = 0; o[2] = 0; o[3] = (v.max(0.) as f64 * opacity * 255.).round().min(255.) as u8; }
    }
}
