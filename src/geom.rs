//! Ortak veri türleri. Koordinatlar C# sürümündeki gibi f64; pikseller düz (çarpılmamış) BGRA.
use std::ops::*;
use std::sync::{atomic::{AtomicU64, Ordering}, Arc};

#[derive(Clone, Copy, PartialEq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Pt { pub x: f64, pub y: f64 }
pub const fn pt(x: f64, y: f64) -> Pt { Pt { x, y } }
impl Pt {
    pub fn len(self) -> f64 { self.x.hypot(self.y) }
    /// Birim vektör; sıfırsa (1,0).
    pub fn norm(self) -> Pt { let l = self.len(); if l < 1e-6 { pt(1., 0.) } else { self / l } }
    pub fn perp(self) -> Pt { pt(-self.y, self.x) }
    pub fn round(self) -> Pt { pt(self.x.round_ties_even(), self.y.round_ties_even()) }
}
impl Add for Pt { type Output = Pt; fn add(self, o: Pt) -> Pt { pt(self.x + o.x, self.y + o.y) } }
impl Sub for Pt { type Output = Pt; fn sub(self, o: Pt) -> Pt { pt(self.x - o.x, self.y - o.y) } }
impl Mul<f64> for Pt { type Output = Pt; fn mul(self, k: f64) -> Pt { pt(self.x * k, self.y * k) } }
impl Div<f64> for Pt { type Output = Pt; fn div(self, k: f64) -> Pt { pt(self.x / k, self.y / k) } }
impl AddAssign for Pt { fn add_assign(&mut self, o: Pt) { *self = *self + o } }

/// Kesirli dikdörtgen.
#[derive(Clone, Copy, PartialEq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct R { pub x: f64, pub y: f64, pub w: f64, pub h: f64 }
pub const fn r(x: f64, y: f64, w: f64, h: f64) -> R { R { x, y, w, h } }
impl R {
    pub fn pts(a: Pt, b: Pt) -> R { let (x, y) = (a.x.min(b.x), a.y.min(b.y)); r(x, y, a.x.max(b.x) - x, a.y.max(b.y) - y) }
    pub fn right(&self) -> f64 { self.x + self.w }
    pub fn bottom(&self) -> f64 { self.y + self.h }
    pub fn tl(&self) -> Pt { pt(self.x, self.y) }
    pub fn br(&self) -> Pt { pt(self.right(), self.bottom()) }
    pub fn center(&self) -> Pt { pt(self.x + self.w / 2., self.y + self.h / 2.) }
    pub fn has(&self, p: Pt) -> bool { p.x >= self.x && p.x <= self.right() && p.y >= self.y && p.y <= self.bottom() }
    pub fn inflate(&self, dx: f64, dy: f64) -> R { r(self.x - dx, self.y - dy, self.w + 2. * dx, self.h + 2. * dy) }
    pub fn offset(&self, dx: f64, dy: f64) -> R { r(self.x + dx, self.y + dy, self.w, self.h) }
    pub fn union(&self, o: R) -> R { R::pts(pt(self.x.min(o.x), self.y.min(o.y)), pt(self.right().max(o.right()), self.bottom().max(o.bottom()))) }
    pub fn union_pt(&self, p: Pt) -> R { self.union(r(p.x, p.y, 0., 0.)) }
    pub fn intersect(&self, o: R) -> Option<R> {
        let (x0, y0, x1, y1) = (self.x.max(o.x), self.y.max(o.y), self.right().min(o.right()), self.bottom().min(o.bottom()));
        (x1 >= x0 && y1 >= y0).then(|| r(x0, y0, x1 - x0, y1 - y0))
    }
    pub fn contains_rect(&self, o: R) -> bool { o.x >= self.x && o.y >= self.y && o.right() <= self.right() && o.bottom() <= self.bottom() }
    /// C# Math.Round gibi yuvarlar (.5 → çift).
    pub fn ir(&self) -> IR { let q = |v: f64| v.round_ties_even() as i32; ir(q(self.x), q(self.y), q(self.w), q(self.h)) }
}

/// Tam piksel dikdörtgen.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash, serde::Serialize, serde::Deserialize)]
pub struct IR { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }
pub const fn ir(x: i32, y: i32, w: i32, h: i32) -> IR { IR { x, y, w, h } }
impl IR {
    pub fn right(&self) -> i32 { self.x + self.w }
    pub fn bottom(&self) -> i32 { self.y + self.h }
    pub fn has(&self, x: f64, y: f64) -> bool { x >= self.x as f64 && x < self.right() as f64 && y >= self.y as f64 && y < self.bottom() as f64 }
    pub fn rf(&self) -> R { r(self.x as f64, self.y as f64, self.w as f64, self.h as f64) }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct Col { pub a: u8, pub r: u8, pub g: u8, pub b: u8 }
pub const fn rgb(r: u8, g: u8, b: u8) -> Col { Col { a: 255, r, g, b } }
pub const fn argb(a: u8, r: u8, g: u8, b: u8) -> Col { Col { a, r, g, b } }
pub const WHITE: Col = rgb(255, 255, 255);
pub const BLACK: Col = rgb(0, 0, 0);
pub const CLEAR: Col = argb(0, 255, 255, 255);
impl Col {
    pub fn alpha(self, a: u8) -> Col { Col { a, ..self } }
    /// "#RGB", "#RRGGBB", "#AARRGGBB" (baştaki # isteğe bağlı).
    pub fn parse(s: &str) -> Option<Col> {
        let s = s.trim().trim_start_matches('#'); if !s.is_ascii() { return None; }
        let s: String = if s.len() == 3 { s.chars().flat_map(|c| [c, c]).collect() } else { s.into() };
        let v = u32::from_str_radix(&s, 16).ok()?;
        match s.len() { 6 => Some(rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)), 8 => Some(argb((v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8, v as u8)), _ => None }
    }
    /// Ayar dosyasındaki biçim: "#AARRGGBB".
    pub fn argb_hex(self) -> String { format!("#{:02X}{:02X}{:02X}{:02X}", self.a, self.r, self.g, self.b) }
}

/// Değişmez görüntü: üstten alta, satır = w*4 bayt, düz BGRA.
pub struct Raster { pub w: i32, pub h: i32, pub px: Vec<u8>, pub id: u64 }
pub type Img = Arc<Raster>;
static NEXT: AtomicU64 = AtomicU64::new(1);
impl Raster {
    pub fn new(w: i32, h: i32, px: Vec<u8>) -> Img { assert_eq!(px.len(), w as usize * h as usize * 4); Arc::new(Raster { w, h, px, id: NEXT.fetch_add(1, Ordering::Relaxed) }) }
    pub fn crop(&self, q: IR) -> Img {
        let (mut x0, mut y0) = (q.x.clamp(0, self.w), q.y.clamp(0, self.h)); let (x1, y1) = (q.right().clamp(x0, self.w), q.bottom().clamp(y0, self.h));
        let (w, h) = ((x1 - x0).max(1), (y1 - y0).max(1)); x0 = x0.min(self.w - 1); y0 = y0.min(self.h - 1);
        let mut px = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h { let i = ((y0 + y) as usize * self.w as usize + x0 as usize) * 4; px.extend_from_slice(&self.px[i..i + w as usize * 4]); }
        Raster::new(w, h, px)
    }
    pub fn at(&self, x: i32, y: i32) -> Col {
        if x < 0 || y < 0 || x >= self.w || y >= self.h { return CLEAR; }
        let i = (y as usize * self.w as usize + x as usize) * 4; argb(self.px[i + 3], self.px[i + 2], self.px[i + 1], self.px[i])
    }
    pub fn rect(&self) -> IR { ir(0, 0, self.w, self.h) }
}
/// Yeni görüntü numaraları önceki işçilerin diske yazdıklarıyla çakışmasın.
pub fn seed_ids(v: u64) { NEXT.store(v, Ordering::Relaxed) }
impl Raster { pub fn with_id(w: i32, h: i32, px: Vec<u8>, id: u64) -> Img { Arc::new(Raster { w, h, px, id }) } }
