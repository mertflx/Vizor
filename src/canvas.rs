//! Düzenleyici tuvali. Belge görüntü pikselinde, ekran fiziksel pikselde tutulur: ekran = görüntü * zoom + off.
//! Fare konumları tuvalin sol üstüne göre fiziksel pikseldir.
use crate::{doc::*, geom::*, gfx::*, output, pixels, render, settings, theme::th, ui::{Ed, Edit}, win::*};
use std::{cell::RefCell, rc::Rc};
use windows::core::PCWSTR;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, PartialEq, Debug)] pub enum Drag { None, Pan, ZoomRect, Marquee, MoveMarquee, SizeMarquee, Create, Move, Handle, Cut }
pub type DocRef = Rc<RefCell<Doc>>;
struct Editing { a: Ann, new: bool, e: Edit }
pub struct Canvas {
    pub doc: Option<DocRef>, pub tool: Kind, pub selected: Option<u64>, pub marquee: Option<R>, pub zoom: f64, pub off: Pt, pub mouse: Pt, pub cur: PCWSTR, pub k: f64, pub vw: f64, pub vh: f64, pub focus: bool,
    pub drag: Drag, down: Pt, last: Pt, off0: Pt, handle: usize, space: bool, zkey: bool, moved: bool, dup: bool, mq0: R, made: Option<u64>, edit: Option<Editing>, contrast: Option<f64>, measure: Option<bool>, fitted: bool, text_drag: bool,
}
const INK: Col = crate::theme::INK; const LIME: Col = crate::theme::LIME; const TAG: Col = argb(232, 26, 26, 26);
fn sq(o: Pt, p: Pt) -> Pt { let s = (p.x - o.x).abs().max((p.y - o.y).abs()); pt(o.x + if p.x < o.x { -s } else { s }, o.y + if p.y < o.y { -s } else { s }) }
fn rnd(a: Pt, b: Pt) -> R { let q = R::pts(a, b); R::pts(q.tl().round(), q.br().round()) }
fn style(k: Kind) -> settings::ToolStyle { settings::style_for(&k.name()) }
pub fn color_of(s: &settings::ToolStyle) -> Col { Col::parse(&s.color).unwrap_or(rgb(0xF5, 0x33, 0x3F)) }
fn edge_at(m: R, p: Pt, t: f64) -> Option<usize> {
    let t = t * 0.7; let iy = p.y > m.y - t && p.y < m.bottom() + t; let ix = p.x > m.x - t && p.x < m.right() + t;
    if ix && (p.y - m.y).abs() < t { Some(1) } else if iy && (p.x - m.right()).abs() < t { Some(3) } else if ix && (p.y - m.bottom()).abs() < t { Some(5) } else if iy && (p.x - m.x).abs() < t { Some(7) } else { None }
}
fn rank(k: Kind) -> i32 { match k { Kind::Blur => 0, Kind::Image => 1, Kind::Spotlight => 2, _ => 3 } }
fn top(d: &Doc, p: Pt, t: f64) -> Option<(u64, Kind)> { let mut v: Vec<&Ann> = d.items.iter().collect(); v.sort_by_key(|a| rank(a.kind)); v.iter().rev().find(|a| render::hit(a, p, t)).map(|a| (a.id, a.kind)) }

impl Canvas {
    pub fn new() -> Canvas { Canvas { doc: None, tool: Kind::Select, selected: None, marquee: None, zoom: 1., off: pt(0., 0.), mouse: pt(0., 0.), cur: IDC_ARROW, k: 1., vw: 0., vh: 0., focus: true, drag: Drag::None, down: pt(0., 0.), last: pt(0., 0.), off0: pt(0., 0.), handle: 0, space: false, zkey: false, moved: false, dup: false, mq0: R::default(), made: None, edit: None, contrast: None, measure: None, fitted: true, text_drag: false } }
    pub fn load(&mut self, d: DocRef) { self.end_text(true); self.doc = Some(d); self.selected = None; self.set_mq(None); self.measure = None; self.tool = Kind::Select; self.cur = IDC_ARROW; self.fit(); }
    pub fn resize(&mut self, w: f64, h: f64, k: f64) { if w != self.vw || h != self.vh || k != self.k { self.vw = w; self.vh = h; self.k = k; if self.fitted { self.fit(); } } }
    fn d(&self) -> Option<DocRef> { self.doc.clone() }
    /// Belge değişti: artık bulunmayan seçim düşer.
    pub fn notify(&mut self) { if let (Some(d), Some(s)) = (&self.doc, self.selected) { if d.borrow().get(s).is_none() && self.edit.is_none() { self.selected = None; } } }
    pub fn to_scr(&self, p: Pt) -> Pt { p * self.zoom + self.off }
    pub fn to_img(&self, p: Pt) -> Pt { (p - self.off) / self.zoom }
    fn scr_rect(&self, q: R) -> R { R::pts(self.to_scr(q.tl()), self.to_scr(q.br())) }
    pub fn set_mq(&mut self, m: Option<R>) { self.marquee = m; self.contrast = None; }
    pub fn set_marquee(&mut self, q: R) { self.selected = None; self.set_mq(Some(q)); }
    pub fn set_tool(&mut self, k: Kind) { self.end_text(true); self.tool = k; self.selected = None; self.measure = None; if k != Kind::Select { self.set_mq(None); } self.cur = match k { Kind::Select => IDC_ARROW, Kind::Text => IDC_IBEAM, _ => IDC_CROSS }; }

    // ---- Yakınlaştırma ----
    pub fn fit(&mut self) { self.fitted = true; let Some(d) = self.d() else { return }; if self.vw < 10. { return; } let o = d.borrow().outer(); let m = 24. * self.k; self.zoom_to(((self.vw - m) / o.w).min((self.vh - m) / o.h).min(1.), o); self.fitted = true; }
    fn zoom_to(&mut self, z: f64, q: R) { self.zoom = z.clamp(0.03, 64.); self.off = pt((self.vw - q.w * self.zoom) / 2. - q.x * self.zoom, (self.vh - q.h * self.zoom) / 2. - q.y * self.zoom).round(); self.fitted = false; }
    pub fn zoom_rect(&mut self, q: R) { self.zoom_to((self.vw * 0.85 / q.w.max(1.)).min(self.vh * 0.85 / q.h.max(1.)), q); }
    pub fn zoom_at(&mut self, f: f64, at: Option<Pt>) {
        let c = at.unwrap_or(pt(self.vw / 2., self.vh / 2.)); let mut z = (self.zoom * f).clamp(0.03, 64.); if (self.zoom < 1.) != (z < 1.) && self.zoom != 1. { z = 1.; } // %100'de dur
        let i = self.to_img(c); self.zoom = z; self.off = (c - i * z).round(); self.fitted = false;
    }
    pub fn actual(&mut self) { if let Some(d) = self.d() { let o = self.marquee.unwrap_or_else(|| d.borrow().outer()); self.zoom_to(1., o); } }

    // ---- Çizim ----
    /// `oy`: tuvalin pencere içindeki üst kenarı (fiziksel).
    pub fn paint(&mut self, p: &P, oy: f64) {
        let (k, vw, vh) = (self.k, self.vw, self.vh); let view = r(0., 0., vw, vh); p.set(1., 0., oy); p.clip(view); p.rect(view, th().canvas); let Some(d) = self.d() else { p.pop(); return }; let d = d.borrow(); let t = th();
        let page = self.scr_rect(d.outer()); if let Some(v) = page.intersect(view) { p.checker(v.offset(0., oy), (9. * k).round() as i32, t.check_a, t.check_b); } let fr = |q: R| r(q.x.floor() - 0.5, q.y.floor() - 0.5, q.w.round_ties_even() + 1., q.h.round_ties_even() + 1.); p.s_rect(fr(page), t.edge, 1.);
        p.set(self.zoom, self.off.x, self.off.y + oy); render::composite(p, &d, self.edit.as_ref().map(|e| e.a.id)); if let Some(e) = &self.edit { let l = render::ann_text(&e.a); let l = if e.e.t.is_empty() { l } else { text16(&e.e.t, render::face(&e.a).0, render::font_px(&e.a), render::face(&e.a).1, None) }; e.e.paint(p, &l, e.a.p[0] + render::text_pad(&e.a), e.a.color, self.focus, (1.5 * k / self.zoom).max(0.5)); } p.set(1., 0., oy);
        if let Some(m) = self.marquee {
            let q = self.scr_rect(m); p.geo(&g_minus(&g_rect(view), &g_rect(q)), argb(105, 16, 16, 16)); let b = fr(q); p.s_rect(b, INK, 4. * k); p.s_rect(b, LIME, 2. * k);
            if !matches!(self.drag, Drag::Marquee | Drag::MoveMarquee) { for h in render::box_pts(q) { let z = r(h.x - 3.5 * k, h.y - 3.5 * k, 7. * k, 7. * k); p.rect(z, LIME); p.s_rect(z, INK, 1.5 * k); } }
            let mx = q.x + q.w / 2.; self.label(p, &format!("{:.0} × {:.0} px", m.w, m.h), mx, (q.bottom() + 10. * k).min(vh - 46. * k), true);
            if self.drag == Drag::None { self.label(p, "Kırpmak için Enter", mx, (q.bottom() + 34. * k).min(vh - 22. * k), false); let c = *self.contrast.get_or_insert_with(|| pixels::contrast(&d.raster, m.ir())); self.label(p, &format!("Karşıtlık {c:.1}").replace('.', ","), mx, (q.y - 30. * k).max(4. * k), true); }
        }
        if let Some((x, a, b)) = (self.drag == Drag::Cut).then(|| self.band(&d)).flatten() {
            let c = d.canvas(); let q = self.scr_rect(if x { r(a, c.y, b - a, c.h) } else { r(c.x, a, c.w, b - a) }); p.rect(q, argb(170, 24, 24, 24)); let (u, v) = if x { (pt(q.x, q.bottom()), pt(q.right(), q.y)) } else { (pt(q.right(), q.y), pt(q.x, q.bottom())) }; for (col, w) in [(INK, 4. * k), (LIME, 2. * k)] { p.line(q.tl(), u, col, w, Pen::Flat); p.line(v, q.br(), col, w, Pen::Flat); }
            self.label(p, &format!("−{:.0} px", b - a), q.x + q.w / 2., (q.y + q.h / 2. - 11. * k).clamp(4. * k, (vh - 30. * k).max(4. * k)), true);
        }
        if self.drag == Drag::ZoomRect { let q = R::pts(self.to_scr(self.down), self.to_scr(self.last)); p.rect(q, LIME.alpha(60)); p.s_rect(q, INK, 1.5 * k); }
        if let Some(a) = self.selected.and_then(|s| d.get(s)).filter(|_| self.drag != Drag::Create && self.edit.is_none()) {
            let hs = render::handles(a); if hs.is_empty() || a.kind == Kind::Text { let b = if a.kind == Kind::Text { render::text_box(a) } else { render::bounds(a) }; let q = self.scr_rect(b).inflate(4. * k, 4. * k); p.s_rr(q, 4. * k, INK, 3. * k); p.s_rr(q, 4. * k, LIME, 1.5 * k); }
            for h in hs { let c = self.to_scr(h); p.el(c, 5. * k, 5. * k, LIME); p.s_el(c, 5. * k, 5. * k, INK, 2. * k); }
        }
        if let Some((hz, m)) = self.measure.and_then(|h| self.measured(&d, h).map(|m| (h, m))) {
            self.ruler(p, &m, hz); let (a, b) = (self.to_scr(m.p[0]), self.to_scr(m.p[1]));
            self.label(p, &format!("{:.0} px   ±{}", (m.p[1] - m.p[0]).len(), settings::tolerance()), (a.x + b.x) / 2. + if hz { 0. } else { 56. * k }, (a.y + b.y) / 2. + if hz { 10. * k } else { -9. * k }, true);
        } else if let Some((h, v)) = self.gauging().then(|| self.measured(&d, true).zip(self.measured(&d, false))).flatten() {
            self.ruler(p, &h, true); self.ruler(p, &v, false); let c = self.to_scr(self.mouse);
            self.label(p, &format!("{:.0} × {:.0} px   ±{}", (h.p[1] - h.p[0]).len(), (v.p[1] - v.p[0]).len(), settings::tolerance()), c.x + 70. * k, c.y + 14. * k, true);
        }
        p.pop();
    }
    /// Sürüklenen kesme şeridi: (dikey mi, baş, son). Yönü sürüklemenin uzun kenarı belirler.
    fn band(&self, d: &Doc) -> Option<(bool, f64, f64)> { let (o, p, c) = (self.down, self.last, d.canvas()); let x = (p.x - o.x).abs() > (p.y - o.y).abs(); let (a, b, lo, hi) = if x { (o.x, p.x, c.x, c.right()) } else { (o.y, p.y, c.y, c.bottom()) }; let (a, b) = (a.min(b).max(lo).round(), a.max(b).min(hi).round()); (b - a >= 1. && (b - a) * self.zoom > 3.).then_some((x, a, b)) }
    fn label(&self, p: &P, t: &str, cx: f64, y: f64, bg: bool) { let k = self.k; let f = text(t, Font::Ui, 12. * k, 400); let w = f.w + 14. * k; let lo = w / 2. + 4.; let cx = cx.clamp(lo, (self.vw - w / 2. - 4.).max(lo)); p.rr(r(cx - w / 2., y, w, f.h + 5. * k), 5. * k, if bg { TAG } else { TAG.alpha(150) }); p.text(&f, pt(cx - f.w / 2., y + 2.5 * k), WHITE); }
    /// Cetvel aracı boşta: imlecin altında iki yönlü canlı ölçüm gösterilir.
    fn gauging(&self) -> bool { self.tool == Kind::Ruler && self.drag == Drag::None && self.edit.is_none() }
    fn ruler(&self, p: &P, m: &Ann, hz: bool) {
        let k = self.k; let (a, b) = (self.to_scr(m.p[0]), self.to_scr(m.p[1])); let n = if hz { pt(0., 7. * k) } else { pt(7. * k, 0.) };
        for (c, w) in [(INK, 4. * k), (LIME, 2. * k)] { p.line(a, b, c, w, Pen::Flat); p.line(a - n, a + n, c, w, Pen::Flat); p.line(b - n, b + n, c, w, Pen::Flat); }
    }
    fn measured(&self, d: &Doc, hz: bool) -> Option<Ann> {
        let (x, y) = (self.mouse.x.trunc() as i32, self.mouse.y.trunc() as i32); if x < 0 || y < 0 || x >= d.raster.w || y >= d.raster.h { return None; } let (a, b) = pixels::measure(&d.raster, x, y, hz, settings::tolerance()); let (a, b) = (a as f64, b as f64); let s = style(Kind::Ruler);
        let mut m = Ann::new(Kind::Ruler); m.color = color_of(&s); m.size = s.size; m.p = if hz { vec![pt(a, y as f64 + 0.5), pt(b, y as f64 + 0.5)] } else { vec![pt(x as f64 + 0.5, a), pt(x as f64 + 0.5, b)] }; Some(m)
    }

    // ---- Fare ----
    pub fn press(&mut self, s: Pt, b: u8, n: u32) {
        let Some(d) = self.d() else { return }; let p = self.to_img(s); if let Some(e) = &mut self.edit { let l = text16(&e.e.t, render::face(&e.a).0, render::font_px(&e.a), render::face(&e.a).1, None); let at = e.a.p[0] + render::text_pad(&e.a); if b == 0 && r(at.x, at.y, l.wt.max(20.), l.h).inflate(3. / self.zoom, 3. / self.zoom).has(p) { e.e.mouse(&l, p - at, true, n); self.text_drag = n == 1; } else { self.end_text(true); } return; }
        self.mouse = p; self.down = p; self.last = p; self.moved = false; self.dup = false; let t = 7. * self.k / self.zoom; if b != 0 || self.space { self.drag = Drag::Pan; self.off0 = self.off; self.down = s; self.cur = IDC_SIZEALL; return; } if self.zkey { self.drag = Drag::ZoomRect; return; }
        let mut d = d.borrow_mut();
        if let Some(hz) = self.measure { if let Some(m) = self.measured(&d, hz) { d.checkpoint(None); self.measure = None; self.selected = Some(m.id); d.items.push(m); } return; }
        if let Some(a) = self.selected.and_then(|s| d.get(s)) {
            if let Some(i) = render::handles(a).iter().rposition(|h| (*h - p).len() < t * 1.3) { d.checkpoint(None); self.handle = i; self.drag = Drag::Handle; return; }
            if self.tool != Kind::Select && render::hit(a, p, t / 2.) { let id = a.id; self.start_move(&mut d, id); return; }
        }
        if self.tool == Kind::Select {
            if let Some(m) = self.marquee { if let Some(i) = self.mq_handle(m, p, t) { self.handle = i; self.mq0 = m; self.drag = Drag::SizeMarquee; return; } if m.has(p) && !ctrl() { self.mq0 = m; self.drag = Drag::MoveMarquee; return; } }
            if ctrl() { let f = pixels::flood(&d.raster, p.x.trunc() as i32, p.y.trunc() as i32); if f.w > 0 { self.set_marquee(f.rf()); } return; }
            if let Some((id, k)) = top(&d, p, t / 2.) { self.set_mq(None); if n == 2 && k == Kind::Text { self.selected = Some(id); let a = d.get(id).unwrap().clone(); self.begin_text(&mut d, a, false); return; } self.start_move(&mut d, id); return; }
            self.selected = None; self.set_mq(None); self.drag = Drag::Marquee; return;
        }
        if self.tool == Kind::Cut { self.drag = Drag::Cut; return; }
        if self.tool == Kind::Text { if let Some((id, Kind::Text)) = top(&d, p, t / 2.) { let a = d.get(id).unwrap().clone(); self.begin_text(&mut d, a, false); return; } }
        let st = style(self.tool); let mut a = Ann::new(self.tool); a.color = color_of(&st); a.size = st.size; a.style = st.style; if self.tool == Kind::Text { a.p.push(pt(p.x, p.y - render::font_px(&a) * 0.7)); self.begin_text(&mut d, a, true); return; }
        d.checkpoint(None); a.p.push(p); match self.tool { Kind::Counter => a.number = next_number(&d), Kind::Pen | Kind::Highlight => {} _ => a.p.push(p) } self.made = Some(a.id); self.selected = Some(a.id); d.items.push(a); self.drag = Drag::Create;
    }
    fn mq_handle(&self, m: R, p: Pt, t: f64) -> Option<usize> { render::box_pts(m).iter().position(|h| (*h - p).len() < t * 1.3).or_else(|| edge_at(m, p, t)) }
    fn start_move(&mut self, d: &mut Doc, id: u64) { d.checkpoint(None); self.dup = alt(); self.selected = Some(id); self.drag = Drag::Move; }

    /// Tuval yeniden çizilmeliyse true (yalnız imleç bilgisi değiştiyse false).
    pub fn drag_to(&mut self, s: Pt) -> bool {
        let Some(dr) = self.d() else { return false }; let p = self.to_img(s); self.mouse = p; let sh = shift(); let v = p - self.last;
        if let Some(e) = &mut self.edit { if self.text_drag { let l = text16(&e.e.t, render::face(&e.a).0, render::font_px(&e.a), render::face(&e.a).1, None); let at = e.a.p[0] + render::text_pad(&e.a); e.e.mouse(&l, p - at, false, 1); return true; } }
        match self.drag {
            Drag::Pan => { self.off = (self.off0 + (s - self.down)).round(); if (s - self.down).len() > 3. * self.k { self.moved = true; } self.fitted = false; } Drag::ZoomRect | Drag::Cut => self.last = p,
            Drag::Marquee => { if self.space { self.down += v; } self.last = p; let q = if sh { sq(self.down, p) } else { p }; self.set_mq(Some(rnd(self.down, q))); }
            Drag::MoveMarquee => { let v = (p - self.down).round(); self.set_mq(Some(self.mq0.offset(v.x, v.y))); self.moved = true; }
            Drag::SizeMarquee => { if (p - self.down).len() * self.zoom > 3. { self.moved = true; } if self.moved { let m = self.mq0; let (mut x0, mut y0, mut x1, mut y1) = (m.x, m.y, m.right(), m.bottom()); render::edges(self.handle, p, &mut x0, &mut y0, &mut x1, &mut y1); self.set_mq(Some(rnd(pt(x0, y0), pt(x1, y1)))); } }
            Drag::Create => { let mut d = dr.borrow_mut(); let Some(a) = self.made.and_then(|m| d.get_mut(m)) else { return false };
                if self.space { a.shift(v); self.down += v; self.last = p; return true; } let o = self.down;
                match a.kind {
                    Kind::Pen | Kind::Highlight => if sh { let q = a.p[0]; a.p = vec![q, if (p.y - q.y).abs() < (p.x - q.x).abs() { pt(p.x, q.y) } else { p }]; } else if (p - *a.p.last().unwrap()).len() * self.zoom > 2.5 { a.p.push(p); },
                    Kind::Counter => a.p[0] = p, Kind::Ruler => a.p = vec![o, render::straight(o, p)], _ if a.is_box() => { let b = R::pts(o, if sh { sq(o, p) } else { p }); a.p = vec![b.tl(), b.br()]; }
                    _ => { let q = if sh { render::snap(o, p) } else { p }; a.p = if a.kind == Kind::Arrow && ctrl() { vec![q, o] } else { vec![o, q] }; }
                } if (p - o).len() * self.zoom > 4. { self.moved = true; } self.last = p; }
            Drag::Move => { let mut d = dr.borrow_mut(); let Some(id) = self.selected else { return false }; if !self.moved && (p - self.down).len() * self.zoom < 4. { return true; } let mut v = v;
                if !self.moved { if self.dup { if let Some(mut c) = d.get(id).map(Ann::dup) { if c.kind == Kind::Counter { c.number = next_number(&d); } self.selected = Some(c.id); d.items.push(c); } } v = p - self.down; } self.moved = true; if let Some(a) = self.selected.and_then(|s| d.get_mut(s)) { a.shift(v); } self.last = p; }
            Drag::Handle => { let mut d = dr.borrow_mut(); if let Some(a) = self.selected.and_then(|s| d.get_mut(s)) { render::drag_handle(a, self.handle, p, sh); self.moved = true; } }
            Drag::None => { self.cur = self.hover_cursor(p); return self.measure.is_some() || self.gauging(); }
        } true
    }
    fn hover_cursor(&self, p: Pt) -> PCWSTR {
        let t = 7. * self.k / self.zoom; if self.zkey { return IDC_CROSS; } if self.space { return IDC_SIZEALL; } let Some(d) = &self.doc else { return IDC_ARROW }; let d = d.borrow();
        if self.selected.and_then(|s| d.get(s)).is_some_and(|a| render::handles(a).iter().any(|h| (*h - p).len() < t * 1.3)) { return IDC_HAND; } if self.tool == Kind::Text { return IDC_IBEAM; } if self.tool != Kind::Select { return IDC_CROSS; }
        if let Some(m) = self.marquee { if let Some(i) = self.mq_handle(m, p, t) { return match i { 0 | 4 => IDC_SIZENWSE, 2 | 6 => IDC_SIZENESW, 1 | 5 => IDC_SIZENS, _ => IDC_SIZEWE }; } if m.has(p) { return IDC_SIZEALL; } } if top(&d, p, t / 2.).is_some() { IDC_SIZEALL } else { IDC_ARROW }
    }
    pub fn release(&mut self, s: Pt) {
        self.text_drag = false; let Some(dr) = self.d() else { return }; let dg = std::mem::replace(&mut self.drag, Drag::None); let mut d = dr.borrow_mut();
        match dg {
            Drag::Pan => self.cur = IDC_ARROW, Drag::ZoomRect => { let q = R::pts(self.down, self.last); if q.w * self.zoom > 8. && q.h * self.zoom > 8. { self.zoom_rect(q) } else { let c = self.to_scr(self.down); self.zoom_at(4., Some(c)) } }
            Drag::Cut => if let Some((x, a, b)) = self.band(&d) { let s = style(Kind::Cut); if d.cut(x, a, b, (s.style == 1).then(|| (color_of(&s), 2.))) { drop(d); self.measure = None; if self.fitted { self.fit(); } } },
            Drag::Marquee => if let Some(m) = self.marquee { if m.w < 2. || m.h < 2. { self.set_mq(None) } else if alt() { self.set_mq(Some(pixels::auto_adjust(&d.raster, m.ir()).rf())) } },
            Drag::SizeMarquee if !self.moved => { // kenara tıklama: yalnızca o kenarı içeriğe oturt
                let s = self.mq0; let f = pixels::auto_adjust(&d.raster, s.ir()).rf(); let (mut x0, mut y0, mut x1, mut y1) = (s.x, s.y, s.right(), s.bottom()); let h = self.handle; if matches!(h, 0 | 6 | 7) { x0 = f.x } if matches!(h, 2..=4) { x1 = f.right() } if matches!(h, 0..=2) { y0 = f.y } if matches!(h, 4..=6) { y1 = f.bottom() } if x1 > x0 && y1 > y0 { self.set_mq(Some(r(x0, y0, x1 - x0, y1 - y0))); }
            }
            Drag::MoveMarquee if !self.moved => self.set_mq(None), Drag::SizeMarquee => if self.marquee.is_some_and(|z| z.w < 1. || z.h < 1.) { self.set_mq(None) },
            Drag::Create => if let Some(id) = self.made.take() { let k = d.get(id).map(|a| a.kind); if matches!(k, Some(Kind::Counter | Kind::Pen)) || self.moved { expand(&mut d, id); } else {
                d.items.retain(|a| a.id != id); self.selected = top(&d, self.to_img(s), 4. / self.zoom).map(|t| t.0);
                // Cetvelle boş yere tek tık: canlı görünen iki ölçü resme eklenir (tek geri alma adımı)
                let both: Vec<Ann> = if k == Some(Kind::Ruler) && self.selected.is_none() { [true, false].iter().filter_map(|&hz| self.measured(&d, hz)).collect() } else { vec![] };
                if both.is_empty() { d.drop_checkpoint(); } else { d.items.extend(both); }
            } },
            Drag::Move | Drag::Handle => if !self.moved { d.drop_checkpoint(); } else if let Some(s) = self.selected { expand(&mut d, s); }, _ => {}
        }
    }
    pub fn wheel(&mut self, dl: f64, at: Pt) { if self.measure.is_some() || self.tool == Kind::Ruler && shift() { settings::step_tolerance(dl > 0.); settings::save(); } else if shift() { self.off.x += dl * 0.6; self.fitted = false; } else { self.zoom_at(1.2f64.powf(dl / 120.), Some(at)); } }

    // ---- Metin düzenleme ----
    fn begin_text(&mut self, d: &mut Doc, a: Ann, new: bool) { self.drag = Drag::None; if !new { d.checkpoint(None); } self.selected = Some(a.id); let mut e = Edit::new(&a.text); e.multi = true; e.all(); self.edit = Some(Editing { a, new, e }); }
    pub fn editing(&self) -> bool { self.edit.is_some() }
    /// Düzenlenen metin nesnesi (özellik paneli onu değiştirir).
    pub fn edited(&mut self) -> Option<&mut Ann> { self.edit.as_mut().map(|e| &mut e.a) }
    pub fn set_text(&mut self, t: &str) { if let Some(e) = &mut self.edit { e.e.set(t); e.a.text = t.into(); } }
    pub fn end_text(&mut self, _keep: bool) {
        let (Some(e), Some(d)) = (self.edit.take(), self.d()) else { return }; let mut d = d.borrow_mut(); let id = e.a.id; if e.a.text.trim().is_empty() { if !e.new { d.items.retain(|a| a.id != id); } self.selected = None; return; }
        if e.new { d.checkpoint(None); d.items.push(e.a); } else if let Some(a) = d.get_mut(id) { *a = e.a; } self.selected = Some(id); expand(&mut d, id);
    }
    /// Yazarken basılan tuş; işlendiyse true.
    pub fn text_key(&mut self, vk: u16) -> bool {
        if self.edit.is_none() { return false; } if vk == 0x1B || vk == 0x0D && ctrl() { self.end_text(true); return true; } let tab = (vk == 9).then(|| pixels::format_color(self.color_at(), &settings::with(|s| s.color_format.clone()))); let e = self.edit.as_mut().unwrap();
        let l = text16(&e.e.t, render::face(&e.a).0, render::font_px(&e.a), render::face(&e.a).1, None); let r = match &tab { Some(t) => e.e.insert(t), None => e.e.key(vk, Some(&l)) }; if r == Ed::Changed { e.a.text = e.e.text(); } r != Ed::No
    }
    pub fn text_char(&mut self, u: u16) -> bool { if let Some(e) = &mut self.edit { if e.e.ch(u) == Ed::Changed { e.a.text = e.e.text(); return true; } } false }
    pub fn color_at(&self) -> Col { self.doc.as_ref().map_or(CLEAR, |d| d.borrow().raster.at(self.mouse.x.floor() as i32, self.mouse.y.floor() as i32)) }

    // ---- Eylemler ----
    pub fn add_image(&mut self, i: Img, append: bool) {
        let Some(dr) = self.d() else { return }; self.end_text(true); { let mut d = dr.borrow_mut(); d.checkpoint(None); let c = d.canvas(); let (w, h) = (i.w as f64, i.h as f64); let o = if append { if c.w > c.h * 1.3 { pt(c.x, c.bottom() + 20.) } else { pt(c.right() + 20., c.y) } } else { pt(c.x + (c.w - w) / 2., c.y + (c.h - h) / 2.).round() };
            let mut a = Ann::new(Kind::Image); a.p = vec![o, o + pt(w, h)]; a.image = Some(i); a.expands = append || settings::with(|s| s.expand_canvas); self.selected = Some(a.id); d.items.push(a); } self.tool = Kind::Select; self.set_mq(None); self.fit();
    }
    fn mq_on_canvas(&self, d: &Doc) -> Option<R> { self.marquee.and_then(|m| m.intersect(d.canvas())).filter(|m| m.w >= 1. && m.h >= 1.) }
    pub fn crop(&mut self) { let Some(d) = self.d() else { return }; let m = self.mq_on_canvas(&d.borrow()); let Some(m) = m else { return }; d.borrow_mut().set_crop(m); self.set_mq(None); self.fit(); }
    pub fn adjust(&mut self) { if let (Some(d), Some(m)) = (self.d(), self.marquee) { let q = pixels::auto_adjust(&d.borrow().raster, m.ir()).rf(); self.set_marquee(q); } }
    pub fn pad(&mut self, n: f64) { if let Some(m) = self.marquee { if m.w + 2. * n > 1. && m.h + 2. * n > 1. { self.set_marquee(m.inflate(n, n)); } } }
    pub fn erase(&mut self, st: i32) { let (Some(d), Some(m)) = (self.d(), self.marquee) else { return }; let mut d = d.borrow_mut(); d.checkpoint(None); let mut a = Ann::new(Kind::Blur); a.style = st; a.size = style(Kind::Blur).size; a.p = vec![m.tl(), m.br()]; self.set_mq(None); self.selected = (st != 3).then_some(a.id); d.items.push(a); }
    pub fn delete(&mut self) { let (Some(d), Some(s)) = (self.d(), self.selected) else { return }; self.edit = None; let mut d = d.borrow_mut(); d.checkpoint(None); d.items.retain(|a| a.id != s); self.selected = None; }
    pub fn paste_ann(&mut self, mut a: Ann) { let Some(d) = self.d() else { return }; let mut d = d.borrow_mut(); d.checkpoint(None); a.shift(pt(16., 16.)); self.selected = Some(a.id); d.items.push(a); }
    pub fn duplicate(&mut self) { let c = self.current().map(|a| a.dup()); if let Some(c) = c { self.paste_ann(c); } }
    /// Seçili nesnenin kopyası.
    pub fn current(&self) -> Option<Ann> { if let Some(e) = &self.edit { return Some(e.a.clone()); } self.doc.as_ref().and_then(|d| self.selected.and_then(|s| d.borrow().get(s).cloned())) }
    /// Seçili alanın ya da tüm belgenin çıktısı.
    pub fn output(&mut self) -> Option<Img> { self.end_text(true); let d = self.d()?; let d = d.borrow(); Some(render::export(&d, self.mq_on_canvas(&d))) }

    /// Tuval kısayolları; işlendiyse true.
    pub fn key(&mut self, vk: u16) -> bool {
        let Some(dr) = self.d() else { return false }; let (c, s) = (ctrl(), shift()); let n = if s { 10. } else { 1. }; let sel_img = self.current().is_some_and(|a| a.kind == Kind::Image);
        match vk {
            0x25..=0x28 => {
                let v = match vk { 0x25 => pt(-n, 0.), 0x27 => pt(n, 0.), 0x26 => pt(0., -n), _ => pt(0., n) };
                if let Some(m) = self.marquee { if !c { self.set_marquee(m.offset(v.x, v.y)); } else if m.w + v.x >= 1. && m.h + v.y >= 1. { self.set_marquee(r(m.x, m.y, m.w + v.x, m.h + v.y)); } return true; }
                if let Some(s) = self.selected { let mut d = dr.borrow_mut(); d.checkpoint(Some("nudge")); if let Some(a) = d.get_mut(s) { a.shift(v); } return true; } self.measure = Some(vk == 0x25 || vk == 0x27); true
            }
            0x20 => { self.space = true; true } 0x2E | 0x08 => { if self.selected.is_some() { self.delete(); } else if self.marquee.is_some() { self.erase(3); } true } 0x0D if self.marquee.is_some() => { self.crop(); true }
            0x1B => { if self.measure.take().is_some() { return true; } if self.marquee.is_some() || self.selected.is_some() { self.set_mq(None); self.selected = None; return true; } if self.tool != Kind::Select { self.set_tool(Kind::Select); return true; } false }
            0xDB | 0xDD if self.marquee.is_some() => { self.pad(if vk == 0xDB { -n } else { n }); true } _ if c || alt() => false,
            0x5A => { self.zkey = true; self.cur = IDC_CROSS; true } 0x31 | 0x61 | 0x32 | 0x62 if !sel_img => { self.measure = Some(vk & 0xF == 1); true }
            0x31..=0x39 if sel_img => { let mut d = dr.borrow_mut(); d.checkpoint(Some("op")); if let Some(a) = self.selected.and_then(|s| d.get_mut(s)) { a.opacity = if vk == 0x39 { 1. } else { (vk - 0x30) as f64 / 10. }; } true }
            0x51 | 0x57 if self.marquee.is_some() => { let m = self.marquee.unwrap(); let q = if vk == 0x51 { m.tl() } else { m.br() }; self.zoom_to(8., r(q.x - 1., q.y - 1., 2., 2.)); true } 0x41 if self.marquee.is_some() => { self.adjust(); true } 0x42 if self.marquee.is_some() => { self.erase(style(Kind::Blur).style); true } _ => false,
        }
    }
    pub fn key_up(&mut self, vk: u16) { if vk == 0x20 { self.space = false; } if vk == 0x5A { self.zkey = false; self.cur = self.hover_cursor(self.mouse); } }
    pub fn reset_keys(&mut self) { self.space = false; self.zkey = false; }
    pub fn copy_color(&self, c: Col) -> String { let t = pixels::format_color(c, &settings::with(|s| s.color_format.clone())); output::copy_text(&t); t }
}
fn next_number(d: &Doc) -> i32 { d.items.iter().filter(|a| a.kind == Kind::Counter).map(|a| a.number).max().unwrap_or(0) + 1 }
fn expand(d: &mut Doc, id: u64) { let on = settings::with(|s| s.expand_canvas); if let Some(a) = d.get_mut(id) { a.expands = !matches!(a.kind, Kind::Blur | Kind::Spotlight) && on; } }
