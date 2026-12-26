//! Belge: görüntü, kırpma alanı, çizimler, arka plan ve geri alma yığını. Oturum dosyasına olduğu gibi yazılır.
use crate::{geom::*, render, settings};
use serde::{Deserialize, Serialize};
use std::{cell::{Cell, RefCell}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Serialize, Deserialize)]
pub enum Kind { Select, Arrow, Text, Ruler, Rect, Backdrop, Pen, Magnifier, Blur, Highlight, Spotlight, Counter, Oval, Line, Image, Cut }
impl Kind { pub fn name(self) -> String { format!("{self:?}") } }

thread_local! { static RNG: Cell<u64> = Cell::new(SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) | 1); }
pub fn rand() -> u64 { let mut x = RNG.get(); x ^= x << 13; x ^= x >> 7; x ^= x << 17; RNG.set(x); x }

pub type CacheKey = (u64, IR, u64, i32);
/// Tek bir çizim nesnesi. Noktalar görüntü pikselindedir.
#[derive(Clone, Serialize, Deserialize)]
pub struct Ann {
    pub id: u64, pub kind: Kind, pub p: Vec<Pt>, pub color: Col, pub size: f64, pub opacity: f64, pub style: i32, pub number: i32, pub seed: u64, pub text: String, #[serde(with = "crate::session::opt_img")] pub image: Option<Img>, pub expands: bool,
    #[serde(skip)] pub cache: RefCell<Option<(CacheKey, Img)>>,
}
impl Ann {
    pub fn new(kind: Kind) -> Ann { Ann { id: rand(), kind, p: vec![], color: rgb(255, 0, 0), size: 4., opacity: 1., style: 0, number: 0, seed: rand(), text: String::new(), image: None, expands: false, cache: Default::default() } }
    pub fn dup(&self) -> Ann { Ann { id: rand(), ..self.clone() } }
    pub fn is_box(&self) -> bool { matches!(self.kind, Kind::Rect | Kind::Oval | Kind::Blur | Kind::Spotlight | Kind::Image) }
    pub fn rect(&self) -> R { R::pts(self.p[0], *self.p.last().unwrap()) }
    pub fn shift(&mut self, v: Pt) { for p in &mut self.p { *p += v; } }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Backdrop { pub padding: f64, pub shadow: f64, pub outer: f64, pub inner: f64, pub inset: f64, pub a: Col, pub b: Col, pub angle: f64 }
impl Default for Backdrop { fn default() -> Self { Backdrop { padding: 60., shadow: 5., outer: 0., inner: 12., inset: 0., a: rgb(0xD9, 0xF2, 0x6B), b: rgb(0x8F, 0xCF, 0x63), angle: 60. } } }

#[derive(Clone, Serialize, Deserialize)]
struct State { #[serde(with = "crate::session::img")] r: Img, c: R, i: Vec<Ann>, b: Option<Backdrop> }
#[derive(Clone, Serialize, Deserialize)]
pub struct Doc {
    #[serde(with = "crate::session::img")] pub raster: Img, pub crop: R, pub items: Vec<Ann>, pub back: Option<Backdrop>, pub source: Option<String>, undo: Vec<State>, redo: Vec<State>, #[serde(skip)] last: Option<(String, Instant)>,
}
impl Doc {
    pub fn new(r: Img) -> Doc { Doc { crop: r.rect().rf(), raster: r, items: vec![], back: None, source: None, undo: vec![], redo: vec![], last: None } }
    pub fn full(&self) -> R { self.raster.rect().rf() }
    pub fn get(&self, id: u64) -> Option<&Ann> { self.items.iter().find(|a| a.id == id) }
    pub fn get_mut(&mut self, id: u64) -> Option<&mut Ann> { self.items.iter_mut().find(|a| a.id == id) }
    fn snap(&self) -> State { State { r: self.raster.clone(), c: self.crop, i: self.items.clone(), b: self.back.clone() } }
    fn load(&mut self, s: State) { self.raster = s.r; self.crop = s.c; self.items = s.i; self.back = s.b; self.last = None; }
    /// Değişiklikten ÖNCE çağrılır. Aynı etiketli hızlı ardışık değişiklikler tek adım sayılır.
    pub fn checkpoint(&mut self, tag: Option<&str>) {
        if let (Some(t), Some((l, at))) = (tag, &mut self.last) { if t == l && at.elapsed() < Duration::from_secs(1) { *at = Instant::now(); return; } }
        self.undo.push(self.snap()); self.redo.clear(); self.last = tag.map(|t| (t.into(), Instant::now()));
    }
    pub fn drop_checkpoint(&mut self) { self.undo.pop(); self.last = None; }
    pub fn can_undo(&self) -> bool { !self.undo.is_empty() }
    pub fn can_redo(&self) -> bool { !self.redo.is_empty() }
    pub fn undo(&mut self) { if let Some(s) = self.undo.pop() { self.redo.push(self.snap()); self.load(s); } }
    pub fn redo(&mut self) { if let Some(s) = self.redo.pop() { self.undo.push(self.snap()); self.load(s); } }
    /// Belgenin (geri alma adımları dahil) kullandığı tüm görüntüler.
    pub fn rasters(&self) -> Vec<Img> { let mut v = vec![self.raster.clone()]; let mut add = |i: &[Ann]| v.extend(i.iter().filter_map(|a| a.image.clone())); add(&self.items); for s in self.undo.iter().chain(&self.redo) { add(&s.i); } v.extend(self.undo.iter().chain(&self.redo).map(|s| s.r.clone())); v.sort_by_key(|r| r.id); v.dedup_by_key(|r| r.id); v }

    /// Kırpma alanı + dışına taşan çizimler, tam piksele yuvarlanmış.
    pub fn canvas(&self) -> R {
        let mut q = self.crop; if settings::with(|s| s.expand_canvas) { for a in self.items.iter().filter(|a| a.expands) { q = q.union(render::bounds(a)); } }
        let (x, y) = (q.x.floor(), q.y.floor()); r(x, y, q.right().ceil() - x, q.bottom().ceil() - y)
    }
    pub fn outer(&self) -> R { let c = self.canvas(); match &self.back { Some(b) => { let p = (b.padding + b.inset).round_ties_even(); c.inflate(p, p) } None => c } }
    pub fn set_crop(&mut self, q: R) { self.checkpoint(None); self.crop = q; for a in &mut self.items { a.expands = false; } }
    /// Her şeyi tek görüntüye indirger.
    pub fn rasterize(&mut self) { self.checkpoint(None); self.raster = render::export(self, None); self.crop = self.full(); self.items.clear(); self.back = None; }

    pub fn rotate(&mut self, cw: bool) {
        self.checkpoint(None); let (w, h) = (self.raster.w as f64, self.raster.h as f64); let t = |p: Pt| if cw { pt(h - p.y, p.x) } else { pt(p.y, w - p.x) };
        self.raster = turn(&self.raster, cw); self.crop = R::pts(t(self.crop.tl()), t(self.crop.br()));
        for a in &mut self.items {
            if a.kind == Kind::Text { let b = render::text_box(a); let c = t(b.center()); let d = pt(c.x - b.w / 2., c.y - b.h / 2.) - b.tl(); a.p[0] += d; if a.p.len() > 1 { a.p[1] = t(a.p[1]); } continue; }
            if a.is_box() { let b = a.rect(); let b = R::pts(t(b.tl()), t(b.br())); a.p = vec![b.tl(), b.br()]; if let Some(i) = &a.image { a.image = Some(turn(i, cw)); } } else { for p in &mut a.p { *p = t(*p); } }
        }
    }
    /// `a`..`b` arasındaki şeridi atıp iki yanı birleştirir. `x`: dikey şerit (genişlik kısalır). Geriye bir şey kalmayacaksa dokunmaz.
    pub fn cut(&mut self, x: bool, a: f64, b: f64, mark: Option<(Col, f64)>) -> bool {
        let n = b - a; if n < 1. { return false; } let n0 = if a < 0. { b.min(0.) - a } else { 0. }; // görüntü hep 0'dan başlar
        let f = |v: f64| if v <= a { v } else if v < b { a } else { v - n } + n0; let g = |p: Pt| if x { pt(f(p.x), p.y) } else { pt(p.x, f(p.y)) }; let ax = |p: Pt| if x { p.x } else { p.y }; let inside = |p: Pt| ax(p) > a && ax(p) < b;
        let crop = R::pts(g(self.crop.tl()), g(self.crop.br())); if crop.w < 1. || crop.h < 1. { return false; } let Some(raster) = cut_px(&self.raster, x, a as i32, b as i32) else { return false };
        self.checkpoint(None); self.raster = raster; self.crop = crop;
        self.items.retain_mut(|i| {
            if i.p.iter().all(|p| inside(*p)) || matches!(i.kind, Kind::Text | Kind::Counter) && inside(i.p[0]) { return false; }
            if let Some(m) = &i.image { let q = i.rect(); let (o, k) = if x { (q.x, m.w as f64 / q.w) } else { (q.y, m.h as f64 / q.h) }; let z = |v: f64| ((v - o) * k).round().clamp(-1e9, 1e9) as i32; match cut_px(m, x, z(a), z(b)) { Some(m) => i.image = Some(m), None => return false } }
            for p in &mut i.p { *p = g(*p); } !i.is_box() || { let q = i.rect(); q.w >= 1. && q.h >= 1. }
        });
        if let Some((c, z)) = mark { let q = self.crop; let j = a + n0; let mut l = Ann::new(Kind::Line); l.style = 1; l.color = c; l.size = z; l.p = if x { vec![pt(j, q.y), pt(j, q.bottom())] } else { vec![pt(q.x, j), pt(q.right(), j)] }; self.items.push(l); } true
    }
    pub fn resize(&mut self, f: f64) {
        self.checkpoint(None); let q = |v: f64| (v * f).round_ties_even(); let (w, h) = (q(self.raster.w as f64).max(1.) as i32, q(self.raster.h as f64).max(1.) as i32); self.raster = crate::output::resample(&self.raster, w, h);
        self.crop = r(q(self.crop.x), q(self.crop.y), q(self.crop.w).max(1.), q(self.crop.h).max(1.)); for a in &mut self.items { for p in &mut a.p { *p = *p * f; } a.size *= f; }
    }
}
/// Şeridi çıkarılmış görüntü; şerit dışarıdaysa aynısı, hiç piksel kalmıyorsa None.
fn cut_px(s: &Img, x: bool, a: i32, b: i32) -> Option<Img> {
    let len = if x { s.w } else { s.h }; let (a, b) = (a.clamp(0, len), b.clamp(0, len)); if b <= a { return Some(s.clone()); } let left = len - (b - a); if left < 1 { return None; }
    let row = s.w as usize * 4; let (a, b) = (a as usize, b as usize); let (w, h) = if x { (left, s.h) } else { (s.w, left) }; let mut o = Vec::with_capacity(w as usize * h as usize * 4);
    if x { for r in s.px.chunks_exact(row) { o.extend_from_slice(&r[..a * 4]); o.extend_from_slice(&r[b * 4..]); } } else { o.extend_from_slice(&s.px[..a * row]); o.extend_from_slice(&s.px[b * row..]); } Some(Raster::new(w, h, o))
}
fn turn(s: &Raster, cw: bool) -> Img {
    let (w, h) = (s.w as usize, s.h as usize); let mut o = vec![0u8; s.px.len()]; // yeni boyut h×w
    for y in 0..w { for x in 0..h { let (sx, sy) = if cw { (y, h - 1 - x) } else { (w - 1 - y, x) }; let (d, i) = ((y * h + x) * 4, (sy * w + sx) * 4); o[d..d + 4].copy_from_slice(&s.px[i..i + 4]); } }
    Raster::new(s.h, s.w, o)
}
