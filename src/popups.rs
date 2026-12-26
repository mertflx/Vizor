//! Düzenleyicinin küçük açılır kutuları: renk paleti ve yeniden boyutlandırma.
use crate::{geom::*, gfx::*, settings, theme::th, ui::*, win::*};
use std::rc::Rc;
use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};

const PALETTE: [&str; 10] = ["#F5333F", "#FF8A1F", "#FFC93D", "#2FB457", "#D9F26B", "#2D7FF9", "#7A4DE8", "#E84FA0", "#16241A", "#FFFFFF"];
const M: f64 = 8.; // gölge payı
fn card(p: &P, w: f64, h: f64) { p.border(r(M, M, w, h), 10., th().panel, th().line); }
fn shade(c: &Core, w: f64, h: f64) -> Option<Shadow> { let k = c.k.get(); Some(Shadow { q: r(M * k, M * k, w * k, h * k), rad: 10. * k, blur: 12. * k, dx: 1.41 * k, dy: 1.41 * k, op: 0.25 }) }
fn open<T: Win>(b: T, at: IR, owner: HWND, w: f64, h: f64) -> Rc<Wnd<T>> { let q = popup_rect(at, w + 2. * M, h + 2. * M); let n = Wnd::new(b, Opt { style: WS_POPUP, ex: WS_EX_TOPMOST, layered: true, owner: Some(owner), ..Default::default() }, q); n.c.place(q, false); n.draw_now(); n.c.show(true); n.c.activate(); n.c.timer(1, 530); n }

pub struct Palette { ui: Ui, cols: Vec<Col>, e: Edit, set: Rc<dyn Fn(Col)>, drag: bool }
impl Palette { fn size(n: usize) -> (f64, f64) { (172., n.div_ceil(5) as f64 * 30. + 22. + 8. + 29.) } fn done(&self, c: &Core, q: Col) { let f = self.set.clone(); c.close(); defer(move || f(q)); } }
pub fn palette(at: IR, owner: HWND, set: Rc<dyn Fn(Col)>) { let cols: Vec<Col> = PALETTE.iter().map(|s| s.to_string()).chain(settings::cur().custom_colors).filter_map(|s| Col::parse(&s)).collect(); let (w, h) = Palette::size(cols.len()); let mut e = Edit::new("#"); e.max = 9; open(Palette { ui: Ui::default(), cols, e, set, drag: false }, at, owner, w, h); }
impl Win for Palette {
    fn shadow(&self, c: &Core) -> Option<Shadow> { let (w, h) = Palette::size(self.cols.len()); shade(c, w, h) }
    fn paint(&mut self, c: &Rc<Core>, p: &P) {
        let k = c.k.get(); p.set(k, 0., 0.); let (w, h) = Palette::size(self.cols.len()); card(p, w, h); self.ui.begin(); for (i, q) in self.cols.iter().enumerate() { self.ui.swatch(p, 10 + i as u32, sn(k, r(M + 14. + 30. * (i % 5) as f64, M + 14. + 30. * (i / 5) as f64, 24., 24.)), *q, ""); }
        self.e.field(&mut self.ui, p, 1, r(M + 14., M + h - 11. - 29., 144., 29.), true, "HEX renk yazıp Enter'a bas");
    }
    fn ev(&mut self, c: &Rc<Core>, e: &Ev) -> bool {
        match self.ui.ev(c, e) { Out::Click(i) if i >= 10 => { let q = self.cols[i as usize - 10]; self.done(c, q); return true; } Out::Down(1, n) => { self.e.field_mouse(&self.ui, 1, true, n); self.drag = n == 1; c.redraw(); } _ => {} }
        match e {
            Ev::Move(_) if self.drag => { self.e.field_mouse(&self.ui, 1, false, 1); c.redraw(); } Ev::Up { .. } => self.drag = false, Ev::Active(false) => c.close(), Ev::Timer(1) => c.redraw(), Ev::Char(u) => { self.e.ch(*u); c.redraw(); }
            Ev::Key { vk: 0x1B, down: true, .. } => c.close(),
            Ev::Key { vk: 0x0D, down: true, .. } => match Col::parse(&self.e.text()) { Some(q) => { let h = q.argb_hex(); settings::with(|s| { s.custom_colors.retain(|x| *x != h); s.custom_colors.insert(0, h); s.custom_colors.truncate(10); }); settings::save(); self.done(c, q); } None => { self.e.all(); c.redraw(); } },
            Ev::Key { vk, down: true, .. } => { if self.e.key(*vk, None) == Ed::No { return false; } c.redraw(); } _ => return false,
        } true
    }
}

pub struct Resize { ui: Ui, f: [Edit; 2], on: usize, w: f64, h: f64, set: Rc<dyn Fn(f64)>, drag: bool }
const RW: f64 = 380.; const RH: f64 = 51.;
fn resize_w() -> f64 { let b = |t, a| Ui::btn_size(t, Btn { accent: a, ..Default::default() }, 6.).0; 22. + 148. + text("×", Font::Ui, 12.5, 400).w + 20. + 8. + b("%50", false) + 8. + b("Uygula", true) }
pub fn resize(at: IR, owner: HWND, w: f64, h: f64, set: Rc<dyn Fn(f64)>) { let f = |v: f64| { let mut e = Edit::new(&format!("{v:.0}")); e.max = 6; e }; let mut a = f(w); a.all(); open(Resize { ui: Ui::default(), f: [a, f(h)], on: 0, w, h, set, drag: false }, at, owner, resize_w().min(RW), RH); }
impl Resize {
    fn link(&mut self) { let k = if self.on == 0 { self.h / self.w } else { self.w / self.h }; if let Ok(v) = self.f[self.on].text().parse::<i32>() { self.f[1 - self.on].set(&format!("{:.0}", (v as f64 * k).round_ties_even())); } }
    fn go(&mut self, c: &Core) { if let Ok(x) = self.f[0].text().parse::<i32>() { let x = x as f64; if (1. ..=20000.).contains(&x) && x * self.h / self.w <= 60000. { let f = self.set.clone(); let k = x / self.w; c.close(); defer(move || f(k)); } } }
}
impl Win for Resize {
    fn shadow(&self, c: &Core) -> Option<Shadow> { shade(c, resize_w().min(RW), RH) }
    fn paint(&mut self, c: &Rc<Core>, p: &P) {
        p.set(c.k.get(), 0., 0.); let w = resize_w().min(RW); card(p, w, RH); self.ui.begin(); let (mut x, y) = (M + 11., M + 11.); for i in 0..2 { let on = self.on == i; self.f[i].field(&mut self.ui, p, 1 + i as u32, r(x, y, 74., 29.), on, ""); x += 74.; if i == 0 { let t = text("×", Font::Ui, 12.5, 400); p.text(&t, pt(x + 8., y + (29. - t.h) / 2.), th().text); x += t.w + 20.; } }
        x += 8.; let b = Btn::default(); let bw = Ui::btn_size("%50", b, 6.).0; self.ui.btn(p, 3, r(x, y, bw, 29.), "%50", b, ""); x += bw + 8.; let b = Btn { accent: true, ..b }; self.ui.btn(p, 4, r(x, y, Ui::btn_size("Uygula", b, 6.).0, 29.), "Uygula", b, "");
    }
    fn ev(&mut self, c: &Rc<Core>, e: &Ev) -> bool {
        match self.ui.ev(c, e) { Out::Down(i @ 1..=2, n) => { self.on = i as usize - 1; self.f[self.on].field_mouse(&self.ui, i, true, n); self.drag = n == 1; c.redraw(); } Out::Click(3) => { self.on = 0; let v = (self.w / 2.).round_ties_even(); self.f[0].set(&format!("{v:.0}")); self.link(); c.redraw(); } Out::Click(4) => self.go(c), _ => {} }
        match e {
            Ev::Move(_) if self.drag => { let i = self.on; self.f[i].field_mouse(&self.ui, i as u32 + 1, false, 1); c.redraw(); } Ev::Up { .. } => self.drag = false, Ev::Active(false) => c.close(), Ev::Timer(1) => c.redraw(), Ev::Char(u) => { if self.f[self.on].ch(*u) == Ed::Changed { self.link(); } c.redraw(); }
            Ev::Key { vk: 0x1B, down: true, .. } => c.close(), Ev::Key { vk: 0x0D, down: true, .. } => self.go(c), Ev::Key { vk: 0x09, down: true, .. } => { self.on = 1 - self.on; self.f[self.on].all(); c.redraw(); }
            Ev::Key { vk, down: true, .. } => { match self.f[self.on].key(*vk, None) { Ed::No => return false, Ed::Changed => self.link(), _ => {} } c.redraw(); } _ => return false,
        } true
    }
}
