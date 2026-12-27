//! Dondurulmuş ekran üzerinde seçim. Her monitör için ayrı pencere açılır; seçim durumu ortak ve fiziksel sanal
//! ekran koordinatlarındadır, bu yüzden seçim monitörler arasında kesintisiz sürer.
//! Fare her oynadığında yalnız değişen parçalar yeniden çizilir: çizgiler, etiket, büyüteç ve seçimin büyüyen şeritleri.
use crate::{geom::*, gfx::*, pixels, settings, theme::{INK, LIME}, win::*};
use std::{cell::RefCell, rc::Rc};
use windows::Win32::{Foundation::RECT, Graphics::Gdi::*, UI::WindowsAndMessaging::*};

#[derive(Clone, Copy, PartialEq)] pub enum Mode { Area, Window, Measure }
pub const ZOOM: f64 = 8.;
const DIM: u32 = 122; const DIM_C: u32 = 14; const TAG: Col = argb(235, 26, 26, 26);

pub struct Sess {
    pub shot: Rc<Shot>, pub mode: Mode, hint: String, pub lx: f64, pub ly: f64, pub start: Option<(i32, i32)>, pub lens: bool, pub zoom: bool, anchor: (i32, i32), relative: bool, space: bool, last: (f64, f64),
    pub result: Option<Option<IR>>, pub wins: Vec<Rc<Wnd<Ov>>>, /// Testte gerçek fare seçime karışmasın.
    pub ignore: bool,
}
type S = Rc<RefCell<Sess>>;
impl Sess {
    fn c(&self) -> (i32, i32) { (self.lx.floor() as i32, self.ly.floor() as i32) }
    fn mon(&self) -> Option<Mon> { self.shot.mons.iter().find(|m| m.b.has(self.lx, self.ly)).copied() }
    pub fn selection(&self) -> Option<IR> {
        let h = &self.shot; let all = R::pts(pt(h.x0 as f64, h.y0 as f64), pt((h.x0 + h.img.w) as f64, (h.y0 + h.img.h) as f64));
        if self.mode == Mode::Window { return match h.wins.iter().find(|w| w.has(self.lx, self.ly)) { Some(w) => w.rf().intersect(all).filter(|q| q.w > 0. && q.h > 0.).map(|q| q.ir()), None => self.mon().map(|m| m.b) }; }
        let s = self.start?; let (mut x, mut y) = self.c(); if shift() { let d = (x - s.0).abs().max((y - s.1).abs()); x = s.0 + if x < s.0 { -d } else { d }; y = s.1 + if y < s.1 { -d } else { d }; }
        let (x0, y0, x1, y1) = (s.0.min(x).max(h.x0), s.1.min(y).max(h.y0), s.0.max(x).min(h.x0 + h.img.w - 1), s.1.max(y).min(h.y0 + h.img.h - 1)); Some(ir(x0, y0, x1 - x0 + 1, y1 - y0 + 1))
    }
    /// Ölçüm modunda imlecin çevresindeki aynı renkli aralık (sanal ekran koordinatı), monitörle sınırlı.
    pub fn gauge(&self) -> Option<IR> {
        let m = self.mon()?.b; let h = &self.shot; let (x, y) = self.c(); let q = pixels::gauge(&h.img, x - h.x0, y - h.y0, settings::tolerance());
        let (x0, y0, x1, y1) = ((q.x + h.x0).max(m.x), (q.y + h.y0).max(m.y), (q.right() + h.x0).min(m.right()), (q.bottom() + h.y0).min(m.bottom())); Some(ir(x0, y0, x1 - x0, y1 - y0))
    }
    /// Alan modunda, sürükleme başlamadan imlecin altındaki pencere: tek tık onu yakalar.
    pub fn hover(&self) -> Option<IR> {
        if self.mode != Mode::Area || self.start.is_some() || self.zoom { return None; } let h = &self.shot; let all = ir(h.x0, h.y0, h.img.w, h.img.h).rf();
        h.wins.iter().find(|w| w.has(self.lx, self.ly)).and_then(|w| w.rf().intersect(all)).filter(|q| q.w >= 3. && q.h >= 3.).map(|q| q.ir())
    }
    /// İmleç yalnızca gerçek bir monitörün içinde kalabilir (monitörler L şeklinde dizilmiş olabilir).
    fn clamp(&mut self) {
        if self.mon().is_some() { return; } let d = |p: &(f64, f64)| (p.0 - self.lx).powi(2) + (p.1 - self.ly).powi(2);
        if let Some(p) = self.shot.mons.iter().map(|m| (self.lx.clamp(m.b.x as f64, m.b.right() as f64 - 1.), self.ly.clamp(m.b.y as f64, m.b.bottom() as f64 - 1.))).min_by(|a, b| d(a).total_cmp(&d(b))) { (self.lx, self.ly) = p; }
    }
    fn moved(&mut self) {
        if self.ignore { return; } let (x, y) = cursor(); if self.relative { let (dx, dy) = (x - self.anchor.0, y - self.anchor.1); if dx == 0 && dy == 0 { return; } let f = if self.zoom { ZOOM } else { 6. }; self.lx += dx as f64 / f; self.ly += dy as f64 / f; self.clamp(); set_cursor(self.anchor.0, self.anchor.1); } else { self.lx = x as f64; self.ly = y as f64; } self.after();
    }
    fn after(&mut self) { if let (true, Some(s)) = (self.space, self.start) { self.start = Some((s.0 + self.lx.floor() as i32 - self.last.0.floor() as i32, s.1 + self.ly.floor() as i32 - self.last.1.floor() as i32)); } self.last = (self.lx, self.ly); self.refresh(); }
    fn relative(&mut self, zoom: bool, slow: bool) { let want = zoom || slow; if want && !self.relative { self.anchor = cursor(); self.relative = true; } self.zoom = zoom; if !want && self.relative { self.relative = false; let c = self.c(); set_cursor(c.0, c.1); } self.refresh(); }
    pub fn down(&mut self) { if self.mode == Mode::Window { let s = self.selection(); self.finish(s); return; } if self.mode == Mode::Measure { let q = self.gauge(); self.finish(q); return; } self.start = Some(self.c()); self.last = (self.lx, self.ly); self.refresh(); }
    pub fn up(&mut self) { if self.start.is_none() { return; } match self.selection() { Some(q) if q.w >= 3 && q.h >= 3 => self.finish(Some(q)), q => { self.start = None; match self.hover().filter(|_| q.is_some_and(|q| q.w < 3 && q.h < 3)) { Some(w) => self.finish(Some(w)), None => self.refresh() } } } }
    fn key(&mut self, vk: u16, down: bool, rep: bool) {
        match vk { 0x0D if down && self.mode == Mode::Measure => return self.down(), 0x5A if self.mode == Mode::Measure => return, 0x5A => return self.relative(down, ctrl()), 0x11 => return self.relative(self.zoom, down), 0x20 => { self.space = down; self.last = (self.lx, self.ly); return; } 0x10 => return self.refresh(), _ => {} } if !down { return; }
        match vk {
            0x1B => self.finish(None), 0x4C if !rep => { self.lens = !self.lens; let l = self.lens; settings::with(|s| s.lens = l); settings::save(); self.refresh(); } 0x0D => { let q = self.selection().or_else(|| self.mon().map(|m| m.b)); if q.is_some() { self.finish(q); } }
            0x25 | 0x41 => self.nudge(-1, 0), 0x27 | 0x44 => self.nudge(1, 0), 0x26 | 0x57 => self.nudge(0, -1), 0x28 | 0x53 => self.nudge(0, 1), _ => {}
        }
    }
    fn nudge(&mut self, dx: i32, dy: i32) { self.lx = self.lx.floor() + dx as f64; self.ly = self.ly.floor() + dy as f64; self.clamp(); if !self.relative { let c = self.c(); set_cursor(c.0, c.1); } self.after(); }
    pub fn refresh(&self) { for w in &self.wins { w.c.poke(); } }
    pub fn finish(&mut self, q: Option<IR>) { if self.result.is_some() { return; } if self.relative { let c = self.c(); set_cursor(c.0, c.1); } self.result = Some(q); }
}

/// Bir monitörün penceresi. `back` ekrandaki görüntünün aynısıdır.
pub struct Ov { s: S, pub m: Mon, back: Option<Surface>, sel: Option<IR>, zoomed: bool, marks: Vec<IR>, /** Yerinde duran çizimler (yönerge, pencere vurgusu): değişmedikçe ekrana yeniden gönderilmez. */ still: Vec<IR>, first: bool, /** İmleç son karede bu monitörde miydi? */ here: bool }
/// Pencereleri açar; sonuç `Sess::result` içine düşer.
pub fn start(shot: Rc<Shot>, mode: Mode, hint: &str) -> S {
    let (x, y) = cursor(); let s = Rc::new(RefCell::new(Sess { mode, hint: hint.into(), lx: x as f64, ly: y as f64, start: None, lens: settings::with(|s| s.lens), zoom: false, anchor: (x, y), relative: false, space: false, last: (x as f64, y as f64), result: None, wins: vec![], ignore: false, shot: shot.clone() }));
    let wins: Vec<_> = shot.mons.iter().map(|m| { let w = Wnd::new(Ov { s: s.clone(), m: *m, back: None, sel: None, zoomed: false, marks: vec![], still: vec![], first: true, here: false }, Opt { title: "Vizor seçim", style: WS_POPUP, ex: WS_EX_TOPMOST | WS_EX_TOOLWINDOW, ..Default::default() }, m.b); no_round(w.c.hwnd); w.c.cur.set(windows::core::PCWSTR::null()); w }).collect();
    s.borrow_mut().wins = wins.clone(); for w in &wins { cloak(w.c.hwnd, true); w.c.place(w.b.borrow().m.b, false); w.c.show(false); w.draw_now(); } for w in &wins { cloak(w.c.hwnd, false); } // ilk kare hazır olmadan görünmez: siyah parlama olmaz
    if let Some(w) = wins.iter().find(|w| w.b.borrow().m.b.has(x as f64, y as f64)).or(wins.first()) { w.c.activate(); } s
}
pub fn pick(shot: Rc<Shot>, mode: Mode, hint: &str) -> Option<IR> { let s = start(shot, mode, hint); pump(None, || s.borrow().result.is_some()); let r = s.borrow().result.flatten(); close(&s); r }
/// Gizleme öbür pencereye anında ileti yollar; bu yüzden durum ödünç alınmamışken yapılır.
pub fn close(s: &S) { let v = std::mem::take(&mut s.borrow_mut().wins); for w in &v { w.c.hide(); w.c.close(); } }

fn minus(a: IR, b: IR) -> Vec<IR> { // a'nın b dışında kalan parçaları
    let (x0, y0, x1, y1) = (a.x.max(b.x), a.y.max(b.y), a.right().min(b.right()), a.bottom().min(b.bottom())); if x0 >= x1 || y0 >= y1 { return vec![a]; }
    [ir(a.x, a.y, a.w, y0 - a.y), ir(a.x, y1, a.w, a.bottom() - y1), ir(a.x, y0, x0 - a.x, y1 - y0), ir(x1, y0, a.right() - x1, y1 - y0)].into_iter().filter(|q| q.w > 0 && q.h > 0).collect()
}
/// Yüzeye doğrudan yazan ince çizgiler. Direct2D uzun bir çizgi için bile kapladığı alanın tümünü taşıdığından kare süresini uzatır.
struct Flat<'a> { px: &'a mut [u8], w: i32, h: i32, marks: Vec<IR> }
impl Flat<'_> {
    /// `on(i)`: soldan (ya da üstten) i. piksel boyansın mı.
    fn fill(&mut self, q: IR, c: Col, on: impl Fn(i32) -> bool) {
        let (x0, y0, x1, y1) = (q.x.max(0), q.y.max(0), q.right().min(self.w), q.bottom().min(self.h)); let a = c.a as u32; let c = [c.b as u32 * a, c.g as u32 * a, c.r as u32 * a];
        for y in y0..y1 { for x in x0..x1 { if on((x - q.x).max(y - q.y)) { let o = (y as usize * self.w as usize + x as usize) * 4; for (d, c) in self.px[o..o + 3].iter_mut().zip(c) { *d = ((c + *d as u32 * (255 - a) + 127) / 255) as u8; } } } }
    }
    /// Dış sınırı `q` olan `t` kalınlığında çerçeve.
    fn ring(&mut self, q: IR, t: i32, c: Col) { for z in [ir(q.x, q.y, q.w, t), ir(q.x, q.bottom() - t, q.w, t), ir(q.x, q.y + t, t, q.h - 2 * t), ir(q.right() - t, q.y + t, t, q.h - 2 * t)] { self.fill(z, c, |_| true); } }
    fn mark_ring(&mut self, q: IR, t: i32) { self.marks.extend([ir(q.x, q.y, q.w, t), ir(q.x, q.bottom() - t, q.w, t), ir(q.x, q.y, t, q.h), ir(q.right() - t, q.y, t, q.h)]); }
}
fn grow(q: IR, n: i32) -> IR { ir(q.x - n, q.y - n, q.w + 2 * n, q.h + 2 * n) }
impl Ov {
    /// Alan modunun (yakınlaştırma dışında) kılavuzları, seçim kenarı ve pencere vurgusu; dokunulan bölümleri döndürür.
    fn lines(&mut self, s: &Sess, still: &mut Vec<IR>) -> Vec<IR> {
        let m = self.m.b; let ui = self.m.k; let t = (1.5 * ui).round_ties_even().max(1.) as i32; let sel = self.sel; let here = m.has(s.lx, s.ly); let hover = s.hover().filter(|_| here).and_then(|q| q.rf().offset(-m.x as f64, -m.y as f64).intersect(r(0., 0., m.w as f64, m.h as f64))).map(|q| q.ir());
        let mut f = Flat { w: m.w, h: m.h, px: self.back.as_mut().unwrap().px(), marks: vec![] };
        if let Some(q) = sel { // Çizgiler seçimin dışında kalır; koyu dış kenar limonu açık zeminde de görünür yapar
            f.ring(grow(q, t + 1), 1, INK); f.ring(grow(q, t), t, LIME); f.mark_ring(grow(q, t + 1), t + 1); let z = (8. * ui).round_ties_even() as i32;
            if q.w > 3 * z && q.h > 3 * z { let c = ir(q.right(), q.bottom(), z, z); f.fill(c, LIME, |_| true); f.ring(c, 1, INK); f.marks.push(c); } // logodaki ayrılan köşe
        }
        if let Some(q) = s.gauge().filter(|_| here && s.mode == Mode::Measure) { // Dört yöne ölçüm çizgileri ve uç çentikleri
            let (x, y) = s.c(); let (x, y) = (x - m.x, y - m.y); let q = ir(q.x - m.x, q.y - m.y, q.w, q.h); let e = (7. * ui).round_ties_even() as i32;
            let parts = [ir(q.x, y - t / 2, q.w, t), ir(x - t / 2, q.y, t, q.h), ir(q.x, y - e, t, 2 * e + 1), ir(q.right() - t, y - e, t, 2 * e + 1), ir(x - e, q.y, 2 * e + 1, t), ir(x - e, q.bottom() - t, 2 * e + 1, t)];
            for z in parts { f.fill(grow(z, 1), INK, |_| true); f.marks.push(grow(z, 1)); } for z in parts { f.fill(z, LIME, |_| true); }
        }
        if here && s.start.is_none() && s.mode == Mode::Area { let (x, y) = s.c(); for q in [ir(0, y - m.y, m.w, 1), ir(x - m.x, 0, 1, m.h)] { f.fill(q, argb(120, 0, 0, 0), |_| true); f.fill(q, argb(200, 255, 255, 255), |i| i % 6 < 2); f.marks.push(q); } }
        if let Some(q) = hover.filter(|q| q.w > 6 * t && q.h > 6 * t) { f.ring(grow(q, 1), 2 * t + 2, INK); f.ring(q, 2 * t, LIME); let m = std::mem::take(&mut f.marks); f.mark_ring(grow(q, 1), 2 * t + 2); still.append(&mut f.marks); f.marks = m; } // vurgu pencerenin içinde kalır: tam ekran pencerede de görünür
        f.marks
    }
    /// Ekranın `q` bölümünü (monitör koordinatı) çizimsiz haline döndürür.
    fn restore(&mut self, q: IR) {
        let (w, h) = (self.m.b.w, self.m.b.h); let q = { let (x, y) = (q.x.clamp(0, w), q.y.clamp(0, h)); ir(x, y, q.right().clamp(x, w) - x, q.bottom().clamp(y, h) - y) }; if q.w < 1 || q.h < 1 { return; }
        let s = self.s.borrow(); let img = &s.shot.img; let (ox, oy) = (self.m.b.x - s.shot.x0, self.m.b.y - s.shot.y0); let sel = self.sel; let mut lut = [0u8; 256]; for (i, l) in lut.iter_mut().enumerate() { *l = ((i as u32 * (255 - DIM) + DIM_C * DIM + 127) / 255) as u8; }
        let px = self.back.as_mut().unwrap().px(); let row = w as usize * 4; let part = &mut px[q.y as usize * row..q.bottom() as usize * row];
        pixels::par_bands(part, row, q.w as i64 * q.h as i64 > 300_000, |y0, band| for (i, d) in band.chunks_exact_mut(row).enumerate() {
            let y = q.y + (y0 + i) as i32; let at = |x: i32| ((y + oy) as usize * img.w as usize + (x + ox) as usize) * 4; let d = &mut d[q.x as usize * 4..q.right() as usize * 4]; let sp = &img.px[at(q.x)..at(q.x) + d.len()]; let Some(z) = sel else { d.copy_from_slice(sp); continue };
            let (a, b) = if y >= z.y && y < z.bottom() { ((z.x - q.x).clamp(0, q.w), (z.right() - q.x).clamp(0, q.w)) } else { (0, 0) }; let (a, b) = (a as usize * 4, b.max(a) as usize * 4); let dim = |d: &mut [u8], s: &[u8]| for (o, i) in d.chunks_exact_mut(4).zip(s.chunks_exact(4)) { for c in 0..3 { o[c] = lut[i[c] as usize]; } o[3] = 255; }; dim(&mut d[..a], &sp[..a]); d[a..b].copy_from_slice(&sp[a..b]); dim(&mut d[b..], &sp[b..]);
        });
    }
    /// İmleç bu monitörde değil ve seçimin buradaki görünümü de değişmediyse çizecek bir şey yoktur.
    fn idle(&mut self) -> bool {
        let s = self.s.borrow(); let m = self.m.b; let here = if s.zoom { m.has(s.anchor.0 as f64, s.anchor.1 as f64) } else { m.has(s.lx, s.ly) }; let was = std::mem::replace(&mut self.here, here); if self.first || here || was || self.zoomed { return false; }
        let sel = s.selection().map(|q| IR { x: q.x - m.x, y: q.y - m.y, ..q }); let pad = (20. * self.m.k).ceil() as i32; let far = |q: &Option<IR>| q.is_none_or(|q| q.right() + pad <= 0 || q.bottom() + pad <= 0 || q.x - pad >= m.w || q.y - pad >= m.h);
        if sel != self.sel && (sel.is_some() != self.sel.is_some() || !far(&sel) || !far(&self.sel)) { return false; } self.sel = sel; true
    }
    /// Değişen bölümleri `back` üzerinde günceller, ekrana taşınacak parçaları döndürür.
    fn render(&mut self) -> Vec<IR> {
        if self.idle() { return vec![]; }
        let full = ir(0, 0, self.m.b.w, self.m.b.h); let first = std::mem::take(&mut self.first); if self.back.is_none() { self.back = Some(Surface::new(full.w, full.h, true)); }
        let s = self.s.clone(); let s = s.borrow(); let zoom = s.zoom && self.m.b.has(s.anchor.0 as f64, s.anchor.1 as f64); let sel = s.selection().map(|q| IR { x: q.x - self.m.b.x, y: q.y - self.m.b.y, ..q }); let mut dirty = std::mem::take(&mut self.marks); let was = std::mem::take(&mut self.still);
        if zoom {
            let (ax, ay) = ((s.anchor.0 - self.m.b.x) as f64, (s.anchor.1 - self.m.b.y) as f64); let v = pixels::scale_view(&s.shot.img, ZOOM, ax - (s.lx - s.shot.x0 as f64) * ZOOM, ay - (s.ly - s.shot.y0 as f64) * ZOOM, full); self.back.as_mut().unwrap().px().copy_from_slice(&v); dirty = vec![full]; self.sel = sel;
        } else if first || self.zoomed || self.sel.is_some() != sel.is_some() { self.sel = sel; self.restore(full); dirty = vec![full]; }
        else { let old = std::mem::replace(&mut self.sel, sel); if let (Some(a), Some(b)) = (old, sel) { if a != b { dirty.extend(minus(a, b)); dirty.extend(minus(b, a)); } } for q in dirty.iter().chain(&was).copied().collect::<Vec<_>>() { self.restore(q); } }
        self.zoomed = zoom; let mut still = vec![]; let flat = if zoom || s.mode == Mode::Window { vec![] } else { self.lines(&s, &mut still) }; let marks = RefCell::new(flat); let back = self.back.as_ref().unwrap(); let ui = self.m.k;
        // Alan modunda Direct2D'ye yalnız imlecin çevresi (artı, büyüteç, boyut etiketi) kalır
        let near = if zoom || s.mode == Mode::Window { full } else { let e = (if s.lens { 185. } else { 145. } * ui) as i32; ir(s.lx as i32 - self.m.b.x - e, s.ly as i32 - self.m.b.y - e, 2 * e, 2 * e) };
        if self.here(&s, zoom) { back.draw_in(near, |p| self.deco(p, &s, zoom, &marks)); if s.start.is_none() { let (q, t) = self.hint_box(&s); back.draw_in(grow(q.ir(), 3), |p| { p.partial(); p.rr(q, q.h / 2., TAG); p.text(&t, pt(q.x + 16. * ui, q.y + 8. * ui), WHITE); }); still.push(grow(q.ir(), 3)); } } else if s.mode == Mode::Window { back.draw(|p| self.deco(p, &s, zoom, &marks)); } unsafe { let _ = GdiFlush(); } self.marks = marks.into_inner(); if dirty.first() != Some(&full) { dirty.extend(&self.marks); if still != was { dirty.extend(&was); dirty.extend(&still); } } self.still = still; dirty
    }
    fn deco(&self, p: &P, s: &Sess, zoom: bool, marks: &RefCell<Vec<IR>>) {
        let mark = |q: R| { let (x, y) = (q.x.floor() as i32 - 2, q.y.floor() as i32 - 2); marks.borrow_mut().push(ir(x, y, q.right().ceil() as i32 + 2 - x, q.bottom().ceil() as i32 + 2 - y)); }; let ui = self.m.k; let (w, h, ox, oy) = (self.m.b.w as f64, self.m.b.h as f64, self.m.b.x as f64, self.m.b.y as f64);
        let (ax, ay) = (s.anchor.0 as f64 - ox, s.anchor.1 as f64 - oy); let map = |x: f64, y: f64| if zoom { pt(ax + (x - s.lx) * ZOOM, ay + (y - s.ly) * ZOOM) } else { pt(x - ox, y - oy) }; let sel = s.selection(); let (cx, cy) = s.c();
        if let Some(q) = sel.filter(|_| zoom || s.mode != Mode::Area) {
            let q = R::pts(map(q.x as f64, q.y as f64), map(q.right() as f64, q.bottom() as f64)); if zoom { p.geo(&g_minus(&g_rect(r(0., 0., w, h)), &g_rect(q)), argb(DIM as u8, 14, 14, 14)); } let b = r(q.x - 0.5, q.y - 0.5, q.w + 1., q.h + 1.);
            let ring = |t: f64| { let o = b.inflate(t, t); mark(r(o.x, o.y, o.w, 2. * t)); mark(r(o.x, o.bottom() - 2. * t, o.w, 2. * t)); mark(r(o.x, o.y, 2. * t, o.h)); mark(r(o.right() - 2. * t, o.y, 2. * t, o.h)); };
            if s.mode == Mode::Window { p.s_rect(b, INK, 6. * ui); p.s_rect(b, LIME, 3. * ui); ring(3. * ui + 1.); } else { // Çizgiler seçimin dışında kalır; koyu dış kenar limonu açık zeminde de görünür yapar
                let t = (1.5 * ui).round_ties_even().max(1.); p.s_rect(b.inflate(t, t), INK, 1.); let e = (t - 1.) / 2.; p.s_rect(b.inflate(e, e), LIME, t); ring(t + 1.);
                let z = (8. * ui).round_ties_even(); if q.w > 3. * z && q.h > 3. * z { let c = r(q.right() - 0.5, q.bottom() - 0.5, z, z); p.rect(c, LIME); p.s_rect(c, INK, 1.); mark(c); } // logodaki ayrılan köşe
            }
        }
        if !self.here(s, zoom) { return; } let c = if zoom { pt(ax, ay) } else { map(cx as f64, cy as f64) }; let c = pt(c.x.floor() + 0.5, c.y.floor() + 0.5);
        let hover = s.hover();
        if s.mode != Mode::Window {
            if zoom && s.start.is_none() { for (col, pen) in [(argb(120, 0, 0, 0), Pen::Flat), (argb(200, 255, 255, 255), Pen::Dot)] { p.line(pt(0., c.y), pt(w, c.y), col, 1., pen); p.line(pt(c.x, 0.), pt(c.x, h), col, 1., pen); } mark(r(0., c.y, w, 0.)); mark(r(c.x, 0., 0., h)); }
            let a = 9. * ui; for (col, t, d) in [(WHITE, 3., a + 1.), (BLACK, 1., a)] { p.line(pt(c.x - d, c.y), pt(c.x + d, c.y), col, t, Pen::Flat); p.line(pt(c.x, c.y - d), pt(c.x, c.y + d), col, t, Pen::Flat); } mark(r(c.x - a - 1., c.y - a - 1., 2. * a + 2., 2. * a + 2.));
        } else { p.el(c, 6. * ui, 6. * ui, LIME); p.s_el(c, 6. * ui, 6. * ui, INK, 2. * ui); mark(r(c.x - 8. * ui, c.y - 8. * ui, 16. * ui, 16. * ui)); }
        if s.lens && !s.zoom {
            let q = 66. * ui; let z = 8.; let mut o = pt(c.x + q + 26. * ui, c.y - q - 26. * ui); if o.x + q > w { o.x = c.x - q - 26. * ui; } if o.y - q < 0. { o.y = c.y + q + 40. * ui; } let bx = r(o.x - q, o.y - q, 2. * q, 2. * q); let img = &s.shot.img; let (px, py) = ((cx - s.shot.x0) as f64 + 0.5, (cy - s.shot.y0) as f64 + 0.5);
            // Monitörün dışı siyah kalır (komşu monitörün pikselleri gösterilmez)
            let m = r(o.x - (cx as f64 - ox + 0.5) * z, o.y - (cy as f64 - oy + 0.5) * z, w * z, h * z); p.clip_geo(&g_el(o, q, q), 1.); p.rect(bx, BLACK); if let Some(v) = bx.intersect(m) { p.img(img, r(o.x - px * z, o.y - py * z, img.w as f64 * z, img.h as f64 * z), 1., Some(v)); }
            let e = r(o.x - z / 2., o.y - z / 2., z, z); p.s_rect(e, INK, 4.); p.s_rect(e, LIME, 2.); p.pop(); p.s_el(o, q, q, LIME, 3. * ui); p.s_el(o, q + 2. * ui, q + 2. * ui, BLACK, 1.); mark(bx.inflate(3. * ui, 3. * ui));
        }
        let lime = sel.is_some(); let gauge = s.gauge().filter(|_| s.mode == Mode::Measure); let t = text(&gauge.map_or_else(|| sel.or(hover).map_or_else(|| format!("{cx}, {cy}"), |q| format!("{} × {}", q.w, q.h)), |q| format!("{} × {} px   ±{}", q.w, q.h, settings::tolerance())),Font::Plain, 12. * ui, 400); let (tw, th) = (t.w + 14. * ui, t.h + 6. * ui); let (mut x, mut y) = (c.x + 14. * ui, c.y + 14. * ui); if x + tw > w { x -= tw + 28. * ui; } if y + th > h { y -= th + 28. * ui; }
        p.rr(r(x, y, tw, th), 5. * ui, if lime { LIME } else { TAG }); p.text(&t, pt(x + 7. * ui, y + 3. * ui), if lime { INK } else { WHITE }); mark(r(x, y, tw, th));
    }
    fn here(&self, s: &Sess, zoom: bool) -> bool { zoom || !s.zoom && self.m.b.has(s.lx, s.ly) }
    /// Üstteki yönergenin yeri ve metni. Ayrı çizilir: imleçle arasındaki boşluk taşınmaz.
    fn hint_box(&self, s: &Sess) -> (R, Text) { let ui = self.m.k; let (w, h) = (self.m.b.w as f64, self.m.b.h as f64); let t = text(&s.hint, Font::Plain, 13. * ui, 400); let (tw, th) = (t.w + 32. * ui, t.h + 16. * ui); (r((w - tw) / 2., if s.ly - (self.m.b.y as f64) < 120. * ui { h - th - 70. * ui } else { 24. * ui }, tw, th), t) }
    pub fn image(&mut self) -> Option<Img> { self.back.as_mut().map(|b| b.to_img()) }
}
impl Win for Ov {
    fn paint(&mut self, _: &Rc<Core>, _: &P) {}
    fn paint_raw(&mut self, c: &Core, dc: HDC) -> bool {
        let d = self.render(); let Some(b) = &self.back else { return true }; let _ = unsafe { BitBlt(dc, 0, 0, b.w, b.h, Some(b.dc), 0, 0, SRCCOPY) }; // dc yalnız geçersiz bölgeye yazar; değişenler doğrudan pencereye
        unsafe { let w = GetDC(Some(c.hwnd)); for q in d { let _ = BitBlt(w, q.x, q.y, q.w, q.h, Some(b.dc), q.x, q.y, SRCCOPY); } ReleaseDC(Some(c.hwnd), w); }
        // Windows boyama iletisini hep en üstteki pencereye verir; fare durmadan oynarken öbür monitörün sırası gelmez ve imleç orada takılır. Bu yüzden her karede bekleyen öbür pencereler de boyanır.
        let wins = self.s.borrow().wins.clone(); for w in wins.iter().filter(|w| w.c.hwnd != c.hwnd) { unsafe { let _ = UpdateWindow(w.c.hwnd); } } true
    }
    fn ev(&mut self, c: &Rc<Core>, e: &Ev) -> bool {
        let s = self.s.clone(); let mut s = s.borrow_mut();
        match e {
            Ev::Move(_) => s.moved(), Ev::Down { b: 0, .. } => { c.capture(); s.moved(); if !s.ignore { s.down(); } } Ev::Up { b: 0, .. } => { c.release(); if !s.ignore { s.up(); } } Ev::Up { b: 1, .. } => s.finish(None), Ev::Wheel { d, .. } if s.mode == Mode::Measure && shift() => { settings::step_tolerance(*d > 0.); s.refresh(); }Ev::Key { vk, down, rep } => { s.key(*vk, *down, *rep); return true; }
            Ev::Dpi => { let (c, m) = (c.clone(), self.m); defer(move || if c.alive() { c.place(m.b, false); }); } Ev::Close => { s.finish(None); return true; } Ev::Destroyed => if s.result.is_none() { s.finish(None) }, _ => return false,
        } true
    }
}
pub fn rect(q: IR) -> RECT { RECT { left: q.x, top: q.y, right: q.right(), bottom: q.bottom() } }
