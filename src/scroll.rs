//! Alanı kaydırarak yakalar. Otomatik modda fare tekerleği gönderir; Esc/Enter ya da çubuk bitirir.
use crate::{geom::*, gfx::*, settings, stitch::Stitcher, toast, ui::*, win::*};
use std::{cell::Cell, rc::Rc};
use windows::Win32::UI::WindowsAndMessaging::*;

struct Bar { ui: Ui, auto: bool, stop: Rc<Cell<bool>> }
impl Win for Bar {
    fn paint(&mut self, c: &Rc<Core>, p: &P) { let k = c.k.get(); p.set(k, 0., 0.); self.ui.begin(); let (w, h) = c.size.get(); self.ui.btn(p, 1, r(0., 0., w as f64 / k, h as f64 / k), if self.auto { "Durdur (Esc)" } else { "Bitir (Enter)" }, Btn { accent: true, ..Default::default() }, ""); }
    fn ev(&mut self, c: &Rc<Core>, e: &Ev) -> bool { if let Out::Click(1) = self.ui.ev(c, e) { self.stop.set(true); } false }
}
fn bar(q: IR, auto: bool, stop: Rc<Cell<bool>>) -> Rc<Core> {
    let m = mon_at((q.x + q.w / 2) as f64, (q.y + q.h / 2) as f64); let (cx, cy) = ((130. * m.k) as i32, (34. * m.k) as i32); let mut x = (q.x + (q.w - cx) / 2).clamp(m.work.x, m.work.right() - cx); let mut y = q.bottom() + 10; if y + cy > m.work.bottom() { y = q.y - cy - 10; }
    if y < m.work.y { y = m.work.y; x = q.right() + 10; if x + cx > m.work.right() { x = q.x - cx - 10; } } // seçimin dışında yer yoksa ekran dışına düşer; Esc/Enter yine çalışır
    let w = Wnd::new(Bar { ui: Ui::default(), auto, stop }, Opt { style: WS_POPUP, ex: WS_EX_TOPMOST, layered: true, noact: true, ..Default::default() }, ir(x, y, cx, cy)); w.c.place(ir(x, y, cx, cy), false); w.draw_now(); w.c.show(false); w.c.clone()
}
pub fn run(q: IR, auto: bool, stop: Rc<Cell<bool>>) -> Option<Img> {
    let b = bar(q, auto, stop.clone()); let r = capture(q, auto, stop); crate::hdr::release(); b.close(); r
}
fn capture(q: IR, auto: bool, stop: Rc<Cell<bool>>) -> Option<Img> {
    if !sleep(180) { return None; } let old = cursor(); if auto { set_cursor(q.x + q.w / 2, q.y + q.h / 2); } let mut st = Stitcher::new(grab(q)); let mut still = 0; let max = settings::with(|s| s.max_scroll_height); let done = || stop.get() || key_async(0x1B) || key_async(0x0D);
    while !done() && st.height() < max {
        let f = if auto { wheel(if q.h < 400 { -120 } else { -240 }); let mut last: Option<Img> = None; for _ in 0..12 { if !sleep(70) { return None; } let g = grab(q); let same = last.as_ref().is_some_and(|l| l.px == g.px); last = Some(g); if same { break; } } last.unwrap() } else { if !sleep(60) { return None; } grab(q) };
        let n = st.add(f); if auto { if n <= 0 { still += 1; if still >= 3 { break; } } else { still = 0; } }
    }
    if auto { set_cursor(old.0, old.1); } if st.lost_match && !auto { toast::show("Bazı kareler eşleşmedi", "Daha yavaş kaydırınca sonuç daha temiz olur.", vec![]); } Some(st.result(max))
}
