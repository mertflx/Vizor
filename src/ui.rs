//! Ortak arayüz parçaları. Her boyamada öğeler yeniden yerleşir ve tıklama alanlarını `Ui`ye bildirir.
//! Ölçüler DIP'tir; pencere `p.set(k, 0, 0)` ile çizer, `Ui::ev` fiziksel konumu kendisi çevirir.
use crate::{geom::*, gfx::*, icons, theme::{th, INK, LIME}, win::*};
use std::{cell::RefCell, rc::Rc};
use windows::core::PCWSTR;
use windows::Win32::{Foundation::HWND, System::SystemInformation::GetTickCount64, UI::WindowsAndMessaging::*};

pub type Id = u32;
pub type Act = Rc<dyn Fn()>;
struct Hit { r: R, id: Id, cur: PCWSTR, tip: String, on: bool, slide: Option<(f64, f64)> }
#[derive(Default)] pub struct Ui { hits: Vec<Hit>, pub hover: Id, pub press: Id, pub mouse: Pt, tip_for: Id }
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Out { None, /// basıldı (bırakılmadan)
    Down(Id, u32), Click(Id), Slide(Id, f64), SlideEnd(Id) }

pub fn snap(k: f64, v: f64) -> f64 { (v * k).round_ties_even() / k }
pub fn sn(k: f64, q: R) -> R { let (x, y) = (snap(k, q.x), snap(k, q.y)); r(x, y, snap(k, q.right()) - x, snap(k, q.bottom()) - y) }

#[derive(Clone, Copy)] pub struct Btn { pub accent: bool, pub checked: bool, pub off: bool, pub pad: f64, pub size: f64 }
impl Default for Btn { fn default() -> Self { Btn { accent: false, checked: false, off: false, pad: 14., size: 13. } } }

impl Ui {
    /// Boyama başında çağrılır.
    pub fn begin(&mut self) { self.hits.clear(); }
    /// Yalnız üst çubuk (y < h) yeniden çizilecek: diğer alanlar korunur.
    pub fn begin_bar(&mut self, h: f64) { self.hits.retain(|x| x.r.y >= h); }
    pub fn hit(&mut self, id: Id, q: R, tip: &str, cur: PCWSTR) { self.hits.push(Hit { r: q, id, cur, tip: tip.into(), on: true, slide: None }); }
    /// Öğenin son boyamadaki yeri.
    pub fn rect_of(&self, id: Id) -> Option<R> { self.hits.iter().find(|h| h.id == id).map(|h| h.r) }
    pub fn at(&self, p: Pt) -> Id { self.hits.iter().rev().find(|h| h.r.has(p)).map_or(0, |h| h.id) }

    pub fn icon(&mut self, p: &P, id: Id, q: R, ic: &'static str, checked: bool, on: bool, tip: &str) {
        let t = th(); let (h, d) = (self.hover == id && on, self.press == id && self.hover == id && on); let bg = if d { t.line } else if checked { t.accent } else if h { t.hover } else { CLEAR };
        if bg.a > 0 { p.rr(q, 7., bg); } let c = if checked { t.on_accent } else { t.text }; let s = 21f64; p.icon(ic, pt(q.x + (q.w - s) / 2., q.y + (q.h - s) / 2.), s, if on { c } else { c.alpha(90) });
        self.hits.push(Hit { r: q, id, cur: IDC_ARROW, tip: tip.into(), on, slide: None });
    }
    /// Boyut, WPF'in piksel yuvarlamasıyla (her parça ayrı yuvarlanır).
    pub fn btn_k(k: f64, t: &str, b: Btn, pad_y: f64) -> (f64, f64) { let x = text(t, Font::Ui, b.size, 400); let u = |v| snap(k, v); let e = if b.accent { 0. } else { 2. * u(1.) }; let up = |v: f64| (v * k - 0.01).ceil() / k; (up(x.w) + 2. * u(b.pad) + e, up(x.h) + 2. * u(pad_y) + e) }
    /// Metin düğmesinin kendi boyutu.
    pub fn btn_size(t: &str, b: Btn, pad_y: f64) -> (f64, f64) { let x = text(t, Font::Ui, b.size, 400); ((x.w + 2. * b.pad + 2.).ceil(), (x.h + 2. * pad_y + 2.).round()) }
    pub fn btn(&mut self, p: &P, id: Id, q: R, t: &str, b: Btn, tip: &str) {
        let c = th(); let q = sn(p.view().0, q); let (h, d) = (self.hover == id, self.press == id && self.hover == id); let lime = b.accent || b.checked; let bg = if lime { c.accent } else if h && !b.off { c.hover } else { c.field };
        let a = |c: Col| if b.off { c.alpha(102) } else if d { c.alpha(204) } else { c }; if b.accent { p.rr(q, 7., a(bg)); } else { p.border(q, 7., a(bg), a(c.line)); }
        let x = text(t, Font::Ui, b.size, 400).trim(q.w - 6., 1e4); p.text(&x, pt(q.x + (q.w - x.w) / 2., q.y + (q.h - x.h) / 2.), a(if lime { c.on_accent } else { c.text })); self.hits.push(Hit { r: q, id, cur: IDC_ARROW, tip: tip.into(), on: !b.off, slide: None });
    }
    pub fn slider(&mut self, p: &P, id: Id, q: R, min: f64, max: f64, v: f64) {
        let c = th(); let (y, x0, w) = (q.y + q.h / 2., q.x + 8., q.w - 16.); let x = x0 + w * ((v - min) / (max - min)).clamp(0., 1.); p.rr(r(q.x, y - 2., x - 8. - q.x, 4.), 2., c.ink); p.rr(r(x + 8., y - 2., q.right() - x - 8., 4.), 2., c.line); p.el(pt(x, y), 7., 7., c.accent); p.s_el(pt(x, y), 7., 7., c.on_accent, 2.);
        self.hits.push(Hit { r: q, id, cur: IDC_ARROW, tip: String::new(), on: true, slide: Some((min, max)) });
    }
    /// Renk kutusu.
    pub fn swatch(&mut self, p: &P, id: Id, q: R, c: Col, tip: &str) { p.border(q, 6., c, th().line); self.hit(id, q, tip, IDC_HAND); }

    /// Fare olaylarını yorumlar; görünüm değişirse pencereyi yeniler.
    pub fn ev(&mut self, c: &Core, e: &Ev) -> Out {
        let k = c.k.get(); let slide = |s: &Self, id: Id, q: Pt| s.hits.iter().find(|h| h.id == id).and_then(|h| h.slide.map(|(a, b)| a + (b - a) * ((q.x - h.r.x - 8.) / (h.r.w - 16.)).clamp(0., 1.)));
        match e {
            Ev::Move(q) => {
                let q = *q / k; self.mouse = q; if self.press != 0 { if let Some(v) = slide(self, self.press, q) { c.redraw(); return Out::Slide(self.press, v); } }
                let i = self.hits.iter().rposition(|h| h.r.has(q)); let id = i.map_or(0, |i| self.hits[i].id); c.cur.set(i.map_or(IDC_ARROW, |i| self.hits[i].cur));
                if id != self.hover { self.hover = id; c.redraw(); tip::hide(); } if id != self.tip_for { self.tip_for = id; if let Some(i) = i { if !self.hits[i].tip.is_empty() && self.press == 0 { tip::arm(&self.hits[i].tip, k); } } } Out::None
            }
            Ev::Leave => { tip::hide(); self.tip_for = 0; if self.hover != 0 { self.hover = 0; c.redraw(); } Out::None }
            Ev::Down { b: 0, p: q, n } => {
                tip::hide(); let q = *q / k; self.mouse = q; let Some(h) = self.hits.iter().rev().find(|h| h.r.has(q)) else { return Out::None }; if !h.on { return Out::None; } let id = h.id; self.hover = id; self.press = id; c.capture(); c.redraw(); if let Some(v) = slide(self, id, q) { return Out::Slide(id, v); } Out::Down(id, *n)
            }
            Ev::Up { b: 0, p: q } => { let q = *q / k; let id = std::mem::take(&mut self.press); if id == 0 { return Out::None; } c.release(); c.redraw(); if slide(self, id, q).is_some() { return Out::SlideEnd(id); } if self.hits.iter().any(|h| h.id == id && h.r.has(q)) { Out::Click(id) } else { Out::None } }
            Ev::Destroyed | Ev::Active(false) => { tip::hide(); if self.press != 0 { self.press = 0; c.redraw(); } Out::None }
            _ => Out::None,
        }
    }
}

/// Uygulama logosu karosu: limon kutu, koyu işaret.
pub fn logo(p: &P, x: f64, y: f64) { p.rr(r(x, y, 30., 30.), 7., LIME); p.mark(icons::MARK, pt(x + 6.25, y + 6.25), 17.5, 0., 56., INK); }

// ---- Yazı alanı ----
#[derive(Default, Clone)] pub struct Edit { pub t: Vec<u16>, pub c: usize, pub a: usize, pub multi: bool, pub ro: bool, pub max: usize, undo: Vec<(Vec<u16>, usize)>, sx: f64, typing: bool }
#[derive(PartialEq, Debug, Clone, Copy)] pub enum Ed { No, Moved, Changed }
impl Edit {
    pub fn new(s: &str) -> Edit { let t: Vec<u16> = s.encode_utf16().collect(); Edit { c: t.len(), a: t.len(), t, ..Default::default() } }
    pub fn text(&self) -> String { String::from_utf16_lossy(&self.t) }
    pub fn set(&mut self, s: &str) { self.t = s.encode_utf16().collect(); self.c = self.t.len(); self.a = self.c; }
    pub fn all(&mut self) { self.a = 0; self.c = self.t.len(); }
    fn sel(&self) -> (usize, usize) { (self.a.min(self.c), self.a.max(self.c)) }
    fn save(&mut self, typing: bool) { if !(typing && self.typing) { self.undo.push((self.t.clone(), self.c)); if self.undo.len() > 100 { self.undo.remove(0); } } self.typing = typing; }
    pub fn insert(&mut self, s: &str) -> Ed { self.put(&s.replace("\r\n", "\n").encode_utf16().filter(|c| self.multi || *c != 10).collect::<Vec<_>>(), false) }
    fn put(&mut self, v: &[u16], typing: bool) -> Ed { if self.ro { return Ed::No; } self.save(typing); let (x, y) = self.sel(); let room = if self.max > 0 { self.max.saturating_sub(self.t.len() - (y - x)) } else { usize::MAX }; let v = &v[..v.len().min(room)]; self.t.splice(x..y, v.iter().copied()); self.c = x + v.len(); self.a = self.c; Ed::Changed }
    fn step(&self, i: usize, fwd: bool, word: bool) -> usize {
        let n = self.t.len(); let sp = |i: usize| self.t[i] <= 32; let mut i = i; if fwd { if i >= n { return n; } i += 1; if word { while i < n && !sp(i) { i += 1; } while i < n && sp(i) { i += 1; } } else if i < n && (0xDC00..0xE000).contains(&self.t[i]) { i += 1; } }
        else { if i == 0 { return 0; } i -= 1; if word { while i > 0 && sp(i) { i -= 1; } while i > 0 && !sp(i - 1) { i -= 1; } } else if i > 0 && (0xDC00..0xE000).contains(&self.t[i]) { i -= 1; } } i
    }
    /// `lay`: yukarı/aşağı ve satır başı/sonu için o anki yerleşim.
    pub fn key(&mut self, vk: u16, lay: Option<&Text>) -> Ed {
        let (c, s) = (ctrl(), shift()); let go = |e: &mut Edit, i: usize| { e.c = i; if !s { e.a = i; } e.typing = false; Ed::Moved }; let line = |e: &Edit, end: bool| { let mut i = e.c; if end { while i < e.t.len() && e.t[i] != 10 { i += 1; } } else { while i > 0 && e.t[i - 1] != 10 { i -= 1; } } i };
        match vk {
            0x25 => { let i = if self.a != self.c && !s { self.sel().0 } else { self.step(self.c, false, c) }; go(self, i) } 0x27 => { let i = if self.a != self.c && !s { self.sel().1 } else { self.step(self.c, true, c) }; go(self, i) }
            0x26 | 0x28 if self.multi => { if let Some(l) = lay { let (q, h) = l.caret(self.c); let i = l.hit(pt(q.x, q.y + if vk == 0x26 { -h / 2. } else { h * 1.5 })); go(self, i.min(self.t.len())) } else { Ed::No } }
            0x24 => { let i = if c { 0 } else { line(self, false) }; go(self, i) } 0x23 => { let i = if c { self.t.len() } else { line(self, true) }; go(self, i) }
            0x08 | 0x2E if !self.ro => { if self.a == self.c { self.a = self.step(self.c, vk == 0x2E, c); if self.a == self.c { return Ed::Moved; } } self.put(&[], false) }
            0x0D if self.multi && !self.ro => self.put(&[10], false),
            0x41 if c => { self.all(); Ed::Moved } 0x43 | 0x58 if c => { let (x, y) = self.sel(); if y > x { crate::output::copy_text(&String::from_utf16_lossy(&self.t[x..y])); if vk == 0x58 { return self.put(&[], false); } } Ed::Moved }
            0x56 if c => match crate::output::clipboard_text() { Some(t) => self.insert(&t), None => Ed::Moved }, 0x5A if c => { if let Some((t, i)) = self.undo.pop() { self.t = t; self.c = i; self.a = i; self.typing = false; } Ed::Changed }
            _ => Ed::No,
        }
    }
    pub fn ch(&mut self, u: u16) -> Ed { if u < 32 || u == 127 { return Ed::No; } self.put(&[u], true) }
    pub fn mouse(&mut self, lay: &Text, q: Pt, down: bool, n: u32) { let i = lay.hit(q).min(self.t.len()); if n == 2 { self.a = i; while self.a > 0 && self.t[self.a - 1] > 32 { self.a -= 1; } self.c = i; while self.c < self.t.len() && self.t[self.c] > 32 { self.c += 1; } } else { self.c = i; if down && !shift() { self.a = i; } } self.typing = false; }
    /// Seçim, yazı ve imleç. `at` yazının sol üstü.
    pub fn paint(&self, p: &P, lay: &Text, at: Pt, col: Col, focus: bool, w: f64) {
        let (x, y) = self.sel(); if y > x && focus { for q in lay.ranges(x, y) { p.rect(q.offset(at.x, at.y), argb(110, 0x8F, 0xCF, 0x63)); } } p.text(lay, at, col);
        if focus && blink() { let (q, h) = lay.caret(self.c); p.rect(r(at.x + q.x, at.y + q.y, w, h), col); }
    }
    /// Tek satırlık kutu; kaydırma ve odak çizgisi dahil. `id` tıklaması `field_mouse` ile imlece çevrilir.
    pub fn field(&mut self, u: &mut Ui, p: &P, id: Id, q: R, focus: bool, tip: &str) {
        let c = th(); let q = sn(p.view().0, q); p.border(q, 6., c.field, if focus && !self.ro { c.ink } else { c.line }); let l = self.lay(); let w = q.w - 16.; let x = l.caret(self.c).0.x; if x - self.sx > w { self.sx = x - w; } if x < self.sx { self.sx = x; } if l.wt - self.sx < w { self.sx = (l.wt - w).max(0.); }
        p.clip(q.inflate(-7., -1.)); self.paint(p, &l, pt(q.x + 8. - self.sx, q.y + (q.h - l.h) / 2.), c.text, focus, 1.); p.pop(); u.hit(id, q, tip, IDC_IBEAM);
    }
    fn lay(&self) -> Text { text16(&self.t, Font::Ui, 13., 400, None) }
    pub fn field_mouse(&mut self, u: &Ui, id: Id, down: bool, n: u32) { if let Some(q) = u.rect_of(id) { let l = self.lay(); self.mouse(&l, pt(u.mouse.x - q.x - 8. + self.sx, l.h / 2.), down, n); } }
}
pub fn blink() -> bool { unsafe { GetTickCount64() / 530 % 2 == 0 } }

// ---- İpucu ----
pub mod tip {
    use super::*;
    struct Tip(String); thread_local! { static CUR: RefCell<(usize, Option<Rc<Core>>)> = const { RefCell::new((0, None)) }; }
    fn size(t: &str) -> (f64, f64) { let x = text(t, Font::Ui, 12., 400); (x.w.ceil() + 18., x.h.ceil() + 12.) }
    impl Win for Tip { fn paint(&mut self, c: &Rc<Core>, p: &P) { let k = c.k.get(); p.set(k, 0., 0.); let (w, h) = size(&self.0); p.border(r(0., 0., w, h), 4., th().panel, th().line); p.text(&text(&self.0, Font::Ui, 12., 400), pt(9., 6.), th().text); } }
    pub fn hide() { let (id, w) = CUR.take(); if id != 0 { cancel(id); } if let Some(w) = w { w.close(); } }
    pub fn arm(t: &str, _k: f64) {
        let t = t.to_string(); let id = after(350, move || { let (x, y) = cursor(); let m = mon_at(x as f64, y as f64); let (w, h) = size(&t); let q = ir(0, 0, (w * m.k).ceil() as i32, (h * m.k).ceil() as i32); let mut yy = y + (20. * m.k) as i32; if yy + q.h > m.work.bottom() { yy = y - q.h - 6; }
            let q = IR { x: x.min(m.work.right() - q.w), y: yy, ..q }; let n = Wnd::new(Tip(t), Opt { style: WS_POPUP, ex: WS_EX_TOPMOST | WS_EX_TRANSPARENT, layered: true, noact: true, ..Default::default() }, q); n.c.place(q, false); n.draw_now(); n.c.show(false); CUR.with_borrow_mut(|c| *c = (0, Some(n.c.clone()))); });
        CUR.with_borrow_mut(|c| c.0 = id);
    }
    pub fn is(c: &Rc<Core>) -> bool { CUR.with_borrow(|t| t.1.as_ref().is_some_and(|w| Rc::ptr_eq(w, c))) }
}

// ---- Menü ----
#[derive(Clone)] pub struct Mi { pub t: String, pub icon: &'static str, pub key: String, pub on: bool, pub check: bool, pub sub: Vec<Mi>, pub act: Option<Act> }
pub fn mi(t: &str, icon: &'static str, key: &str, act: impl Fn() + 'static) -> Mi { Mi { t: t.into(), icon, key: key.into(), on: true, check: false, sub: vec![], act: Some(Rc::new(act)) } }
pub fn sep() -> Mi { Mi { t: String::new(), icon: "", key: String::new(), on: false, check: false, sub: vec![], act: None } }
impl Mi { pub fn on(mut self, v: bool) -> Mi { self.on = v; self } pub fn check(mut self, v: bool) -> Mi { self.check = v; self } pub fn sub(mut self, v: Vec<Mi>) -> Mi { self.sub = v; self } fn is_sep(&self) -> bool { self.t.is_empty() } }
const ROW: f64 = 28.; const SEP: f64 = 11.; const M: f64 = 10.;
struct Menu { items: Vec<Mi>, at: Pt, w: f64, h: f64, sel: Option<usize>, open: Option<usize>, ssel: Option<usize>, sub_left: bool, armed: bool, closing: bool }
fn measure_menu(v: &[Mi]) -> (f64, f64) { let w = v.iter().filter(|m| !m.is_sep()).map(|m| 56. + text(&m.t, Font::Ui, 13., 400).w.max(170.) + if m.key.is_empty() { 0. } else { 18. + text(&m.key, Font::Ui, 12., 400).w }).fold(0., f64::max); (w.ceil() + 12., v.iter().map(|m| if m.is_sep() { SEP } else { ROW }).sum::<f64>() + 12.) }
fn row_y(v: &[Mi], i: usize) -> f64 { 6. + v[..i].iter().map(|m| if m.is_sep() { SEP } else { ROW }).sum::<f64>() }
impl Menu {
    fn sub_box(&self) -> Option<R> { let i = self.open?; let (w, h) = measure_menu(&self.items[i].sub); let y = self.at.y + row_y(&self.items, i) - 4.; Some(r(if self.sub_left { self.at.x - w - 2. } else { self.at.x + self.w - 2. }, y.min(self.full_h() - h - M).max(M), w, h)) }
    fn full_h(&self) -> f64 { let s = self.items.iter().filter(|m| !m.sub.is_empty()).map(|m| measure_menu(&m.sub).1).fold(0., f64::max); self.h.max(s) + 2. * M }
    fn panel(p: &P, v: &[Mi], b: R, sel: Option<usize>, open: Option<usize>) {
        let c = th(); p.border(b, 10., c.panel, c.line);
        for (i, m) in v.iter().enumerate() {
            let y = b.y + row_y(v, i); if m.is_sep() { p.rect(r(b.x + 14., (y + 5.).round(), b.w - 28., 1.), c.line); continue; } let q = r(b.x + 6., y, b.w - 12., ROW); if (sel == Some(i) || open == Some(i)) && m.on { p.rr(q, 6., c.hover); } let a = |c: Col| if m.on { c } else { c.alpha(102) };
            if m.check { p.text(&text("✓", Font::Ui, 13., 700), pt(q.x + 7., q.y + 5.), a(c.ink)); } else if !m.icon.is_empty() { p.icon(icons::icon(m.icon), pt(q.x + 7., q.y + (ROW - 17.) / 2.), 17., a(c.text)); }
            let t = text(&m.t, Font::Ui, 13., 400); p.text(&t, pt(q.x + 33., q.y + (ROW - t.h) / 2.), a(c.text)); if !m.key.is_empty() { let t = text(&m.key, Font::Ui, 12., 400); p.text(&t, pt(q.right() - 23. - t.w, q.y + (ROW - t.h) / 2.), a(c.subtle)); } if !m.sub.is_empty() { let t = text("›", Font::Ui, 13., 400); p.text(&t, pt(q.right() - 7. - t.w, q.y + (ROW - t.h) / 2.), a(c.text)); }
        }
    }
    fn find(v: &[Mi], b: R, q: Pt) -> Option<usize> { (0..v.len()).find(|&i| !v[i].is_sep() && r(b.x + 6., b.y + row_y(v, i), b.w - 12., ROW).has(q)) }
    fn next(v: &[Mi], s: Option<usize>, d: isize) -> Option<usize> { let n = v.len() as isize; let mut i = s.map_or(if d > 0 { -1 } else { n }, |s| s as isize); for _ in 0..n { i = (i + d).rem_euclid(n); if !v[i as usize].is_sep() && v[i as usize].on { return Some(i as usize); } } s }
    fn done(&mut self, c: &Core, a: Option<Act>) { if self.closing { return; } self.closing = true; c.close(); if let Some(a) = a { defer(move || a()); } }
    fn fire(&mut self, c: &Core) { let m = match (self.open, self.ssel) { (Some(o), Some(s)) => &self.items[o].sub[s], _ => match self.sel { Some(i) => &self.items[i], None => return } }; if !m.on { return; } if !m.sub.is_empty() { self.open = self.sel; self.ssel = Self::next(&self.items[self.sel.unwrap()].sub, None, 1); c.redraw(); return; } let a = m.act.clone(); self.done(c, a); }
}
impl Win for Menu {
    fn shadow(&self, c: &Core) -> Option<Shadow> { let k = c.k.get(); Some(Shadow { q: r(self.at.x * k, self.at.y * k, self.w * k, self.h * k), rad: 10. * k, blur: 14. * k, dx: 2.1 * k, dy: 2.1 * k, op: 0.22 }) }
    fn paint(&mut self, c: &Rc<Core>, p: &P) { p.set(c.k.get(), 0., 0.); if let (Some(b), Some(o)) = (self.sub_box(), self.open) { for i in 0..6 { p.rr(b.offset(1., 2.).inflate(i as f64, i as f64), 10. + i as f64, argb(7, 0, 0, 0)); } Self::panel(p, &self.items, r(self.at.x, self.at.y, self.w, self.h), self.sel, self.open); Self::panel(p, &self.items[o].sub, b, self.ssel, None); } else { Self::panel(p, &self.items, r(self.at.x, self.at.y, self.w, self.h), self.sel, self.open); } }
    fn ev(&mut self, c: &Rc<Core>, e: &Ev) -> bool {
        match e {
            Ev::Move(q) => { let q = *q / c.k.get(); if let (Some(b), Some(o)) = (self.sub_box(), self.open) { if b.has(q) { let s = Self::find(&self.items[o].sub, b, q); if s != self.ssel { self.ssel = s; c.redraw(); } return true; } } let s = Self::find(&self.items, r(self.at.x, self.at.y, self.w, self.h), q); if s != self.sel || self.ssel.is_some() { self.ssel = None; if s.is_some() { self.sel = s; self.open = s.filter(|&i| !self.items[i].sub.is_empty()); } c.redraw(); } self.armed = true; }
            Ev::Up { b: 0, p: q } => { let q = *q / c.k.get(); let inside = r(self.at.x, self.at.y, self.w, self.h).has(q) || self.sub_box().is_some_and(|b| b.has(q)); if inside && self.armed { if !self.sub_box().is_some_and(|b| b.has(q)) { self.ssel = None; if self.sel.is_some_and(|i| !self.items[i].sub.is_empty()) { return true; } } self.fire(c); } }
            Ev::Leave => { if self.open.is_none() && self.sel.is_some() { self.sel = None; c.redraw(); } }
            Ev::Key { vk, down: true, .. } => { match vk { 0x1B => if self.open.is_some() && self.ssel.is_some() { self.open = None; self.ssel = None; } else { self.done(c, None) }, 0x26 | 0x28 => { let d = if *vk == 0x26 { -1 } else { 1 }; if let (Some(o), true) = (self.open, self.ssel.is_some()) { self.ssel = Self::next(&self.items[o].sub, self.ssel, d); } else { self.open = None; self.sel = Self::next(&self.items, self.sel, d); } } 0x27 => if self.sel.is_some_and(|i| !self.items[i].sub.is_empty()) { self.fire(c) }, 0x25 => { self.open = None; self.ssel = None; } 0x0D | 0x20 => self.fire(c), _ => return false } c.redraw(); return true; }
            Ev::Active(false) => self.done(c, None), _ => {}
        } false
    }
}
/// Menü açar. `at`: ekran pikselinde dayanak (alt kenarına yaslanır); boyutu sıfırsa imleç noktasıdır.
pub fn menu(items: Vec<Mi>, at: IR, owner: Option<HWND>) -> Rc<Core> {
    let (w, h) = measure_menu(&items); let m = mon_at(at.x as f64, at.y as f64); let k = m.k; let sw = items.iter().filter(|m| !m.sub.is_empty()).map(|m| measure_menu(&m.sub).0).fold(0., f64::max); let mut mn = Menu { items, at: pt(M, M), w, h, sel: None, open: None, ssel: None, sub_left: false, armed: true, closing: false };
    let px = |v: f64| (v * k).ceil() as i32; let (mw, mh) = (px(w + 2. * M), px(mn.full_h())); let main_h = px(h + 2. * M); let mut x = at.x; let mut y = at.bottom(); if x + mw > m.work.right() { x = m.work.right() - mw; } if y + main_h > m.work.bottom() { y = (at.y - main_h).max(m.work.y); } x = x.max(m.work.x - px(M));
    if sw > 0. && x + mw + px(sw) > m.work.right() { mn.sub_left = true; mn.at.x = M + sw; x -= px(sw); } let q = ir(x, y, mw + px(sw), mh); // alt menü üstte kalan boşluğa sığmıyorsa pencere yukarı kaydırılır
    let over = (q.bottom() - m.work.bottom()).max(0); if over > 0 { mn.at.y += over as f64 / k; } let q = ir(q.x, q.y - over, q.w, q.h + if over > 0 { (mn.at.y * k) as i32 + main_h - q.h - px(M) } else { 0 }.max(0));
    let n = Wnd::new(mn, Opt { style: WS_POPUP, ex: WS_EX_TOPMOST, layered: true, owner, ..Default::default() }, q); n.c.place(q, false); n.draw_now(); n.c.show(true); n.c.activate(); n.c.clone()
}

/// Açılır kutunun yeri: dayanağın altı, monitöre sığacak biçimde. `w`,`h` DIP (gölge payı dahil).
pub fn popup_rect(at: IR, w: f64, h: f64) -> IR { let m = mon_at(at.x as f64, at.y as f64); let q = ir(at.x, at.bottom(), (w * m.k).ceil() as i32, (h * m.k).ceil() as i32); let y = if q.bottom() > m.work.bottom() { (at.y - q.h).max(m.work.y) } else { q.y }; IR { x: q.x.min(m.work.right() - q.w).max(m.work.x), y, ..q } }
