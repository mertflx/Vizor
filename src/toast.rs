//! İmlecin bulunduğu monitörün altında, odağı almayan kısa bildirim.
use crate::{geom::*, gfx::*, settings, theme::th, ui::{self, Act, Btn, Out, Ui}, win::*};
use std::{cell::RefCell, rc::Rc, time::Instant};
use windows::Win32::UI::WindowsAndMessaging::*;

pub type Buttons = Vec<(String, Act)>;

const M: f64 = 18.; // gölge payı
const TW: f64 = 387.; // en geniş yazı
const XW: f64 = 14.; // kapatma çarpısı için sağda ek pay
const CLOSE: u32 = 1000; // çarpının öğe numarası; düğmeler 1'den başlar
const FADE: f64 = 120.;

struct Toast { ui: Ui, title: Text, detail: Option<Text>, btns: Vec<(R, String, Act)>, w: f64, h: f64, top: f64, th: f64, dur: u32, hover: bool, body: bool, closing: bool, a: f64, fade: Option<(Instant, f64)> }
thread_local! { static CUR: RefCell<Option<Rc<Core>>> = const { RefCell::new(None) }; }

pub fn core() -> Option<Rc<Core>> { CUR.with_borrow(|c| c.clone()).filter(|c| c.alive()) }
/// Yakalamadan önce çağrılır; bildirim açıktıysa kapatır ve true döner.
pub fn hide() -> bool { let Some(c) = CUR.take().filter(|c| c.alive()) else { return false }; c.hide(); c.close(); true }

fn layout(title: &str, detail: &str, b: Buttons, k: f64) -> Toast {
    let title_t = text(title, Font::Ui, 13.5, 600).trim(TW, 1e4);
    let det = (!detail.is_empty()).then(|| text16(&detail.encode_utf16().collect::<Vec<_>>(), Font::Ui, 12.5, 400, Some(TW)).line_height(17.).trim(TW, 4. * 17.));
    let dur = match settings::with(|s| s.toast_seconds) { n if n > 0 => n.min(60) as u32 * 1000, _ => if det.is_some() || !b.is_empty() { 6000 } else { 2200 } };
    // WrapPanel: her düğmenin sağında 6, satırlar kendi içinde sola yaslı
    let (mut x, mut line, mut row) = (0., 0, 0f64); let mut at = vec![];
    for (t, _) in &b { let (w, h) = Ui::btn_size(t, Btn::default(), 6.); let w = w.min(TW); if x > 0. && x + w + 6. > TW + 6. { x = 0.; line += 1; } at.push((x, line, w, h)); x += w + 6.; row = row.max(x); }
    let bh = at.first().map_or(0., |a| a.3);
    let th = ui::snap(k, title_t.h);
    let content = th + det.as_ref().map_or(0., |d| 3. + d.h) + if b.is_empty() { 0. } else { 9. + bh * (line + 1) as f64 };
    let tw = title_t.w.max(det.as_ref().map_or(0., |d| d.w)).max(row - 6.);
    let w = ui::snap(k, (tw.ceil() + 73. + XW).clamp(200., 460. + XW)); let h = ui::snap(k, (content + 23.).max(54.) + 2.);
    let top = M + ui::snap(k, 1. + (h - 2. - content - 23.) / 2. + 11.);
    let by = top + content - bh * (line + 1) as f64; let bx = M + w - 17. + 6. - row;
    let btns = b.into_iter().zip(at).map(|((t, a), q)| (r(bx + q.0, by + bh * q.1 as f64, q.2, q.3), t, a)).collect();
    Toast { ui: Ui::default(), title: title_t, detail: det, btns, w, h, top, th, dur, hover: false, body: false, closing: false, a: 0., fade: None }
}

/// Ayarlardaki altı konumdan birine göre pencerenin yeri. `gap`: çalışma alanının kenarından uzaklık.
pub fn place(pos: &str, work: IR, cx: i32, cy: i32, gap: i32) -> IR {
    let x = if pos.ends_with("left") { work.x + gap } else if pos.ends_with("right") { work.right() - cx - gap } else { work.x + (work.w - cx) / 2 };
    let y = if pos.starts_with("top") { work.y + gap } else { work.bottom() - cy - gap };
    ir(x, y, cx, cy)
}

/// `detail` boş olabilir.
pub fn show(title: &str, detail: &str, b: Buttons) {
    if !settings::with(|s| s.show_toasts) && !title.starts_with("Hata") { return; }
    hide();
    let m = mon_cursor(); let k = m.k; let t = layout(title, detail, b, k);
    let (cx, cy) = (((t.w + 2. * M) * k - 0.01).ceil() as i32, ((t.h + 2. * M) * k - 0.01).ceil() as i32);
    let q = place(&settings::with(|s| s.toast_position.clone()), m.work, cx, cy, (8. * k) as i32);
    let dur = t.dur;
    let n = Wnd::new(t, Opt { title: "Vizor", style: WS_POPUP, ex: WS_EX_TOPMOST, layered: true, noact: true, ..Default::default() }, q);
    CUR.set(Some(n.c.clone()));
    n.c.place(q, false); n.c.set_alpha(0.); n.draw_now(); n.c.show(false);
    n.b.borrow_mut().fade = Some((Instant::now(), 0.));
    n.c.timer(1, dur); n.c.timer(2, 15);
}

impl Toast {
    fn fade_out(&mut self, c: &Core) { if self.closing { return; } self.closing = true; c.kill(1); self.fade = Some((Instant::now(), self.a)); c.timer(2, 15); }
    fn step(&mut self, c: &Core) {
        let Some((at, from)) = self.fade else { c.kill(2); return };
        let t = (at.elapsed().as_secs_f64() * 1000. / FADE).min(1.); let to = if self.closing { 0. } else { 1. };
        self.a = from + (to - from) * t; c.set_alpha(self.a);
        if t >= 1. { c.kill(2); self.fade = None; if self.closing { c.close(); } }
    }
}

impl Win for Toast {
    fn shadow(&self, c: &Core) -> Option<Shadow> { let k = c.k.get(); let d = 3. * std::f64::consts::FRAC_1_SQRT_2 * k; Some(Shadow { q: r(M * k, M * k, self.w * k, self.h * k), rad: 12. * k, blur: 16. * k, dx: d, dy: d, op: 0.28 }) }
    fn paint(&mut self, c: &Rc<Core>, p: &P) {
        let t = th(); p.set(c.k.get(), 0., 0.); p.border(r(M, M, self.w, self.h), 12., t.panel, t.line);
        ui::logo(p, M + 14., M + 13.);
        let x = M + 56.; p.text(&self.title, pt(x, self.top), t.text);
        if let Some(d) = &self.detail { p.text(d, pt(x, self.top + self.th + 3.), t.subtle); }
        self.ui.begin(); for (i, (q, s, _)) in self.btns.iter().enumerate() { self.ui.btn(p, i as u32 + 1, *q, s, Btn::default(), ""); }
        let q = r(M + self.w - 28., M + 6., 22., 22.); let over = self.ui.hover == CLOSE; if over { p.rr(q, 6., t.hover); }
        p.icon(crate::icons::icon("close"), pt(q.x + 3., q.y + 3.), 16., if over { t.text } else { t.subtle }); self.ui.hit(CLOSE, q, "", IDC_ARROW);
    }
    fn ev(&mut self, c: &Rc<Core>, e: &Ev) -> bool {
        if let Out::Click(i) = self.ui.ev(c, e) { if i == CLOSE { self.body = false; self.fade_out(c); return true; }let a = self.btns[i as usize - 1].2.clone(); self.body = false; c.close(); defer(move || a()); return true; }
        match e {
            Ev::Move(_) if !self.hover => { self.hover = true; c.kill(1); }
            Ev::Leave => { self.hover = false; if !self.closing { c.timer(1, self.dur); } }
            Ev::Down { b: 0, .. } => self.body = self.ui.press == 0,
            Ev::Up { b: 0, .. } => if std::mem::take(&mut self.body) { self.fade_out(c) },
            Ev::Timer(1) => self.fade_out(c),
            Ev::Timer(2) => self.step(c),
            Ev::Destroyed => CUR.with_borrow_mut(|x| if x.as_ref().is_some_and(|x| std::ptr::eq(&**x, &**c)) { *x = None }),
            _ => return false,
        }
        true
    }
}
