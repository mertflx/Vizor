//! Ekrana sabitlenen, her zaman üstte duran görüntü.
use crate::{app, geom::*, gfx::*, theme::th, ui::{self, mi, sep, Out, Ui}, win::*};
use std::{cell::RefCell, rc::{Rc, Weak}};
use windows::Win32::UI::WindowsAndMessaging::*;

const PAD: f64 = 12.; const BAR_W: f64 = 126.; const BAR_H: f64 = 40.;
const TOOLS: [(&str, &str); 4] = [("edit", "Düzenle"), ("copy", "Kopyala (Ctrl+C)"), ("save", "Kaydet (Ctrl+S)"), ("close", "Kapat (Esc)")];

struct Pin {
    me: Weak<Wnd<Pin>>, ui: Ui, img: Img,
    zoom: f64, min: f64, max: f64, // görüntü pikseli başına fiziksel piksel
    at: (i32, i32), pad: i32, // görüntünün sol üstü (ekran pikseli)
    lay: IR, // görüntünün pencere içindeki yeri (son yerleşim)
    size: (i32, i32), op: f64, hover: bool, grab: Option<(i32, i32)>, pending: bool,
}
thread_local! { static PINS: RefCell<Vec<Rc<Core>>> = const { RefCell::new(Vec::new()) }; }

pub fn close_all() { for c in PINS.with_borrow(|v| v.clone()) { c.close(); } }

/// `x`,`y`: görüntünün sol üstü, fiziksel piksel.
pub fn open(i: Img, x: i32, y: i32) -> Rc<Core> {
    let m = mon_at(x as f64, y as f64); let (iw, ih) = (i.w as f64, i.h as f64);
    let fit = (0.8 * m.work.w as f64 / iw).min(0.8 * m.work.h as f64 / ih).min(1.);
    let (mut x, mut y) = (x, y);
    if fit < 1. { x = x.min(m.work.right() - (iw * fit) as i32).max(m.work.x); y = y.min(m.work.bottom() - (ih * fit) as i32).max(m.work.y); }
    let pin = Pin { me: Weak::new(), ui: Ui::default(), zoom: fit, min: fit.min(0.1), max: (10000. / iw.max(ih)).min(8.).max(1.), img: i, at: (x, y), pad: 0, lay: IR::default(), size: (0, 0), op: 1., hover: false, grab: None, pending: false };
    // Önce hedef monitöre aç (DPI belli olsun), sonra gerçek boyutu uygula.
    let n = Wnd::new(pin, Opt { title: "Vizör – Sabitlenen", style: WS_POPUP, ex: WS_EX_TOPMOST, layered: true, ..Default::default() }, ir(x, y, 100, 100));
    { let mut b = n.b.borrow_mut(); b.me = Rc::downgrade(&n); b.pad = (PAD * n.c.k.get()).round() as i32; }
    n.c.cur.set(IDC_SIZEALL);
    PINS.with_borrow_mut(|v| v.push(n.c.clone()));
    apply(&n); n.c.show(true);
    n.c.clone()
}

/// Pencereyi duruma göre yerleştirir. Ekran dışına taşan kısım için bellek ayrılmaz (büyük yakınlaştırma akıcı kalsın).
fn apply(n: &Rc<Wnd<Pin>>) {
    if !n.c.alive() { return; }
    let (q, changed) = {
        let mut b = n.b.borrow_mut(); b.pending = false;
        let k = n.c.k.get(); let ((w, h), m) = (b.px(), b.pad);
        let full = r((b.at.0 - m) as f64, (b.at.1 - m) as f64, (w.max(((BAR_W + 8.) * k).ceil() as i32) + 2 * m) as f64, (h.max(((BAR_H + 8.) * k).ceil() as i32) + 2 * m) as f64);
        let desk = monitors().iter().map(|m| m.b.rf()).reduce(|a, b| a.union(b)).unwrap_or(full);
        let q = full.intersect(desk).filter(|q| q.w >= 1. && q.h >= 1.).unwrap_or(r(full.x, full.y, 1., 1.)).ir();
        let lay = ir(b.at.0 - q.x, b.at.1 - q.y, w, h); let changed = lay != b.lay || b.size != (q.w, q.h); b.lay = lay; b.size = (q.w, q.h);
        (q, changed)
    };
    n.c.place(q, false);
    if changed { n.c.reshadow(); n.draw_now(); }
}

impl Pin {
    /// Görüntünün ekrandaki boyutu; yükseklik orana bağlı (çizim eşit ölçekli kalsın).
    fn px(&self) -> (i32, i32) { let w = (self.img.w as f64 * self.zoom).round().max(1.); (w as i32, (w * self.img.h as f64 / self.img.w as f64).round().max(1.) as i32) }
    fn schedule(&mut self) { if std::mem::replace(&mut self.pending, true) { return; } let me = self.me.clone(); defer(move || if let Some(n) = me.upgrade() { apply(&n) }); }
    /// `a`: sabit kalacak ekran noktası.
    fn zoom_to(&mut self, z: f64, a: (i32, i32)) {
        let z = z.clamp(self.min, self.max); let k = z / self.zoom; self.zoom = z;
        let f = |a: i32, o: i32| (a as f64 - (a - o) as f64 * k).round() as i32;
        self.at = (f(a.0, self.at.0), f(a.1, self.at.1)); self.schedule();
    }
    /// Araç çubuğunun yeri (DIP).
    fn bar(&self, k: f64) -> R { let w = (self.lay.w as f64 / k).max(BAR_W + 8.); ui::sn(k, r(self.lay.x as f64 / k + w - 4. - BAR_W, self.lay.y as f64 / k + 4., BAR_W, 36.)) }
    fn act(&self, c: &Rc<Core>, id: u32) {
        let (i, c) = (self.img.clone(), c.clone());
        match id {
            1 => { c.close(); defer(move || app::open_editor(i, None)); }
            2 => defer(move || app::copy_toast(&i)),
            3 => defer(move || { app::save_image(&i, false, c.hwnd); }),
            _ => c.close(),
        }
    }
    fn menu(&self, c: &Rc<Core>) {
        let item = |t: &str, ic: &'static str, key: &str, id: u32| { let me = self.me.clone(); mi(t, ic, key, move || if let Some(n) = me.upgrade() { n.b.borrow().act(&n.c, id) }) };
        let v = vec![item("Düzenle", "edit", "", 1), item("Kopyala", "copy", "Ctrl+C", 2), item("Kaydet", "save", "Ctrl+S", 3), sep(), item("Kapat", "close", "Esc", 4), mi("Tüm sabitlenenleri kapat", "", "", close_all)];
        let h = c.hwnd; defer(move || { let (x, y) = cursor(); ui::menu(v, ir(x, y, 0, 0), Some(h)); });
    }
}

impl Win for Pin {
    fn shadow(&self, c: &Core) -> Option<Shadow> {
        let k = c.k.get(); let d = 2. * std::f64::consts::FRAC_1_SQRT_2 * k;
        (self.op >= 1.).then(|| Shadow { q: self.lay.rf(), rad: 6. * k, blur: 12. * k, dx: d, dy: d, op: 0.4 })
    }
    fn paint(&mut self, c: &Rc<Core>, p: &P) {
        let k = c.k.get(); let q = self.lay.rf(); p.set(1., 0., 0.);
        // WPF'te gölge kutusu siyah dolgulu: saydam pikseller siyah görünür (gölge gizliyken değil).
        if self.op >= 1. { p.rr(q, 6. * k, BLACK); }
        p.clip_geo(&g_rr(q, 6. * k), 1.); p.img(&self.img, q, 1., None); p.pop();
        self.ui.begin();
        if self.hover {
            let t = th(); let b = self.bar(k); p.set(k, 0., 0.); p.border(b, 9., t.panel, t.line);
            for (i, (ic, tip)) in TOOLS.iter().enumerate() { self.ui.icon(p, i as u32 + 1, r(b.x + 3. + 30. * i as f64, b.y + 3., 30., 30.), crate::icons::icon(ic), false, true, tip); }
        }
    }
    fn ev(&mut self, c: &Rc<Core>, e: &Ev) -> bool {
        let k = c.k.get();
        if let Out::Click(i) = self.ui.ev(c, e) { self.act(c, i); return true; }
        match e {
            Ev::Move(p) => {
                if !self.hover { self.hover = true; c.redraw(); }
                c.cur.set(if self.bar(k).has(*p / k) { IDC_ARROW } else { IDC_SIZEALL });
                if let Some(g) = self.grab { let s = c.to_screen(*p); let at = (s.0 - g.0, s.1 - g.1); if at != self.at { self.at = at; self.schedule(); } }
            }
            Ev::Leave => { if self.hover && self.grab.is_none() { self.hover = false; c.redraw(); } }
            Ev::Down { b: 0, p, n } => {
                c.activate();
                if self.ui.at(*p / k) != 0 { return true; }
                let s = c.to_screen(*p);
                if *n == 2 { self.zoom_to(1., s); } else { self.grab = Some((s.0 - self.at.0, s.1 - self.at.1)); c.capture(); }
            }
            Ev::Up { b: 0, .. } => if self.grab.take().is_some() { c.release(); },
            Ev::Up { b: 1, .. } => self.menu(c),
            Ev::Wheel { d, p } => {
                let notches = d / 120.;
                if ctrl() {
                    let was = self.op >= 1.; self.op = (self.op + notches * 0.05).clamp(0.15, 1.); c.set_alpha(self.op);
                    if was != (self.op >= 1.) { c.reshadow(); }
                } else { let s = c.to_screen(*p); self.zoom_to(self.zoom * 1.05f64.powf(notches), s); }
            }
            Ev::Key { vk, down: true, .. } => match *vk {
                0x1B => c.close(),
                0x43 if ctrl() && !shift() && !alt() => self.act(c, 2),
                0x53 if ctrl() && !shift() && !alt() => self.act(c, 3),
                _ => return false,
            },
            // Fiziksel boyut aynı kalır; yalnız pay ve araç çubuğu yeni ölçeğe uyar.
            Ev::Dpi => { let m = (PAD * k).round() as i32; self.at = (self.at.0 + m - self.pad, self.at.1 + m - self.pad); self.pad = m; self.size = (0, 0); self.schedule(); }
            Ev::Destroyed => { let h = c.hwnd; PINS.with_borrow_mut(|v| v.retain(|x| x.hwnd != h)); }
            _ => return false,
        }
        true
    }
}
