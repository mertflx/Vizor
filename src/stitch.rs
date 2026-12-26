//! Kaydırırken alınan kareleri dikey olarak birleştirir. Sabit üst/alt çubukları tek kez tutar. (Scroll.cs: Stitcher)
use crate::geom::*;
use crate::pixels::par_bands;

/// Satır imzası: 32 dilimin ortalama parlaklığı.
const BINS: usize = 32;
/// Satırların aynı sayıldığı fark eşiği.
const T: i32 = 12;

pub struct Stitcher { w: usize, h: usize, rows: Vec<u8>, prev: Img, foot: usize, pub lost_match: bool }

fn row_diff(a: &[i16], ya: usize, b: &[i16], yb: usize) -> i32 {
    let m: i32 = a[ya * BINS..][..BINS].iter().zip(&b[yb * BINS..][..BINS]).map(|(&p, &q)| (p as i32 - q as i32).abs()).sum();
    m / BINS as i32
}

impl Stitcher {
    pub fn new(first: Img) -> Stitcher {
        Stitcher { w: first.w as usize, h: first.h as usize, rows: first.px.clone(), prev: first, foot: 0, lost_match: false }
    }
    pub fn height(&self) -> i32 { (self.rows.len() / (self.w * 4)) as i32 }

    // Kaydırma çubuğu için sağdaki %3 yok sayılır.
    fn sig(&self, p: &[u8]) -> Vec<i16> {
        let (w, width) = (self.w, ((self.w as f64 * 0.97) as usize).max(1));
        let mut s = vec![0i16; self.h * BINS];
        par_bands(&mut s, BINS, p.len() >= 256 * 1024, |y0, band| {
            for (k, out) in band.chunks_mut(BINS).enumerate() {
                let row = &p[(y0 + k) * w * 4..][..w * 4];
                for (b, out) in out.iter_mut().enumerate() {
                    let a = b * width / BINS;
                    let e = ((b + 1) * width / BINS).max(a + 1);
                    let t: i64 = row[a * 4..e * 4].chunks_exact(4).map(|q| q[0] as i64 + q[1] as i64 * 2 + q[2] as i64).sum();
                    *out = (t * 4 / (e - a) as i64) as i16;
                }
            }
        });
        s
    }

    pub fn same(&self, f: &Raster) -> bool {
        if f.w as usize != self.w || f.h as usize != self.h { return false; }
        let (a, b) = (self.sig(&self.prev.px), self.sig(&f.px));
        (0..self.h).filter(|&y| row_diff(&a, y, &b, y) > T).count() <= self.h / 200
    }

    /// Yeni kareyi ekler; eklenen satır sayısını döndürür (0 = hareket yok, -1 = eşleşme bulunamadı).
    pub fn add(&mut self, f: Img) -> i32 {
        let (w, h) = (self.w, self.h);
        if f.w as usize != w || f.h as usize != h { return -1; }
        let (a, b) = (self.sig(&self.prev.px), self.sig(&f.px));
        let (mut top, mut bot) = (0, 0);
        while top < h && row_diff(&a, top, &b, top) <= T { top += 1; }
        if top + 1 >= h { return 0; }
        while bot + top + 1 < h && row_diff(&a, h - 1 - bot, &b, h - 1 - bot) <= T { bot += 1; }
        // Boş (bilgi taşımayan) satırlar eşleşme kanıtı sayılmaz.
        let info: Vec<bool> = (0..h).map(|y| y > 0 && row_diff(&b, y, &b, y - 1) > 6).collect();
        let (y0, y1) = (top, h - bot);
        let end = (y1 as i64 - y0 as i64 - 12).max(2) as usize;
        // scores[i]: d = i + 1 kaydırmasının puanı.
        let mut scores = vec![0f64; end - 1];
        par_bands(&mut scores, 1, h >= 200, |i0, band| {
            for (k, sc) in band.iter_mut().enumerate() {
                let d = i0 + k + 1;
                let (mut ok, mut n) = (0, 0);
                for y in y0..y1.saturating_sub(d) {
                    if !info[y] { continue; }
                    n += 1;
                    if row_diff(&b, y, &a, y + d) <= T { ok += 1; }
                }
                if n >= 4 { *sc = ok as f64 / n as f64 + (n as f64 * 0.0002).min(0.05); }
            }
        });
        // Eşit puanda en küçük kaydırma.
        let (mut best, mut bs) = (0, 0.0);
        for (i, &sc) in scores.iter().enumerate() { if sc > bs { bs = sc; best = i + 1; } }
        if bs < 0.7 { self.lost_match = true; return -1; }
        // Önceki sabit alt bölümü çıkar, yeni satırları ve alt bölümü ekle.
        let rb = w * 4;
        let cut = self.foot.max(bot);
        self.rows.truncate(self.rows.len() - cut * rb);
        self.foot = cut;
        for y in h as i64 - cut as i64 - best as i64..h as i64 {
            self.rows.extend_from_slice(&f.px[y.max(0) as usize * rb..][..rb]);
        }
        self.prev = f;
        best as i32
    }

    pub fn result(&self, max: i32) -> Img {
        let n = self.height().min(max).max(0);
        Raster::new(self.w as i32, n, self.rows[..n as usize * self.w * 4].to_vec())
    }
}
