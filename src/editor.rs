//! Düzenleyici penceresi: araç çubuğu, özellik paneli, arka plan paneli, menüler ve kısayollar.
use crate::{ai, app, canvas::*, doc::*, geom::*, gfx::*, icons, output, pixels, popups, settings, theme::th, toast, ui::*, win::*};
use std::{cell::RefCell, rc::Rc};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const TOOLS: [(Kind, &str, char); 15] = [(Kind::Select, "Seç / kırp", 'V'), (Kind::Arrow, "Ok", 'A'), (Kind::Text, "Metin", 'T'), (Kind::Ruler, "Cetvel", 'U'), (Kind::Rect, "Dikdörtgen", 'R'), (Kind::Backdrop, "Arka plan", 'G'),
    (Kind::Pen, "Serbest çizim", 'F'), (Kind::Magnifier, "Büyüteç", 'M'), (Kind::Blur, "Bulanıklaştır / sil", 'B'), (Kind::Highlight, "Vurgulayıcı", 'H'), (Kind::Spotlight, "Sahne ışığı", 'S'), (Kind::Counter, "Sayaç", 'C'), (Kind::Oval, "Elips", 'O'), (Kind::Line, "Çizgi", 'L'), (Kind::Cut, "Aradan kes", 'K')];
const MIXES: [(u32, u32); 12] = [(0xD9F26B, 0x8FCF63), (0xF7B267, 0xF25C54), (0xC9E4DE, 0xF7E9D7), (0x35477D, 0xC06C84), (0x0F2027, 0x2C7873), (0xFDE2E4, 0xBEE1E6), (0x7F5AF0, 0x2CB67D), (0x2B2D42, 0x8D99AE), (0xFFD166, 0xEF7B45), (0x84A98C, 0x354F52), (0xE9ECEF, 0xCED4DA), (0xFFFFFF, 0xFFFFFF)];
fn hx(v: u32) -> Col { rgb((v >> 16) as u8, (v >> 8) as u8, v as u8) }
pub const BAR: f64 = 54.;
// Öğe kimlikleri
const LEFT: Id = 100; const SEL: Id = 120; const CAP: Id = 140; const COLOR: Id = 150; const SIZE: Id = 151; const ZOOM: Id = 152; const MORE: Id = 153; const TOOL: Id = 160; const SWATCH: Id = 200; const SLIDE: Id = 201; const DEL: Id = 202; const REDACT: Id = 203; const STYLE: Id = 210; const PANEL: Id = 220; const BSLIDE: Id = 230; const MIX: Id = 240; const BCOLOR: Id = 260; const BOK: Id = 261; const BRM: Id = 262; const OPAC: Id = 263;

pub struct Editor { pub cv: Canvas, pub ui: Ui, pub back: bool, dot: Option<Col>, vis: usize, bar_only: bool, full: bool, drag: Option<Pt> }
pub type EdWnd = Rc<Wnd<Editor>>;
thread_local! { static ED: RefCell<Option<EdWnd>> = const { RefCell::new(None) }; static CLIP: RefCell<Option<Ann>> = const { RefCell::new(None) }; }
pub fn clip_get() -> Option<Ann> { CLIP.with_borrow(|c| c.clone()) } pub fn clip_set(a: Option<Ann>) { CLIP.set(a) }
pub fn get() -> Option<EdWnd> { ED.with_borrow(|e| e.clone()).filter(|e| e.c.alive()) }
pub fn create() -> EdWnd {
    if let Some(e) = get() { return e; } let m = mon_cursor(); let w = Wnd::new(Editor { cv: Canvas::new(), ui: Ui::default(), back: false, dot: None, vis: 14, bar_only: false, full: false, drag: None }, Opt { title: "Vizör", style: WS_OVERLAPPEDWINDOW, frameless: true, drop: true, ..Default::default() }, ir(m.work.x + 60, m.work.y + 60, (1080. * m.k) as i32, (560. * m.k) as i32));
    dark_title(w.c.hwnd, th().dark); w.b.borrow_mut().layout(&w.c); ED.set(Some(w.clone())); w
}
/// Düzenleyici üzerinde iş yapar ve onu yeniler. Olay işleyicisi içinden çağrılmaz (menü ve açılır kutu eylemleri `defer` ile gelir).
pub fn with<T>(f: impl FnOnce(&mut Editor, &Rc<Core>) -> T) -> Option<T> { let w = get()?; let r = { let mut b = w.b.borrow_mut(); let r = f(&mut b, &w.c); b.cv.notify(); b.full = true; r }; w.c.redraw(); Some(r) }

fn styles(k: Kind) -> &'static [&'static str] { match k { Kind::Arrow => &["El çizimi", "Dolu", "İnce", "Çift uçlu"], Kind::Rect | Kind::Oval => &["El çizimi", "Çerçeve", "Yarı saydam", "Dolu"], Kind::Text => &["Düz", "Etiket", "El yazısı"], Kind::Blur => &["Piksel", "Bulanık", "Yalnız metin", "Sil"], Kind::Line => &["Düz", "Kesik", "Noktalı"], Kind::Counter => &["Dolu", "Açık"], Kind::Cut => &["İzsiz", "Kesik çizgili"], Kind::Highlight => &["Düz uç", "Yuvarlak"], Kind::Spotlight => &["Kutu", "Elips"], Kind::Magnifier => &["2×", "4×", "Kare 2×"], _ => &[] } }
const LBTN: [(&str, &str); 7] = [("copy", "Kopyala (Ctrl+Shift+C)"), ("save", "Kaydet (Ctrl+S)"), ("pin", "Ekrana sabitle (Ctrl+P)"), ("search", "Görsel ara (Ctrl+F)"), ("ai", "Yapay zekaya sor (Ctrl+J)"), ("ocr", "Metni tanı (Ctrl+O)"), ("drag", "Dosya olarak sürükle")];
const SBTN: [(&str, &str); 9] = [("fit", "İçeriğe oturt (A)"), ("pad", "20 px boşluk ekle"), ("ocr", "Metni tanı (Ctrl+O)"), ("search", "Bu alanı görsel ara (Ctrl+F)"), ("ai", "Bu alanı yapay zekaya sor (Ctrl+J)"), ("Blur", "Bulanıklaştır (B)"), ("erase", "Sil (Delete)"), ("copy", "Alanı kopyala (Ctrl+C)"), ("close", "Seçimi kaldır (Esc)")];
const CBTN: [(&str, &str); 4] = [("gear", "Menü"), ("min", "Küçült"), ("max", "Ekranı kapla"), ("close", "Kapat (Esc)")];
const AUTO: &str = "Kişisel bilgileri bul";
const BACK: [(&str, f64); 6] = [("Boşluk", 300.), ("İç boşluk", 80.), ("Gölge", 14.), ("Dış köşe", 80.), ("İç köşe", 60.), ("Açı", 360.)];
fn back_val(b: &mut Backdrop, i: usize) -> &mut f64 { match i { 0 => &mut b.padding, 1 => &mut b.inset, 2 => &mut b.shadow, 3 => &mut b.outer, 4 => &mut b.inner, _ => &mut b.angle } }

impl Editor {
    fn layout(&mut self, c: &Core) { let (w, h) = c.size.get(); let k = c.k.get(); let b = (BAR * k).round(); self.cv.resize(w as f64, (h as f64 - b).max(1.), k); }
    pub fn canvas_y(c: &Core) -> f64 { (BAR * c.k.get()).round() }
    fn doc(&self) -> Option<DocRef> { self.cv.doc.clone() }
    pub fn load(&mut self, d: DocRef) { self.back = false; self.cv.load(d); }
    fn sep(p: &P, k: f64, x: f64, y: f64) { p.rect(r(snap(k, x), snap(k, y), snap(k, 1.).max(1. / k), 22.), th().line); }

    fn bar(&mut self, c: &Core, p: &P, w: f64) {
        let t = th(); let k = c.k.get(); let u = |v| snap(k, v); let ib = u(34.); p.rect(r(0., 0., w, BAR), t.bg); p.rect(r(0., snap(k, BAR) - u(1.), w, u(1.)), t.line); let y = snap(k, 9.5); let has = self.cv.doc.is_some();
        let lx = u(10.) + u(2.) + u(30.) + u(8.); logo(p, u(10.) + u(2.), snap(k, 11.5)); for (i, (ic, tip)) in LBTN.iter().enumerate() { self.ui.icon(p, LEFT + i as u32, r(lx + ib * i as f64, y, ib, ib), icons::icon(ic), false, true, tip); } let lx = lx + LBTN.len() as f64 * ib + u(5.); Self::sep(p, k, lx, 15.5);
        let max = c.maximized(); let cx = w - u(6.) - 4. * ib; for (i, (ic, tip)) in CBTN.iter().enumerate() { self.ui.icon(p, CAP + i as u32, r(cx + ib * i as f64, y, ib, ib), icons::icon(ic), false, true, if i == 2 && max { "Önceki boyut" } else { tip }); }
        // Bilgi kutuları sağdan sola
        if self.dot.is_none() || self.cv.color_at().a > 0 { let q = self.cv.color_at(); if q.a > 0 { self.dot = Some(q); } }
        let hex = self.dot.map_or(String::new(), |q| pixels::format_color(q, &settings::with(|s| s.color_format.clone()))); let size = self.doc().map_or(String::new(), |d| { let o = d.borrow().outer(); format!("{:.0}×{:.0} px", o.w, o.h) }); let zoom = if has { format!("%{:.0}", self.cv.zoom * 100.) } else { String::new() };
        let gap = 2. * u(5.) + u(1.); let up = |v: f64| (v * k - 0.01).ceil() / k; let mut x = cx - (u(12.) - u(6.)) - gap; let mut two = |ui: &mut Ui, id: Id, a: &str, sub: &str, min: f64, extra: f64, tip: &str| {
            let (a, s) = (text(a, Font::Ui, 12.5, 600), text(sub, Font::Ui, 11., 400)); let tw = up(a.w.max(s.w)).max(u(min)); let bw = tw + 2. * u(4.) + extra; x -= bw; let h = a.h + s.h; let y = (BAR - 1. - h) / 2.; p.text(&a, pt(snap(k, x + 4. + extra), snap(k, y)), t.text); p.text(&s, pt(snap(k, x + 4. + extra), snap(k, y + a.h)), t.subtle);
            ui.hit(id, r(x, y - 4., bw, h + 8.), tip, IDC_HAND); Self::sep(p, k, x + bw + u(5.), 15.5); let at = x; x -= gap; at
        };
        two(&mut self.ui, ZOOM, &zoom, "Yakınlık", 46., 0., "Yakınlaştırma"); two(&mut self.ui, SIZE, &size, "Boyut", 78., 0., "Yeniden boyutlandır"); let ix = two(&mut self.ui, COLOR, &hex, "Tab: kopyala", 74., u(4.) + u(22.) + u(8.), "Renk biçimini seç");
        let o = pt(ix + 4. + 4. + 11., (BAR - 1.) / 2.); if let Some(q) = self.dot { p.el(o, 10.5, 10.5, q); } p.s_el(o, 10.5, 10.5, t.line, 1.);
        // Orta bölüm: araçlar ya da seçim eylemleri. Dar pencerede sondaki araçlar "diğer" menüsüne geçer.
        let (x0, x1) = (lx + u(1.) + u(5.) + u(12.), ix - u(6.)); let st = ib + 2. * u(1.); self.vis = (((x1 - x0 - st) / st).max(0.) as usize).min(TOOLS.len());
        if self.cv.marquee.is_some() {
            let b = Btn { accent: true, ..Default::default() }; let (bw, bh) = Ui::btn_k(k, "Kırp", b, 6.); self.ui.btn(p, SEL, r(x0, y, bw, ib.max(bh)), "Kırp", b, "Kırp (Enter)"); let sx = x0 + bw + u(8.); let sw = ((x1 + 6. - sx) / SBTN.len() as f64).floor().max(u(28.)).min(ib); for (i, (ic, tip)) in SBTN.iter().enumerate() { let q = r(sx + sw * i as f64, y, sw, ib); if q.right() <= x1 + 6.5 { self.ui.icon(p, SEL + 1 + i as u32, q, icons::icon(ic), false, true, tip); } }
        } else {
            for (i, (kd, l, key)) in TOOLS.iter().enumerate().take(self.vis) { let on = if *kd == Kind::Backdrop { self.back } else { *kd == self.cv.tool && !self.back }; self.ui.icon(p, TOOL + i as u32, r(x0 + u(1.) + st * i as f64, y, ib, ib), icons::icon(&kd.name()), on, true, &format!("{l} ({key})")); }
            self.ui.icon(p, MORE, r(x0 + st * self.vis as f64, y, ib, ib), icons::icon("more"), false, true, "Diğer araçlar");
        }
    }
    /// Özellik panelinin konusu: seçili nesne ya da etkin araç.
    fn subject(&self) -> (Kind, Option<Ann>) { let a = self.cv.current(); (a.as_ref().map_or(self.cv.tool, |a| a.kind), a) }
    fn props(&mut self, c: &Core, p: &P, w: f64) {
        let (kind, a) = self.subject(); if matches!(kind, Kind::Select | Kind::Backdrop) || self.back || self.cv.doc.is_none() { return; } let t = th(); let k = c.k.get(); let lbl = text("Saydamlık", Font::Ui, 12.5, 400);
        let st = settings::style_for(&kind.name()); let image = kind == Kind::Image; let cur = a.as_ref().map_or(st.style, |a| a.style); let b = Btn { pad: 9., size: 12., ..Default::default() }; let names = styles(kind); let ws: Vec<f64> = names.iter().map(|n| Ui::btn_k(k, n, b, 4.).0).collect(); let bh = Ui::btn_k(k, "A", b, 4.).1; let u = |v| snap(k, v); let (sw_w, sl_w, lb_w, del_w) = (u(4.) + u(22.) + u(10.), u(110.) + u(8.), lbl.w + 12., 2. * u(5.) + u(1.) + u(34.));
        let slider = image || !(kind == Kind::Blur && cur >= 2 || kind == Kind::Cut); let sw = !image && kind != Kind::Blur && (kind != Kind::Cut || cur == 1); let auto = kind == Kind::Blur && a.is_none(); let au_w = if auto { Ui::btn_k(k, AUTO, b, 4.).0 + 2. * u(5.) + u(1.) } else { 0. }; let del = a.is_some() && !image; let iw = if image { lb_w } else { 0. } + if sw { sw_w } else { 0. } + if slider { sl_w } else { 0. } + ws.iter().map(|w| w + u(3.)).sum::<f64>() + if del { del_w } else { 0. } + au_w;
        let ih = if del { u(34.) } else if image { u(22.) } else { bh.max(u(22.)) }; let pw = iw + 2. * (u(8.) + u(1.)); let q = sn(k, r(w - (10. * k).ceil() / k - pw, BAR + 10., pw, ih + 2. * (u(5.) + u(1.)))); self.ui.hit(PANEL, q, "", IDC_ARROW); p.border(q, 10., t.panel, t.line); let mut x = q.x + u(8.) + u(1.); let cy = q.y + q.h / 2.;
        if image { p.text(&lbl, pt(x + 4., cy - lbl.h / 2.), t.text); x += lb_w; self.ui.slider(p, OPAC, r(x, cy - 11., 110., 22.), 0.1, 1., a.as_ref().unwrap().opacity); return; }
        if sw { self.ui.swatch(p, SWATCH, sn(k, r(x + 4., cy - 11., 22., 22.)), a.as_ref().map_or_else(|| color_of(&st), |a| a.color), ""); x += sw_w; }
        if slider { self.ui.slider(p, SLIDE, r(x, cy - 11., 110., 22.), 1., 14., a.as_ref().map_or(st.size, |a| a.size).min(14.)); x += sl_w; }
        for (i, n) in names.iter().enumerate() { x += u(3.); self.ui.btn(p, STYLE + i as u32, r(x, cy - ih / 2., ws[i], ih), n, Btn { checked: cur == i as i32, ..b }, ""); x += ws[i]; }
        if auto { Self::sep(p, k, x + u(5.), cy - 11.); self.ui.btn(p, REDACT, r(x + 2. * u(5.) + u(1.), cy - ih / 2., au_w - 2. * u(5.) - u(1.), ih), AUTO, b, "E-posta, telefon, IP, kart ve parolaları bulup siler (Ctrl+Shift+B)"); }
        if del { Self::sep(p, k, x + u(5.), cy - 11.); self.ui.icon(p, DEL, sn(k, r(x + del_w - u(34.), cy - ih / 2., u(34.), u(34.))), icons::icon("erase"), false, true, "Sil (Delete)"); }
    }
    fn backdrop(&mut self, c: &Core, p: &P, w: f64) {
        let Some(mut b) = self.doc().and_then(|d| d.borrow().back.clone()) else { return }; let t = th(); let k = c.k.get(); let u = |v| snap(k, v); let (row, cell, pad) = (u(22.) + u(6.), u(34.) + 2. * u(3.), u(16.) + u(1.)); let (w1, bh) = Ui::btn_k(k, "Tamam", Btn { accent: true, ..Default::default() }, 6.); let bh = bh.max(u(34.)); let q = r(w - (10. * k).ceil() / k - u(292.), BAR + u(10.), u(292.), 2. * pad + 6. * row + u(6.) + 2. * cell + u(10.) + bh); self.ui.hit(PANEL, q, "", IDC_ARROW); p.border(q, 12., t.panel, t.line); let (x, mut y) = (q.x + pad, q.y + pad);
        for (i, (n, max)) in BACK.iter().enumerate() { let l = text(n, Font::Ui, 12.5, 400); p.text(&l, pt(x + 4., y + (22. - l.h) / 2.), t.text); self.ui.slider(p, BSLIDE + i as u32, r(x + 109., y, 140., 22.), 0., *max, *back_val(&mut b, i)); y += row; } y += u(6.);
        for (i, (a, z)) in MIXES.iter().enumerate() { let g = sn(k, r(x + u(3.) + cell * (i % 6) as f64, y + u(3.) + cell * (i / 6) as f64, u(34.), u(34.))); let an = 60f64.to_radians(); p.grad(g, 6., hx(*a), hx(*z), pt(0., 0.), pt(an.cos(), an.sin())); p.edge(g, 6., t.line); self.ui.hit(MIX + i as u32, g, "", IDC_HAND); } y += 2. * cell + u(10.);
        self.ui.icon(p, BCOLOR, r(x, y, u(34.), u(34.)), icons::icon("Pen"), false, true, "Özel tek renk"); let (ok, rm) = (Btn { accent: true, ..Default::default() }, Btn::default()); let w2 = Ui::btn_k(k, "Kaldır", rm, 6.).0; let rx = q.right() - pad; self.ui.btn(p, BOK, r(rx - w1, y, w1, bh), "Tamam", ok, ""); self.ui.btn(p, BRM, r(rx - w1 - u(6.) - w2, y, w2, bh), "Kaldır", rm, "");
    }

    // ---- Eylemler ----
    pub fn pick(&mut self, k: Kind) { if self.cv.doc.is_none() { return; } if k == Kind::Backdrop { self.toggle_back(); } else { self.back = false; self.cv.set_tool(k); } }
    pub fn toggle_back(&mut self) {
        if std::mem::take(&mut self.back) { return; } let Some(d) = self.doc() else { return }; self.cv.end_text(true); let new = d.borrow().back.is_none(); if new { let mut d = d.borrow_mut(); d.checkpoint(None); d.back = Some(Backdrop::default()); } if new { self.cv.fit(); } self.cv.set_mq(None); self.back = true;
    }
    fn set_back(&mut self, a: Col, b: Col) { if let Some(d) = self.doc() { let mut d = d.borrow_mut(); if d.back.is_some() { d.checkpoint(None); let k = d.back.as_mut().unwrap(); k.a = a; k.b = b; } } }
    /// Değişikliği seçili nesneye ve aracın varsayılanına uygular.
    fn apply(&mut self, item: impl Fn(&mut Ann), def: impl FnOnce(&mut settings::ToolStyle), tag: Option<&str>) {
        let kind = self.subject().0; if let Some(a) = self.cv.edited() { item(a); } else if let (Some(d), Some(s)) = (self.doc(), self.cv.selected) { let mut d = d.borrow_mut(); d.checkpoint(tag); if let Some(a) = d.get_mut(s) { item(a); } } settings::with(|s| def(s.style_for(&kind.name()))); if tag.is_none() { settings::save(); }
    }
    fn undo(&mut self) { self.cv.end_text(true); if let Some(d) = self.doc() { let mut d = d.borrow_mut(); d.undo(); if d.back.is_none() { self.back = false; } } self.cv.selected = None; self.cv.set_mq(None); }
    fn redo(&mut self) { self.cv.end_text(true); if let Some(d) = self.doc() { let mut d = d.borrow_mut(); d.redo(); if d.back.is_none() { self.back = false; } } self.cv.selected = None; self.cv.set_mq(None); }
    fn rotate(&mut self, cw: bool) { self.cv.end_text(true); if let Some(d) = self.doc() { d.borrow_mut().rotate(cw); self.cv.set_mq(None); self.cv.fit(); } }
    fn raster(&mut self) { self.cv.end_text(true); if let Some(d) = self.doc() { d.borrow_mut().rasterize(); self.back = false; self.cv.fit(); } }
    fn zoom_sel(&mut self) { if let Some(m) = self.cv.marquee { self.cv.zoom_rect(m); } }
    fn copy_color(&mut self, c: Col) { let t = self.cv.copy_color(c); toast::show(&format!("{t} kopyalandı"), "", vec![]); }
    /// Çıktıyı alıp işi olay işleyicisinin dışında yapar (kutu açan ya da süren işler için).
    fn emit(&mut self, c: &Rc<Core>, f: impl FnOnce(Img, &Rc<Core>) + 'static) { if let Some(i) = self.cv.output() { let c = c.clone(); defer(move || f(i, &c)); } }
    fn copy(&mut self, c: &Rc<Core>, close: bool) {
        let part = self.cv.marquee.is_some(); self.emit(c, move |i, _| { if !output::copy_image(&i) { toast::show("Hata: pano meşgul", "Tekrar dene.", vec![]); return; } toast::show(if part { "Seçim kopyalandı" } else { "Kopyalandı" }, "", vec![]); if close && !part { app::after_export(); } });
    }
    fn save(&mut self, c: &Rc<Core>, ask: bool) { self.emit(c, move |i, c| if app::save_image(&i, ask, c.hwnd) { app::after_export(); }); }
    fn pin(&mut self, c: &Rc<Core>) { self.emit(c, |i, _| { let m = mon_cursor(); app::pin(i.clone(), m.work.x + (m.work.w - i.w.min(m.work.w)) / 2, m.work.y + (m.work.h - i.h.min(m.work.h)) / 2); app::after_export(); }); }
    fn search(&mut self, c: &Rc<Core>) { self.emit(c, |i, _| app::run_search(i)); }
    fn ai(&mut self, c: &Rc<Core>) { self.emit(c, |i, _| app::run_ai(i, None)); }
    fn ai_to(&mut self, c: &Rc<Core>, id: &'static str) { self.emit(c, move |i, _| app::run_ai(i, Some(id))); }
    fn ocr(&mut self, c: &Rc<Core>) { self.emit(c, |i, _| app::run_ocr(i)); }
    /// Kişisel bilgileri OCR ile bulup siler. Seçim varsa yalnız içinde arar; hepsi tek geri alma adımıdır.
    fn redact(&mut self) {
        self.cv.end_text(true); let Some(doc) = self.doc() else { return }; let (img, o, rev) = { let d = doc.borrow(); let q = self.cv.marquee.and_then(|m| m.intersect(d.canvas())).unwrap_or_else(|| d.canvas()).ir(); if q.w < 1 || q.h < 1 { return; } let mut t = d.clone(); t.back = None; (crate::render::export(&t, Some(q.rf())), q, d.raster.id) };
        toast::show("Kişisel bilgiler aranıyor…", "", vec![]); let lang = settings::with(|s| s.ocr_language.clone());
        bg(move || crate::redact::search(&img, &lang), move |v| { let v = match v { Ok(v) => v, Err(e) => return toast::show("Hata: metin tanınamadı", &e, vec![("Ayarlar".into(), Rc::new(crate::prefs::open))]) };
            if doc.borrow().raster.id != rev { return toast::show("Görüntü değişti", "Kişisel bilgileri yeniden arat.", vec![]); } if v.is_empty() { return toast::show("Kişisel bilgi bulunamadı", "Otomatik arama her şeyi yakalayamaz; paylaşmadan önce göz at.", vec![]); }
            { let mut d = doc.borrow_mut(); d.checkpoint(None); let all = d.canvas(); for (q, _) in &v { let Some(q) = q.offset(o.x as f64, o.y as f64).intersect(all) else { continue }; // resim katmanı gizlemenin üstünde çizilir: orada dolu kutu kullanılır
                let over = d.items.iter().any(|a| a.kind == Kind::Image && a.rect().intersect(q).is_some()); let mut a = Ann::new(if over { Kind::Rect } else { Kind::Blur }); a.style = 3; a.size = 2.; a.color = rgb(0, 0, 0); a.p = vec![q.tl(), q.br()]; d.items.push(a); } }
            with(|_, _| ()); toast::show(&format!("{} bilgi silindi", v.len()), &format!("{}. Paylaşmadan önce göz at.", crate::redact::summary(&v)), vec![]);
        });
    }
    fn print(&mut self, c: &Rc<Core>) { self.emit(c, |i, c| if let Err(e) = output::print(c.hwnd, &i) { toast::show("Hata: yazdırılamadı", &e, vec![]); }); }
    fn paste(&mut self) { if let Some(i) = output::read_clipboard() { if self.cv.doc.is_none() { defer(move || app::open_editor(i, None)); } else { self.cv.add_image(i, false); } } else if let Some(a) = clip_get() { self.cv.end_text(true); let mut a = a.dup(); self.cv.paste_ann(a.clone()); a.shift(pt(16., 16.)); clip_set(Some(a)); } }

    // ---- Menüler ----
    fn at(&self, c: &Core, id: Id) -> IR { let k = c.k.get(); let q = self.ui.rect_of(id).unwrap_or_default(); let (x, y) = c.to_screen(pt(q.x * k, q.y * k)); ir(x, y, (q.w * k) as i32, (q.h * k) as i32) }
    fn menu(&self, c: &Core, id: Id, v: Vec<Mi>) { let q = self.at(c, id); let h = c.hwnd; defer(move || { menu(v, q, Some(h)); }); }
    fn more_menu(&self, c: &Core) {
        let mut v = vec![mi("Yakalama ekle", "addcap", "Ctrl+A", || app::run("add")), mi("Görsel yapıştır", "paste", "Ctrl+V", || { with(|e, _| e.paste()); }), mi("Yapay zekada aç", "ai", "", || ()).sub(ai::SERVICES.iter().map(|&(id, n, _)| mi(n, "", "", move || { with(|e, c| e.ai_to(c, id)); })).collect()).on(self.cv.doc.is_some())]; if self.vis < TOOLS.len() { v.push(sep()); }
        for (k, l, key) in &TOOLS[self.vis..] { let k = *k; v.push(mi(l, icon_name(k), &key.to_string(), move || { with(|e, _| e.pick(k)); })); } self.menu(c, MORE, v);
    }
    fn main_menu(&self, c: &Core) {
        let d = self.doc(); let on = d.is_some(); let (u, rd, cr) = d.map_or((false, false, false), |d| { let d = d.borrow(); (d.can_undo(), d.can_redo(), d.crop != d.full()) });
        self.menu(c, CAP, vec![mi("Geri al", "undo", "Ctrl+Z", || { with(|e, _| e.undo()); }).on(u), mi("Yinele", "redo", "Ctrl+Shift+Z", || { with(|e, _| e.redo()); }).on(rd), mi("Kırpmayı sıfırla", "crop", "", || { with(|e, _| if let Some(d) = e.doc() { { let mut d = d.borrow_mut(); let f = d.full(); d.set_crop(f); } e.cv.fit(); }); }).on(cr), sep(),
            mi("Sağa döndür", "", "Ctrl+R", || { with(|e, _| e.rotate(true)); }).on(on), mi("Sola döndür", "", "Ctrl+Shift+L", || { with(|e, _| e.rotate(false)); }).on(on), mi("Kişisel bilgileri bul ve sil", "erase", "Ctrl+Shift+B", || { with(|e, _| e.redact()); }).on(on), mi("Tek görüntüde birleştir", "", "Ctrl+Shift+R", || { with(|e, _| e.raster()); }).on(on), sep(),
            mi("Önceki görüntü", "", "Alt+Sol", || app::history(-1)), mi("Sonraki görüntü", "", "Alt+Sağ", || app::history(1)), mi("Geçmiş…", "history", "Ctrl+H", crate::library::open), mi("Dosya aç…", "", "Ctrl+Shift+O", app::open_dialog), mi("Farklı kaydet…", "save", "Ctrl+Shift+S", || { with(|e, c| e.save(c, true)); }).on(on), mi("Yazdır…", "", "Ctrl+Shift+P", || { with(|e, c| e.print(c)); }).on(on), sep(), mi("Ayarlar", "gear", "Ctrl+,", crate::prefs::open)]);
    }
    fn color_menu(&self, c: &Core) { let cur = settings::cur().color_format; self.menu(c, COLOR, [("hex", "HEX (#RRGGBB)"), ("hexplain", "HEX (# olmadan)"), ("rgb", "RGB"), ("hsl", "HSL"), ("oklch", "OKLCH")].map(|(id, n)| mi(n, "", "", move || { settings::with(|s| s.color_format = id.into()); settings::save(); with(|_, _| ()); }).check(cur == id)).into()); }
    fn zoom_menu(&self, c: &Core) { self.menu(c, ZOOM, vec![mi("Sığdır", "", "Ctrl+1", || { with(|e, _| e.cv.fit()); }), mi("%100", "", "Ctrl+0", || { with(|e, _| e.cv.actual()); }), mi("Seçime yakınlaş", "", "Ctrl+2", || { with(|e, _| e.zoom_sel()); }).on(self.cv.marquee.is_some()), mi("Yakınlaştır", "", "Ctrl++", || { with(|e, _| e.cv.zoom_at(1.5, None)); }), mi("Uzaklaştır", "", "Ctrl+-", || { with(|e, _| e.cv.zoom_at(1. / 1.5, None)); })]); }
    fn palette(&self, c: &Core, id: Id, set: impl Fn(Col) + 'static) { let q = self.at(c, id); let h = c.hwnd; defer(move || popups::palette(q, h, Rc::new(set))); }
    fn resize_box(&self, c: &Core) { let Some(d) = self.doc() else { return }; let o = d.borrow().crop; let q = self.at(c, SIZE); let h = c.hwnd; defer(move || popups::resize(q, h, o.w, o.h, Rc::new(|f| { with(|e, _| { e.cv.end_text(true); if let Some(d) = e.doc() { d.borrow_mut().resize(f); e.cv.set_mq(None); e.cv.fit(); } }); }))); }

    fn click(&mut self, c: &Rc<Core>, id: Id) {
        match id {
            100 => self.copy(c, true), 101 => self.save(c, false), 102 => self.pin(c), 103 => self.search(c), 104 => self.ai(c), 105 => self.ocr(c), CAP => self.main_menu(c), 142 => { let h = c.hwnd; let m = c.maximized(); defer(move || unsafe { let _ = ShowWindow(h, if m { SW_RESTORE } else { SW_MAXIMIZE }); }); } 141 => { let h = c.hwnd; defer(move || unsafe { let _ = ShowWindow(h, SW_MINIMIZE); }); } 143 => self.hide(c),
            COLOR => self.color_menu(c), SIZE => self.resize_box(c), ZOOM => self.zoom_menu(c), MORE => self.more_menu(c), SEL => self.cv.crop(), 121 => self.cv.adjust(), 122 => self.cv.pad(20.), 123 => self.ocr(c), 124 => self.search(c), 125 => self.ai(c), 126 => self.cv.erase(settings::style_for("Blur").style), 127 => self.cv.erase(3), 128 => self.copy(c, false), 129 => self.cv.set_mq(None),
            160..=174 => self.pick(TOOLS[(id - TOOL) as usize].0), SWATCH => self.palette(c, SWATCH, |q| { with(|e, _| e.apply(|a| a.color = q, |s| s.color = q.argb_hex(), None)); }), DEL => self.cv.delete(), REDACT => self.redact(),
            210..=219 => { let n = (id - STYLE) as i32; self.apply(|a| a.style = n, |s| s.style = n, None); } 240..=251 => { let (a, b) = MIXES[(id - MIX) as usize]; self.set_back(hx(a), hx(b)); } BCOLOR => self.palette(c, BCOLOR, |q| { with(|e, _| e.set_back(q, q)); }), BOK => self.back = false,
            BRM => { if let Some(d) = self.doc() { { let mut d = d.borrow_mut(); d.checkpoint(None); d.back = None; } self.back = false; self.cv.fit(); } } _ => {}
        }
    }
    fn slide(&mut self, id: Id, v: f64) {
        match id {
            SLIDE => self.apply(|a| a.size = v, |s| s.size = v, Some("size")), OPAC => if let (Some(d), Some(s)) = (self.doc(), self.cv.selected) { let mut d = d.borrow_mut(); d.checkpoint(Some("op")); if let Some(a) = d.get_mut(s) { a.opacity = v; } },
            230..=235 => { let i = (id - BSLIDE) as usize; if let Some(d) = self.doc() { { let mut d = d.borrow_mut(); if d.back.is_none() { return; } d.checkpoint(Some(&format!("back{i}"))); *back_val(d.back.as_mut().unwrap(), i) = if i == 1 { v.round_ties_even() } else { v }; } self.cv.fit(); } } _ => {}
        }
    }
    pub fn hide(&mut self, c: &Rc<Core>) { self.cv.end_text(true); let c = c.clone(); defer(move || c.hide()); }

    fn keys(&mut self, c: &Rc<Core>, vk: u16) -> bool {
        if self.cv.text_key(vk) { return true; } if self.cv.editing() { return !(alt() && vk == 0x73); } let (ct, s, al) = (ctrl(), shift(), alt());
        if al { match vk { 0x25 => defer(|| app::history(-1)), 0x27 => defer(|| app::history(1)), _ => return false } return true; }
        if ct { match vk {
            0x43 => { if let (false, Some(a)) = (s, self.cv.current()) { clip_set(Some(a)); output::clear_clipboard(); } else { let full = s || self.cv.marquee.is_none(); self.copy(c, full) } } 0x53 => self.save(c, s), 0x50 => if s { self.print(c) } else { self.pin(c) }, 0x46 => self.search(c), 0x4A => self.ai(c), 0x4F => if s { defer(app::open_dialog) } else { self.ocr(c) },
            0x56 => if s { defer(|| app::run("clipboard")) } else { self.paste() }, 0x41 => defer(|| app::run("add")), 0x44 => self.cv.duplicate(), 0x5A => if s { self.redo() } else { self.undo() }, 0x59 => self.redo(), 0x48 => defer(crate::library::open), 0x42 if s => self.redact(), 0x52 => if s { self.raster() } else { self.rotate(true) }, 0x4C if s => self.rotate(false), 0x30 | 0x60 => self.cv.actual(), 0x31 | 0x61 => self.cv.fit(), 0x32 | 0x62 => self.zoom_sel(),
            0xBB | 0x6B => self.cv.zoom_at(1.5, None), 0xBD | 0x6D => self.cv.zoom_at(1. / 1.5, None), 0xBC => defer(crate::prefs::open), 0x57 => self.hide(c), _ => return self.cv.key(vk),
        } return true; }
        if self.cv.key(vk) { return true; }
        match vk {
            0x1B => { match settings::cur().esc_action.as_str() { "copy" => self.copy(c, false), "save" => self.emit(c, |i, c| { app::save_image(&i, false, c.hwnd); }), _ => {} } self.hide(c); true }
            0x09 => { if let Some(d) = self.doc() { let q = if s { let m = self.cv.mouse; pixels::darkest(&d.borrow().raster, m.x as i32, m.y as i32) } else { self.cv.color_at() }; self.copy_color(q); } true }
            0x43 if self.cv.marquee.is_some() => { if let Some(d) = self.doc() { let q = pixels::average(&d.borrow().raster, self.cv.marquee.unwrap().ir()); self.copy_color(q); } true }
            _ => if let Some(t) = TOOLS.iter().find(|t| t.2 as u16 == vk) { self.pick(t.0); true } else { false },
        }
    }
}
fn icon_name(k: Kind) -> &'static str { match k { Kind::Select => "Select", Kind::Arrow => "Arrow", Kind::Text => "Text", Kind::Ruler => "Ruler", Kind::Rect => "Rect", Kind::Backdrop => "Backdrop", Kind::Pen => "Pen", Kind::Magnifier => "Magnifier", Kind::Blur => "Blur", Kind::Highlight => "Highlight", Kind::Spotlight => "Spotlight", Kind::Counter => "Counter", Kind::Oval => "Oval", Kind::Cut => "Cut", _ => "Line" } }

impl Win for Editor {
    fn min(&self) -> (f64, f64) { (815., 420.) }
    fn caption(&self, c: &Core, q: Pt) -> bool { let q = q / c.k.get(); q.y < BAR && self.ui.at(q) == 0 }
    fn paint(&mut self, c: &Rc<Core>, p: &P) {
        self.layout(c); let k = c.k.get(); let bar = std::mem::take(&mut self.bar_only) && !std::mem::take(&mut self.full); self.full = false; let w = c.size.get().0 as f64 / k; if bar { p.partial(); p.set(k, 0., 0.); p.clip(r(0., 0., w, BAR)); self.ui.begin_bar(BAR); self.bar(c, p, w); return; }
        self.ui.begin(); self.cv.paint(p, Self::canvas_y(c)); p.set(k, 0., 0.); self.bar(c, p, w); if self.back { self.backdrop(c, p, w); } else { self.props(c, p, w); }
    }
    fn ev(&mut self, c: &Rc<Core>, e: &Ev) -> bool {
        let y0 = Self::canvas_y(c); let loc = |q: &Pt| pt(q.x, q.y - y0); let h0 = self.ui.hover; let out = self.ui.ev(c, e); let full = |s: &mut Self| { s.cv.notify(); s.full = true; c.redraw(); };
        match (&out, e) {
            (Out::Down(106, _), Ev::Down { p, .. }) => { self.drag = Some(*p); return true; } (Out::Down(..), _) => { full(self); return true; } (Out::Click(id), _) => { self.drag = None; let id = *id; self.click(c, id); full(self); return true; }
            (Out::Slide(id, v), _) => { let (id, v) = (*id, *v); self.slide(id, v); full(self); return true; } (Out::SlideEnd(_), _) => { settings::save(); full(self); return true; } _ => {}
        }
        match e {
            Ev::Move(q) => {
                if let Some(d) = self.drag { if (*q - d).len() > 5. * c.k.get() { self.drag = None; self.ui.press = 0; c.release(); self.emit(c, |i, c| { if output::drag_out(c.hwnd, &i, &app::new_name(), &settings::cur().format).unwrap_or(false) { app::after_export(); } }); } return true; }
                if self.ui.press != 0 { return true; } let over = self.ui.hover != 0 && self.cv.drag == Drag::None; if h0 != self.ui.hover { self.full = true; } if over { return true; } let redraw = self.cv.drag_to(loc(q)); c.cur.set(self.cv.cur); if redraw { self.full = true; } self.bar_only = true; c.redraw();
            }
            Ev::Down { b, p, n } => { if p.y < y0 || self.ui.at(*p / c.k.get()) != 0 { return true; } self.cv.press(loc(p), *b, *n); if self.cv.drag != Drag::None || self.cv.editing() { c.capture(); } self.set_cur(c); full(self); }
            Ev::Up { p, .. } => { self.drag = None; c.release(); self.cv.release(loc(p)); self.set_cur(c); full(self); }
            Ev::Wheel { d, p } => { if p.y >= y0 { self.cv.wheel(*d, loc(p)); full(self); } }
            Ev::Key { vk, down: true, .. } => { let r = self.keys(c, *vk); if r { self.set_cur(c); full(self); } return r; } Ev::Key { vk, .. } => { self.cv.key_up(*vk); self.set_cur(c); }
            Ev::Char(u) => { if self.cv.text_char(*u) { full(self); } } Ev::Focus(f) => { self.cv.focus = *f; if *f { c.timer(1, 530); } else { c.kill(1); } full(self); } Ev::Timer(1) => if self.cv.editing() { full(self); },
            Ev::Active(false) => self.cv.reset_keys(), Ev::Resize | Ev::Dpi => { self.layout(c); self.full = true; } Ev::Close => { self.hide(c); return true; }
            Ev::Drop(f) => { let f = f.clone(); if output::is_image(&f) { defer(move || app::open_file(&f)); } } _ => {}
        } true
    }
}
impl Editor { fn set_cur(&self, c: &Core) { c.cur.set(self.cv.cur); if self.ui.hover == 0 { unsafe { let _ = SetCursor(LoadCursorW(None, self.cv.cur).ok()); } } } }
