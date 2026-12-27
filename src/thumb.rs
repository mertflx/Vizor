//! Yakalamadan sonra imlecin yanında beliren küçük önizleme kartı.
use crate::{app, geom::*, gfx::*, output, settings, theme::th, toast, ui::{self, Out, Ui}, win::*};
use std::{cell::{Cell, RefCell}, rc::Rc};
use windows::Win32::UI::WindowsAndMessaging::*;

const M: f64 = 16.; const W: f64 = 250.; const SECS: u32 = 8000;
const CLOSE: u32 = 1; const PREVIEW: u32 = 2;
const ROW: [(&str, &str); 7] = [("edit", "Düzenle"), ("copy", "Kopyala"), ("save", "Kaydet"), ("ocr", "Metni tanı"), ("search", "Görsel ara"), ("ai", "Yapay zekaya sor"), ("pin", "Sabitle")];

struct Thumb {
    ui: Ui, img: Img, pic: (f64, f64), // resmin DIP boyutu
    press: Option<Pt>, grab: Option<Pt>,
    st: Rc<Cell<(bool, bool)>>, // (fare üstünde, dosya sürükleniyor)
}
thread_local! { static CUR: RefCell<Option<Rc<Core>>> = const { RefCell::new(None) }; }

/// Önceki kartı kapatır.
pub fn open(i: Img, x: i32, y: i32) -> Rc<Core> {
    if let Some(c) = CUR.take().filter(|c| c.alive()) { c.hide(); c.close(); }
    let m = mon_at(x as f64, y as f64); let s = (230. / i.w as f64).min(170. / i.h as f64).min(1.);
    let t = Thumb { ui: Ui::default(), pic: (i.w as f64 * s, i.h as f64 * s), img: i, press: None, grab: None, st: Default::default() };
    let (w, h) = t.size(m.k);
    let left = if x + w <= m.work.right() { x } else { x - w }; let top = if y + h <= m.work.bottom() { y } else { y - h };
    let q = ir(left.min(m.work.right() - w).max(m.work.x), top.min(m.work.bottom() - h).max(m.work.y), w, h);
    let n = Wnd::new(t, Opt { title: "Vizor – Önizleme", style: WS_POPUP, ex: WS_EX_TOPMOST, layered: true, noact: true, ..Default::default() }, q);
    CUR.set(Some(n.c.clone()));
    n.c.place(q, false); n.draw_now(); n.c.show(false); n.c.timer(1, SECS);
    n.c.clone()
}

impl Thumb {
    fn box_h(&self) -> f64 { self.pic.1.max(60.) }
    fn card_h(&self) -> f64 { 2. + 18. + 24. + 4. + self.box_h() + 6. + 34. }
    fn size(&self, k: f64) -> (i32, i32) { let f = |v: f64| (v * k - 0.01).ceil() as i32; (f(W + 2. * M), f(self.card_h() + 2. * M)) }
    fn act(&self, c: &Core, id: u32) {
        let i = self.img.clone(); c.close(); // önce kart kapanır, sonra eylem
        match id {
            PREVIEW | 10 => defer(move || app::open_editor(i, None)),
            11 => defer(move || app::copy_toast(&i)),
            12 => defer(move || { app::save_image(&i, false, Default::default()); }),
            13 => defer(move || app::run_ocr(i)),
            14 => defer(move || app::run_search(i)),
            15 => defer(move || app::run_ai(i, None)),
            16 => defer(move || { let (x, y) = cursor(); let (w, h) = (i.w, i.h); app::pin(i, x - w / 2, y - h / 2) }),
            _ => {}
        }
    }
    fn drag_file(&self, c: &Rc<Core>) {
        let (i, c, st) = (self.img.clone(), c.clone(), self.st.clone());
        defer(move || {
            let res = output::drag_out(c.hwnd, &i, &app::new_name(), &settings::cur().format);
            if let Err(e) = &res { toast::show("Hata: sürüklenemedi", e, vec![]); }
            if !c.alive() { return; }
            if matches!(res, Ok(true)) { c.close(); return; }
            let (x, y) = cursor(); let over = c.rect().has(x as f64, y as f64); st.set((over, false)); if !over { c.timer(1, SECS); }
        });
    }
}

impl Win for Thumb {
    fn shadow(&self, c: &Core) -> Option<Shadow> { let k = c.k.get(); let d = 4. * std::f64::consts::FRAC_1_SQRT_2 * k; Some(Shadow { q: r(M * k, M * k, W * k, self.card_h() * k), rad: 12. * k, blur: 18. * k, dx: d, dy: d, op: 0.3 }) }
    fn paint(&mut self, c: &Rc<Core>, p: &P) {
        let (t, k) = (th(), c.k.get()); p.set(k, 0., 0.); p.border(r(M, M, W, self.card_h()), 12., t.panel, t.line);
        let x = M + 10.; self.ui.begin();
        self.ui.icon(p, CLOSE, r(x, M + 10., 24., 24.), crate::icons::icon("close"), false, true, "Kapat");
        let b = ui::sn(k, r(x, M + 38., 230., self.box_h())); p.rr(b, 6., t.field);
        self.ui.hit(PREVIEW, b, "Düzenlemek için tıkla, dosya olarak sürükle", IDC_HAND);
        // Resim aygıt pikseline oturtulur
        let w = (self.pic.0 * k).round().max(1.); let h = (w * self.img.h as f64 / self.img.w as f64).round().max(1.);
        let q = r(((b.x + b.w / 2.) * k - w / 2.).round(), ((b.y + b.h / 2.) * k - h / 2.).round(), w, h);
        p.set(1., 0., 0.); p.clip_geo(&g_rr(q, 6. * k), 1.); p.img(&self.img, q, 1., None); p.pop(); p.set(k, 0., 0.);
        for (i, (ic, tip)) in ROW.iter().enumerate() { self.ui.icon(p, 10 + i as u32, r(x + 3. + 32. * i as f64, b.bottom() + 6., 32., 34.), crate::icons::icon(ic), false, true, tip); }
    }
    fn ev(&mut self, c: &Rc<Core>, e: &Ev) -> bool {
        let k = c.k.get(); let (hover, drag) = self.st.get();
        match self.ui.ev(c, e) {
            Out::Down(PREVIEW, _) => self.press = Some(self.ui.mouse),
            Out::Click(i) => { if i != PREVIEW || self.press.take().is_some() { self.act(c, i); } return true; }
            _ => {}
        }
        match e {
            Ev::Move(p) => {
                if !hover { self.st.set((true, drag)); c.kill(1); }
                if let Some(a) = self.press { if self.ui.press == PREVIEW && (*p / k - a).len() >= 6. {
                    self.press = None; self.ui.press = 0; c.release(); self.st.set((true, true)); c.kill(1); self.drag_file(c);
                } }
                if let Some(g) = self.grab { let s = c.to_screen(*p); let q = c.rect(); c.place(ir(s.0 - g.x as i32, s.1 - g.y as i32, q.w, q.h), false); }
            }
            Ev::Leave => { self.st.set((false, drag)); if !drag { c.timer(1, SECS); } }
            // Boş yerden tutulunca kart taşınır
            Ev::Down { b: 0, p, .. } => if self.ui.press == 0 && self.ui.at(*p / k) == 0 { self.grab = Some(*p); c.capture(); },
            Ev::Up { b: 0, .. } => { self.press = None; if self.grab.take().is_some() { c.release(); } }
            Ev::Timer(1) => if !hover && !drag { c.close() },
            Ev::Dpi => { let (w, h) = self.size(k); let c = c.clone(); defer(move || if c.alive() { let q = c.rect(); c.place(ir(q.x, q.y, w, h), false); c.redraw(); }); }
            Ev::Destroyed => CUR.with_borrow_mut(|x| if x.as_ref().is_some_and(|x| std::ptr::eq(&**x, &**c)) { *x = None }),
            _ => return false,
        }
        true
    }
}
