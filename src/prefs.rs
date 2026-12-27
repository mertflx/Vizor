//! Ayarlar penceresi (SettingsWindow.xaml + .cs). Ölçüler DIP.
use crate::{ai, app, geom::*, gfx::*, icons, ocr, output, settings::{self, COMMANDS}, theme::{self, th}, toast, update, ui::*, win::{self, Core, Ev, Opt, Win, Wnd}};
use std::{cell::RefCell, rc::Rc};
use windows::core::PCWSTR;
use windows::Win32::{Foundation::RECT, System::SystemInformation::GetLocalTime, UI::{HiDpi::AdjustWindowRectExForDpi, WindowsAndMessaging::*}};

const CLIENT: (f64, f64) = (604., 521.); // C#: 620×560 dış boyut
const TOP: f64 = 72.; // sekme çizgisinin altı
const WARN: Col = rgb(0xD9, 0x77, 0x06);
// Öğe numaraları (1..=5 sekmeler)
const AFTER: Id = 10; const ESC: Id = 11; const THEME: Id = 12; const LANG: Id = 13; const ENGINE: Id = 14; const COLOR: Id = 15; const AI: Id = 16; const DAYS: Id = 17; const TOASTPOS: Id = 18; const TOASTTIME: Id = 19;
const CHECK: Id = 20; const JOIN: Id = 26; const HIST: Id = 27; const SHOW: Id = 28; const AUTOUP: Id = 29; const MAXSCROLL: Id = 30; const FOLDER: Id = 31; const TEMPLATE: Id = 32;
const OPEN_DIR: Id = 40; const PICK_DIR: Id = 41; const FMT: Id = 42; const RESET: Id = 45; const TOKEN: Id = 50;
const KEYBOARD: Id = 70; const DEFAULTS: Id = 71; const ADDLANG: Id = 72; const UPDATE: Id = 73; const BAR: Id = 90; const KEY: Id = 100; const CLEARKEY: Id = 120; const PLUS: Id = 140; const KEY2: Id = 180; const CLEAR2: Id = 200; /** Satır numarası = komut + 20·sıra */ const SLOT: usize = 20;

const TABS: [(&str, &str); 5] = [("gear", "Genel"), ("key", "Kısayollar"), ("save", "Kaydetme"), ("ocr", "OCR ve Yapay Zeka"), ("", "Hakkında")];
const CHECKS: [&str; 6] = ["Yakalayınca panoya kopyala", "Yakalayınca klasöre kaydet", "Kopyalama veya kaydetmeden sonra pencereyi gizle", "Çizim taşınca tuvali genişlet", "Bildirimleri göster", "Windows ile başlat"];
const TOKENS: [(&str, &str); 16] = [("%Y", "yıl"), ("%y", "yıl (2 hane)"), ("%m", "ay (sayı)"), ("%b", "ay (kısa ad)"), ("%B", "ay (tam ad)"), ("%d", "gün"), ("%j", "yılın günü"), ("%A", "gün adı"), ("%a", "gün adı (kısa)"), ("%W", "hafta"), ("%H", "saat (24)"), ("%I", "saat (12)"), ("%p", "ÖÖ / ÖS"), ("%M", "dakika"), ("%S", "saniye"), ("%Q", "çeyrek")];
const ABOUT: [(&str, &str); 6] = [("area", "Alan yakala"), ("full", "Tam ekran"), ("ocr", "Metin / QR tanı"), ("search", "Görsel ara"), ("scroll", "Kaydırmalı yakala"), ("ai", "Yapay zekaya sor")];

thread_local! { static CUR: RefCell<Option<Rc<Wnd<Prefs>>>> = const { RefCell::new(None) }; }
fn get() -> Option<Rc<Wnd<Prefs>>> { CUR.with_borrow(|w| w.clone()).filter(|w| w.c.alive()) }
/// Ertelenen işlerden kendi penceremize dönüş.
fn back(f: impl FnOnce(&mut Prefs)) { if let Some(w) = get() { f(&mut w.b.borrow_mut()); w.c.redraw(); } }

struct Prefs {
    ui: Ui, tab: usize, focus: Id, order: Vec<Id>, view: R,
    off: [f64; 5], ext: [(R, f64); 5], grab: Option<f64>, drag: Id,
    f: [Edit; 3], sx: [f64; 3], // kaydırma yüksekliği, klasör, dosya adı
    rec: Option<usize>, need_mod: Option<String>, errs: u32, auto: bool, langs: Option<Vec<(String, String)>>,
    menu: Option<Rc<Core>>, skip: Id,
}

pub fn open() {
    if let Some(w) = get() { unsafe { if IsIconic(w.c.hwnd).as_bool() { let _ = ShowWindow(w.c.hwnd, SW_RESTORE); } } w.c.activate(); return; }
    let m = win::mon_cursor(); let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
    let mut q = RECT { left: 0, top: 0, right: (CLIENT.0 * m.k).round() as i32, bottom: (CLIENT.1 * m.k).round() as i32 };
    unsafe { let _ = AdjustWindowRectExForDpi(&mut q, style, false, Default::default(), (m.k * 96.).round() as u32); }
    let (w, h) = ((q.right - q.left).min(m.work.w), (q.bottom - q.top).min(m.work.h));
    let q = ir(m.work.x + (m.work.w - w) / 2, m.work.y + (m.work.h - h) / 2, w, h);
    let n = Wnd::new(Prefs::new(), Opt { title: "Vizor Ayarları", style, ..Default::default() }, q);
    CUR.with_borrow_mut(|c| *c = Some(n.clone()));
    n.c.place(q, false); win::dark_title(n.c.hwnd, th().dark); n.c.show(true); n.draw_now(); n.c.activate();
    win::bg(ocr::languages, |v| back(|p| p.langs = Some(v)));
}
pub fn refresh() { back(|_| {}); }
pub fn close() { if let Some(w) = get() { w.c.close(); } }
/// Testler için sekme seçer.
pub fn select_tab(i: usize) { back(|p| p.switch(i.min(4))); }
/// Satırın kısayol kaydını başlatır (sınama için).
pub fn record(i: usize) { if let Some(w) = get() { let c = w.c.clone(); w.b.borrow_mut().start_rec(&c, i); } }
pub fn core() -> Option<Rc<Core>> { get().map(|w| w.c.clone()) }
/// Testler olay gönderebilsin.
pub fn send(e: Ev) -> bool { get().is_some_and(|w| w.send(e)) }

/// Açılır kutunun (değer, etiket) listesi ve seçili sırası.
fn choices(id: Id, langs: &Option<Vec<(String, String)>>) -> (Vec<(String, String)>, Option<usize>) {
    let s = settings::cur();
    let fixed = |v: &[(&str, &str)]| v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
    let (v, cur) = match id {
        AFTER => (fixed(&[("editor", "Düzenleyici"), ("thumbnail", "Küçük önizleme")]), s.after_area),
        ESC => (fixed(&[("close", "Kapat"), ("copy", "Kopyala ve kapat"), ("save", "Kaydet ve kapat")]), s.esc_action),
        THEME => (fixed(&[("system", "Sistem"), ("light", "Açık"), ("dark", "Koyu")]), s.theme),
        LANG => { let mut v = fixed(&[("", "Otomatik")]); v.extend(langs.iter().flatten().cloned()); (v, s.ocr_language) }
        ENGINE => (fixed(&[("google", "Google Lens"), ("bing", "Bing")]), s.search_engine),
        DAYS => (fixed(&[("7", "7 gün"), ("30", "30 gün"), ("90", "90 gün"), ("365", "1 yıl"), ("0", "Süresiz")]), s.history_days.to_string()),
        AI => (ai::SERVICES.iter().map(|x| (x.0.to_string(), x.1.to_string())).collect(), s.ai_service),
        TOASTPOS => (fixed(&[("top-left", "Sol üst"), ("top", "Üst orta"), ("top-right", "Sağ üst"), ("bottom-left", "Sol alt"), ("bottom", "Alt orta"), ("bottom-right", "Sağ alt")]), s.toast_position),
        TOASTTIME => (fixed(&[("0", "Otomatik"), ("2", "2 saniye"), ("3", "3 saniye"), ("5", "5 saniye"), ("8", "8 saniye"), ("10", "10 saniye"), ("15", "15 saniye"), ("30", "30 saniye")]), s.toast_seconds.to_string()),
        _ => (fixed(&[("hex", "HEX"),("hexplain", "HEX (# olmadan)"), ("rgb", "RGB"), ("hsl", "HSL"), ("oklch", "OKLCH")]), s.color_format),
    };
    let i = v.iter().position(|x| x.0 == cur).or_else(|| (id != LANG || langs.is_some()).then_some(0));
    (v, i)
}
fn choose(id: Id, v: String) {
    settings::with(|s| match id { AFTER => s.after_area = v, ESC => s.esc_action = v, THEME => s.theme = v, LANG => s.ocr_language = v, ENGINE => s.search_engine = v, AI => s.ai_service = v, DAYS => s.history_days = v.parse().unwrap_or(30), TOASTPOS => s.toast_position = v, TOASTTIME => s.toast_seconds = v.parse().unwrap_or(0), _ => s.color_format = v });
    settings::save(); if id == THEME { theme::apply(); }
}
fn launch(target: &'static str) { win::defer(move || if let Err(e) = output::open_url(target) { toast::show("Hata: açılamadı", &e, vec![]); }); }
fn hotkey(id: &str, slot: usize) -> String { settings::with(|s| s.hotkey(id, slot).to_string()) }

/// Sağa yaslanacak kısa açıklamanın satırları.
fn wrap(s: &str, max: f64) -> Vec<Text> {
    let mut v: Vec<String> = vec![]; let t = |s: &str| text(s, Font::Ui, 13., 400);
    for w in s.split_whitespace() { match v.last_mut() { Some(l) if t(&format!("{l} {w}")).w <= max => { l.push(' '); l.push_str(w); } _ => v.push(w.into()) } }
    v.iter().map(|l| t(l)).collect()
}

impl Prefs {
    fn new() -> Prefs {
        let s = settings::cur(); let mut max = Edit::new(&s.max_scroll_height.to_string()); max.max = 5; let mut folder = Edit::new(&s.folder); folder.ro = true; folder.c = 0; folder.a = 0;
        Prefs { ui: Ui::default(), tab: 0, focus: 0, order: vec![], view: R::default(), off: [0.; 5], ext: Default::default(), grab: None, drag: 0, f: [max, folder, Edit::new(&s.template)], sx: [0.; 3], rec: None, need_mod: None, errs: app::hotkey_errors(), auto: app::autostart(), langs: None, menu: None, skip: 0 }
    }
    fn hit(&mut self, id: Id, q: R, tip: &str, cur: PCWSTR) { if let Some(v) = q.intersect(self.view).filter(|v| v.w > 0. && v.h > 0.) { self.ui.hit(id, v, tip, cur); } }
    fn state(&self, id: Id) -> (bool, bool) { (self.ui.hover == id, self.ui.hover == id && self.ui.press == id) }

    // ---------- Parçalar ----------
    fn button(&mut self, p: &P, id: Id, q: R, t: &Text, accent: bool) {
        let c = th(); let q = sn(p.view().0, q); let (h, d) = self.state(id); let a = |x: Col| if d { x.alpha(204) } else { x };
        if accent { p.rr(q, 7., a(c.accent)); } else { p.border(q, 7., a(if h { c.hover } else { c.field }), a(c.line)); }
        p.text(t, pt(q.x + (q.w - t.w) / 2., q.y + (q.h - t.h) / 2.), a(if accent { c.on_accent } else { c.text })); self.hit(id, q, "", IDC_ARROW);
    }
    /// Metin genişliğinde düğme; genişliğini döndürür.
    fn text_button(&mut self, p: &P, id: Id, x: f64, y: f64, h: f64, s: &str) -> f64 { let t = text(s, Font::Ui, 13., 400); let w = (t.w + 30.).round(); self.button(p, id, r(x, y, w, h), &t, false); w }
    fn check(&mut self, p: &P, id: Id, x: f64, y: f64, label: &str, on: bool) {
        let c = th(); let t = text(label, Font::Ui, 13., 400); let q = sn(p.view().0, r(x, y, 18., 18.)); let line = if self.focus == id { c.text } else if on { c.on_accent } else { c.subtle };
        p.border(q, 4., if on { c.accent } else { c.field }, line);
        if on { p.s_geo(&poly(&[q.tl() + pt(4., 9.), q.tl() + pt(7.5, 12.5), q.tl() + pt(14., 5.5)], false), c.on_accent, 2., Pen::Flat); }
        p.text(&t, pt(x + 27., q.y + (18. - t.h) / 2.), c.text); self.order.push(id); self.hit(id, r(x, q.y, 27. + t.w, 18.), "", IDC_ARROW);
    }
    fn radio(&mut self, p: &P, id: Id, x: f64, y: f64, label: &str, on: bool) -> f64 {
        let c = th(); let t = text(label, Font::Ui, 13., 400); let o = pt(x + 9., y + 9.);
        p.el(o, 8.5, 8.5, c.field); p.s_el(o, 8.5, 8.5, if self.focus == id { c.text } else if on { c.ink } else { c.subtle }, 1.); if on { p.el(o, 4., 4., c.ink); }
        p.text(&t, pt(x + 26., y + (18. - t.h) / 2.), c.text); self.order.push(id); self.hit(id, r(x, y, 26. + t.w, 18.), "", IDC_ARROW); 26. + t.w.ceil()
    }
    /// 190 genişliğinde etiket ve 230×30 açılır kutu.
    fn combo(&mut self, p: &P, id: Id, x: f64, y: f64, label: &str) {
        let c = th(); let q = sn(p.view().0, r(x + 190., y, 230., 30.)); let l = text(label, Font::Ui, 13., 400); p.text(&l, pt(x, q.y + (30. - l.h) / 2.), c.text);
        let a = |v: Col| if self.focus == id { v.alpha(235) } else { v };
        p.border(q, 6., a(if self.ui.hover == id { c.hover } else { c.field }), a(c.line));
        let (v, i) = choices(id, &self.langs);
        if let Some(i) = i { let t = text(&v[i].1, Font::Ui, 13., 400).trim(q.w - 36., 1e4); p.text(&t, pt(q.x + 10., q.y + (30. - t.h) / 2.), a(c.text)); }
        let o = pt(q.right() - 20., q.y + 13.); p.s_geo(&poly(&[o, o + pt(4., 4.), o + pt(8., 0.)], false), a(c.subtle), 1.5, Pen::Flat);
        self.order.push(id); self.hit(id, q, "", IDC_ARROW);
    }
    fn field(&mut self, p: &P, id: Id, q: R) {
        let c = th(); let i = (id - MAXSCROLL) as usize; let q = sn(p.view().0, q); let on = self.focus == id;
        p.border(q, 6., c.field, if on { c.ink } else { c.line });
        let e = &self.f[i]; let l = text16(&e.t, Font::Ui, 13., 400, None); let w = q.w - 34.; let x = l.caret(e.c).0.x; let mut sx = self.sx[i];
        if x - sx > w { sx = x - w; } if x < sx { sx = x; } if l.wt - sx < w { sx = (l.wt - w).max(0.); } self.sx[i] = sx;
        p.clip(q.inflate(-8., -1.)); e.paint(p, &l, pt(q.x + 17. - sx, q.y + (q.h - l.h) / 2.), c.text, on, 1.); p.pop();
        self.order.push(id); self.hit(id, q, "", IDC_IBEAM);
    }
    fn field_mouse(&mut self, id: Id, down: bool, n: u32) {
        let i = (id - MAXSCROLL) as usize; let Some(q) = self.ui.rect_of(id) else { return };
        let l = text16(&self.f[i].t, Font::Ui, 13., 400, None); let at = pt(self.ui.mouse.x - q.x - 17. + self.sx[i], l.h / 2.); self.f[i].mouse(&l, at, down, n);
    }
    /// Kaydırma alanı: kırpar, içeriğin genişliğini ve başlangıç y'sini döndürür.
    fn begin_scroll(&mut self, p: &P, v: R) -> (f64, f64) {
        let t = self.tab; let sb = self.ext[t].1 > self.ext[t].0.h + 0.5 && self.ext[t].0 == v; self.view = v; p.clip(v);
        (v.w - if sb { 8. } else { 0. }, v.y - self.off[t])
    }
    fn end_scroll(&mut self, c: &Core, p: &P, v: R, end: f64) {
        let t = self.tab; let ext = end - (v.y - self.off[t]); let old = self.ext[t]; self.ext[t] = (v, ext); p.pop(); self.view = v;
        let max = (ext - v.h).max(0.); if self.off[t] > max { self.off[t] = max; c.redraw(); }
        if (old.0 == v && old.1 > v.h + 0.5) != (ext > v.h + 0.5) { c.redraw(); }
        if max > 0.5 { let q = self.thumb(); p.rr(sn(p.view().0, q), 4., th().line); self.hit(BAR, q, "", IDC_ARROW); }
    }
    fn thumb(&self) -> R { let (v, ext) = self.ext[self.tab]; let h = (v.h * v.h / ext).max(8.5); r(v.right() - 8., v.y + (v.h - h) * self.off[self.tab] / (ext - v.h).max(1.), 8., h) }
    fn scroll_to(&mut self, o: f64) { let (v, ext) = self.ext[self.tab]; self.off[self.tab] = o.min(ext - v.h).max(0.); }

    // ---------- Sayfalar ----------
    fn tabs(&mut self, p: &P, w: f64) {
        let c = th(); let t: Vec<Text> = TABS.iter().map(|t| text(t.1, Font::Ui, 13., 400)).collect(); let ws: Vec<f64> = t.iter().map(|t| (t.w + 20.).ceil().max(104.)).collect();
        let mut x = ((w - ws.iter().map(|w| w + 6.).sum::<f64>()) / 2.).round();
        self.view = r(0., 0., w, TOP);
        for i in 0..5 {
            let id = 1 + i as Id; let q = sn(p.view().0, r(x + 3., 10., ws[i], 53.)); let on = self.tab == i;
            if on { p.rr(q, 8., c.accent); } else if self.ui.hover == id { p.rr(q, 8., c.hover); }
            let col = if on { c.on_accent } else { c.subtle }; let m = q.center().x;
            if TABS[i].0.is_empty() { p.mark(icons::MARK, pt(m - 7., 21.), 14., 0., 56., col); } else { p.icon(icons::icon(TABS[i].0), pt(m - 12., 16.), 24., col); }
            p.text(&t[i], pt(m - t[i].w / 2., 40.), col); self.hit(id, q, "", IDC_ARROW); x += ws[i] + 6.;
        }
        p.rect(r(0., TOP - 1., w, 1.), c.line);
    }
    fn general(&mut self, c: &Core, p: &P, w: f64, h: f64) {
        let v = r(0., TOP, w, h - TOP); let (_, mut y) = self.begin_scroll(p, v); let s = settings::cur(); y += 18.;
        self.combo(p, AFTER, 32., y, "Alan seçiminden sonra"); y += 38.; self.combo(p, ESC, 32., y, "Esc tuşu"); y += 38.; self.combo(p, THEME, 32., y, "Tema"); y += 44.;
        let on = [s.auto_copy, s.auto_save, s.hide_after_export, s.expand_canvas, s.show_toasts, self.auto];
        for i in 0..6 { self.check(p, CHECK + i as Id, 32., y + 4., CHECKS[i], on[i]); y += 26.; }
        self.check(p, AUTOUP, 32., y + 4., "Yeni sürüm çıkınca haber ver (günde bir GitHub'a bakar)", s.auto_update); y += 26.;
        y += 14.; self.combo(p, TOASTPOS, 32., y, "Bildirim konumu"); y += 38.; self.combo(p, TOASTTIME, 32., y, "Bildirim süresi"); y += 30.;
        y += 14.; let t = text("En büyük kaydırma yüksekliği", Font::Ui, 13., 400); p.text(&t, pt(32., y + (39. - t.h) / 2.), th().text);
        self.field(p, MAXSCROLL, r(222., y, 90., 39.));
        let t = text("piksel (2000 – 60000)", Font::Ui, 12., 400); p.text(&t, pt(320., y + (39. - t.h) / 2.), th().subtle);
        self.end_scroll(c, p, v, y + 39. + 18.);
    }
    fn keys(&mut self, c: &Core, p: &P, w: f64, h: f64) {
        let col = th(); let inner = w - 48.; let mut y = TOP + 14.; self.view = r(0., TOP, w, h - TOP);
        let note: Vec<u16> = "Print Screen tuşunu kullanmak istiyorsan Windows Ayarları > Erişilebilirlik > Klavye bölümünden “Ekran yakalamayı açmak için Print Screen tuşunu kullan” seçeneğini kapat.".encode_utf16().collect();
        let t = text16(&note, Font::Ui, 12., 400, Some(inner - 8.)); p.text(&t, pt(28., y), col.subtle); y += t.h.round() + 8.;
        self.text_button(p, KEYBOARD, 28., y, 31., "Windows ayarını aç"); y += 31. + 10.;
        let bottom = h - 14. - 31.; let v = r(28., y, inner, (bottom - 10. - y).max(0.));
        let (cw, mut y) = self.begin_scroll(p, v); let right = 28. + cw - 8.;
        for (i, (id, label, _)) in COMMANDS.iter().enumerate() {
            for n in 0..2 {
                let row = i + SLOT * n; let key = hotkey(id, n); let rec = self.rec == Some(row); if n == 1 && key.is_empty() && !rec { continue; }
                if n == 1 { y += 34.; } let m = y + 2. + 17.; let warn = !key.is_empty() && self.errs & 1 << (16 * n + i) != 0;
                let name = text(if n == 0 { label } else { "" }, Font::Ui, 13., 400).trim(right - 28. - 276., 1e4); let nh = if n == 0 { name.h } else { 0. }; let th_ = nh + if warn { 15. } else { 0. };
                p.text(&name, pt(28., m - th_ / 2.), col.text);
                if warn { p.text(&text("Başka bir uygulama kullanıyor", Font::Ui, 11.5, 400), pt(28., m - th_ / 2. + nh), WARN); }
                let need; let s = if rec { if let Some(n) = &self.need_mod { need = format!("{n} geldi, Ctrl/Alt/Win ekleyin"); &need } else { "Tuşlara basın…" } } else if key.is_empty() { "Atanmadı" } else { &key };
                let t = text(s, Font::Ui, 13., 400).trim(192., 1e4); self.button(p, [KEY, KEY2][n] + i as Id, r(right - 242., m - 15., 210., 30.), &t, rec);
                let plus = n == 0 && !key.is_empty() && hotkey(id, 1).is_empty() && self.rec != Some(row + SLOT); let k = p.view().0; let mut small = |id: Id, x: f64, tip: &str| { let q = sn(k, r(x, m - 14., 28., 28.)); let (hv, d) = self.state(id); if d { p.rr(q, 7., col.line); } else if hv { p.rr(q, 7., col.hover); } self.hit(id, q, tip, IDC_ARROW); (q, hv) };
                let (q, _) = small([CLEARKEY, CLEAR2][n] + i as Id, right - 28., "Kısayolu kaldır"); p.icon(icons::icon("close"), q.tl() + pt(3.5, 3.5), 21., col.text);
                if plus {
                    let (q, hv) = small(PLUS + i as Id, right - 274., "İkinci kısayol ekle"); let (o, e) = (q.center(), 5.); let c = if hv { col.text } else { col.subtle }; p.line(o - pt(e, 0.), o + pt(e, 0.), c, 1.75, Pen::Flat); p.line(o - pt(0., e), o + pt(0., e), c, 1.75, Pen::Flat);
                }
            }
            y += 38.;
        }
        self.end_scroll(c, p, v, y);
        self.view = r(0., TOP, w, h - TOP); self.text_button(p, DEFAULTS, 28., bottom, 31., "Varsayılanlara dön");
    }
    fn save_page(&mut self, c: &Core, p: &P, w: f64, h: f64) {
        let col = th(); let v = r(0., TOP, w, h - TOP); let (cw, mut y) = self.begin_scroll(p, v); let (x, right) = (32., cw - 28.); y += 4.;
        let head = |y: &mut f64, s: &str| { *y += 16.; p.text(&text(s, Font::Ui, 13., 600), pt(x, *y), col.text); *y += 23.; };
        let bw = |s: &str| (text(s, Font::Ui, 13., 400).w + 30.).round();
        head(&mut y, "Klasör");
        let open = right - bw("Aç"); let pick = open - 6. - bw("Seç…"); self.field(p, FOLDER, r(x, y, pick - 6. - x, 39.));
        self.text_button(p, PICK_DIR, pick, y, 39., "Seç…"); self.text_button(p, OPEN_DIR, open, y, 39., "Aç"); y += 39.;
        head(&mut y, "Biçim");
        let format = settings::with(|s| s.format.clone()); let mut fx = x;
        for (i, (val, label)) in [("png", "PNG"), ("jpg", "JPEG"), ("auto", "Otomatik")].iter().enumerate() { fx += self.radio(p, FMT + i as Id, fx, y, label, format == *val) + 20.; }
        y += 18.;
        head(&mut y, "Dosya adı");
        let reset = right - bw("Sıfırla"); self.field(p, TEMPLATE, r(x, y, reset - 6. - x, 39.)); self.text_button(p, RESET, reset, y, 39., "Sıfırla"); y += 39. + 6.;
        let example: Vec<u16> = format!("Örnek: {}{}", settings::file_name(&self.f[2].text(), unsafe { GetLocalTime() }), if format == "jpg" { ".jpg" } else { ".png" }).encode_utf16().collect();
        let t = text16(&example, Font::Ui, 12., 400, Some(right - x)); p.text(&t, pt(x, y), col.subtle); y += t.h.round() + 10.;
        let mut cx = x;
        for (i, (token, s)) in TOKENS.iter().enumerate() {
            let t = text(&format!("{token}  {s}"), Font::Ui, 12., 400).bold(0, token.len() as u32, 600); let tw = (t.w + 20.).round();
            if cx + tw + 6. > right + 0.5 && cx > x { cx = x; y += 31.; }
            self.button(p, TOKEN + i as Id, r(cx, y, tw, 25.), &t, false); cx += tw + 6.;
        }
        y += 31.; head(&mut y, "Kalıcı geçmiş");
        let keep = settings::with(|s| s.keep_history); self.check(p, HIST, x, y + 4., "Yakalanan görüntüleri bu bilgisayarda sakla", keep); y += 34.;
        self.combo(p, DAYS, x, y, "Saklama süresi"); y += 38.;
        let t = text16(&"Sansürlenmeden önceki hali saklanır. En çok 1 GB; dolunca en eskiler silinir.".encode_utf16().collect::<Vec<_>>(), Font::Ui, 12., 400, Some(right - x)); p.text(&t, pt(x, y), col.subtle); y += t.h.round() + 10.;
        self.text_button(p, SHOW, x, y, 31., "Geçmişi aç");
        self.end_scroll(c, p, v, y + 31. + 18.);
    }
    fn ocr_page(&mut self, c: &Core, p: &P, w: f64, h: f64) {
        let col = th(); let v = r(0., TOP, w, h - TOP); let (cw, mut y) = self.begin_scroll(p, v); y += 18.;
        let note = |y: &mut f64, s: &str| { *y += 8.; let t = text16(&s.encode_utf16().collect::<Vec<_>>(), Font::Ui, 12., 400, Some(cw - 60.)); p.text(&t, pt(32., *y), col.subtle); *y += t.h.round(); };
        self.combo(p, LANG, 32., y, "Metin tanıma dili"); y += 30.;
        note(&mut y, "Daha fazla dil, Windows Ayarları > Saat ve dil > Dil ve bölge bölümünden eklenir.");
        y += 8.; self.text_button(p, ADDLANG, 32., y, 31., "Dil ekle"); y += 31. + 12.;
        let join = settings::with(|s| s.ocr_join_lines); self.check(p, JOIN, 32., y + 4., "Satır sonlarını kaldır", join); y += 26. + 18.;
        self.combo(p, ENGINE, 32., y, "Görsel arama servisi"); y += 30.;
        note(&mut y, "Görsel arama, seçtiğin alanı bu servise yükler.");
        y += 18.; self.combo(p, AI, 32., y, "Yapay zeka"); y += 30.;
        note(&mut y, "Görüntü panoya kopyalanır, sohbet varsayılan tarayıcıda açılır ve görüntü mesaj kutusuna yapıştırılır. Göndermek sana kalır.");
        y += 18.; self.combo(p, COLOR, 32., y, "Renk biçimi"); y += 30.;
        self.end_scroll(c, p, v, y + 18.);
    }
    fn about(&mut self, p: &P, w: f64) {
        let c = th(); p.rect(r(0., TOP, w, 232.), c.accent);
        p.mark(icons::MARK, pt(32., TOP + 30.), 96., 0., 56., c.on_accent); p.mark(icons::WORD, pt(32., TOP + 158.), 48., -23., 84.5, c.on_accent);
        let t = text(concat!("Sürüm ", env!("CARGO_PKG_VERSION")), Font::Ui, 13., 400); p.text(&t, pt(w - 32. - t.w, TOP + 232. - 24. - t.h.round()), c.on_accent);
        self.view = r(0., TOP, w, 232.); let (note, label) = update::status(); let mut ny = TOP + 24.;
        if !label.is_empty() { let t = text(label, Font::Ui, 13., 400); let bw = (t.w + 30.).round(); self.button(p, UPDATE, r(w - 32. - bw, ny, bw, 31.), &t, false); ny += 31. + 10.; }
        for l in wrap(&note, 250.) { p.text(&l, pt(w - 32. - l.w, ny), c.on_accent); ny += 18.; }
        let mut y = TOP + 232. + 20.;
        p.text(&text16(&"Ekranından istediğin parçayı alır, işaretler, okur ve arar.".encode_utf16().collect::<Vec<_>>(), Font::Ui, 15., 400, Some(w - 60.)), pt(32., y), c.text); y += 20. + 14.;
        for (id, name) in ABOUT { let key = [0, 1].map(|n| hotkey(id, n)).into_iter().filter(|k| !k.is_empty()).collect::<Vec<_>>().join("  ·  "); p.text(&text(name, Font::Ui, 13., 400), pt(32., y), c.subtle); p.text(&text(if key.is_empty() { "Atanmadı" } else { &key }, Font::Ui, 13., 600), pt(222., y), c.text); y += 25.; }
    }

    // ---------- Davranış ----------
    fn set_focus(&mut self, c: Option<&Core>, id: Id) {
        if self.focus == id { return; }
        if self.focus == MAXSCROLL { self.commit(); }
        self.focus = id;
        if let Some(c) = c { if (MAXSCROLL..=TEMPLATE).contains(&id) { c.timer(1, 530); } else { c.kill(1); } c.redraw(); }
    }
    fn switch(&mut self, i: usize) { if i == self.tab { return; } self.stop_rec(); self.set_focus(get().as_ref().map(|w| &*w.c), 0); self.tab = i; }
    fn commit(&mut self) {
        let cur = settings::with(|s| s.max_scroll_height);
        let v = self.f[0].text().trim().parse::<i32>().map_or(cur, |n| n.clamp(2000, 60000)); self.f[0].set(&v.to_string());
        if v != cur { settings::with(|s| s.max_scroll_height = v); settings::save(); }
    }
    fn template_changed(&self) { let t = self.f[2].text(); settings::with(|s| s.template = t); settings::save(); }
    fn set_template(&mut self, s: &str) { if self.f[2].text() != s { self.f[2].set(s); self.f[2].c = 0; self.f[2].a = 0; self.template_changed(); } }

    fn start_rec(&mut self, c: &Core, i: usize) {
        if self.rec == Some(i) { self.stop_rec(); return; }
        if self.rec.is_none() { app::suspend_hotkeys(true); }
        self.rec = Some(i); self.need_mod = None; self.set_focus(Some(c), 0);
    }
    fn stop_rec(&mut self) { if self.rec.take().is_none() { return; } self.need_mod = None; app::suspend_hotkeys(false); self.errs = app::reload_hotkeys(); }
    /// Ayar değişti: kaydet ve kısayolları yeniden kaydet.
    fn keys_changed(&mut self) { settings::save(); self.errs = app::reload_hotkeys(); }
    fn assign(&mut self, i: usize, vk: u16) {
        let win = win::key_down(0x5B) || win::key_down(0x5C);
        let mods = [(win::ctrl(), "Ctrl"), (win::alt(), "Alt"), (win::shift(), "Shift"), (win, "Win")];
        if !mods.iter().any(|m| m.0) && !settings::solo_key(vk as u32) { self.need_mod = Some(settings::key_name(vk as u32).unwrap_or_else(|| format!("Tuş {vk}"))); return; }
        let Some(name) = settings::key_name(vk as u32) else { return };
        let combo = mods.iter().filter(|m| m.0).map(|m| m.1).chain([name.as_str()]).collect::<Vec<_>>().join("+");
        settings::with(|s| s.set_hotkey(COMMANDS[i % SLOT].0, i / SLOT, &combo));
        settings::save(); self.stop_rec();
    }
    fn record_key(&mut self, vk: u16, down: bool, rep: bool) {
        let Some(i) = self.rec else { return };
        // Print Screen yalnızca tuş bırakılınca gelir.
        if vk == 0x2C { if !down { self.assign(i, vk); } return; }
        if !down || rep || matches!(vk, 0 | 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5 | 0xE5 | 0xE7) { return; }
        if vk == 0x1B && !(win::ctrl() || win::alt() || win::shift() || win::key_down(0x5B) || win::key_down(0x5C)) { self.stop_rec(); return; }
        self.assign(i, vk);
    }

    fn drop_menu(&mut self, c: &Core, id: Id) {
        let Some(q) = self.ui.rect_of(id) else { return };
        let k = c.k.get(); let (x, y) = c.to_screen(q.tl() * k); let px = |v: f64| (v * k).round() as i32;
        // Menünün 10'luk gölge payı: panel kutunun 3 altında (üste dönerse 3 üstünde) kalsın
        let at = ir(x - px(10.), y + px(7.), px(q.w), px(16.)); let owner = c.hwnd;
        let (v, cur) = choices(id, &self.langs);
        self.ui.press = 0; c.release();
        win::defer(move || {
            if get().is_none() { return; }
            let items = v.into_iter().enumerate().map(|(i, (val, label))| mi(&label, "", "", move || { choose(id, val.clone()); back(|_| {}); }).check(Some(i) == cur)).collect();
            let m = menu(items, at, Some(owner)); back(|p| p.menu = Some(m));
        });
    }
    /// Onay kutusu ve radyo düğmeleri (tık ya da boşluk).
    fn toggle(&mut self, id: Id) {
        if id == CHECK + 5 { app::set_autostart(!self.auto); self.auto = app::autostart(); return; }
        settings::with(|s| match id {
            JOIN => s.ocr_join_lines = !s.ocr_join_lines, HIST => s.keep_history = !s.keep_history, AUTOUP => s.auto_update = !s.auto_update,
            _ if id >= FMT => s.format = ["png", "jpg", "auto"][(id - FMT) as usize].into(),
            _ => { let b = [&mut s.auto_copy, &mut s.auto_save, &mut s.hide_after_export, &mut s.expand_canvas, &mut s.show_toasts]; let b = b.into_iter().nth((id - CHECK) as usize).unwrap(); *b = !*b; }
        });
        settings::save(); if id == AUTOUP { crate::daemon::post(crate::daemon::RELOAD); }
    }
    fn click(&mut self, c: &Core, id: Id) {
        match id {
            1..=5 => self.switch(id as usize - 1),
            CHECK..=HIST | AUTOUP | 42..=44 => { self.set_focus(Some(c), id); self.toggle(id); }
            OPEN_DIR => win::defer(|| { let f = settings::with(|s| s.folder.clone()); if let Err(e) = std::fs::create_dir_all(&f).map_err(|e| e.to_string()).and_then(|_| output::open_url(&f)) { toast::show("Hata: klasör açılamadı", &e, vec![]); } }),
            PICK_DIR => { let h = c.hwnd; win::defer(move || { let start = settings::with(|s| s.folder.clone()); if let Some(d) = output::pick_folder(h, &start) { let d = d.to_string_lossy().into_owned(); settings::with(|s| s.folder = d.clone()); settings::save(); back(|p| { p.f[1].set(&d); p.f[1].c = 0; p.f[1].a = 0; }); } }) }
            RESET => self.set_template(&settings::Settings::default().template),
            50..=65 => { self.set_focus(Some(c), TEMPLATE); self.f[2].insert(TOKENS[(id - TOKEN) as usize].0); self.template_changed(); }
            SHOW => win::defer(crate::library::open),
            UPDATE => win::defer(update::click),
            KEYBOARD => launch("ms-settings:easeofaccess-keyboard"),
            ADDLANG => launch("ms-settings:regionlanguage"),
            DEFAULTS => { self.stop_rec(); settings::with(|s| { s.hotkeys2.clear(); for (id, _, def) in COMMANDS { s.hotkeys.insert(id.into(), def.into()); } }); self.keys_changed(); }
            KEY.. if id < CLEARKEY || (KEY2..CLEAR2).contains(&id) => self.start_rec(c, if id < CLEARKEY { id - KEY } else { id - KEY2 + SLOT as Id } as usize),
            PLUS..=159 => self.start_rec(c, (id - PLUS) as usize + SLOT),
            CLEARKEY..=139 | CLEAR2..=219 => { let (i, n) = if id < PLUS { (id - CLEARKEY, 0) } else { (id - CLEAR2, 1) }; self.stop_rec(); settings::with(|s| s.set_hotkey(COMMANDS[i as usize].0, n, "")); self.keys_changed(); }
            _ => {}
        }
    }
    fn key(&mut self, c: &Core, vk: u16) -> bool {
        let id = self.focus;
        if vk == 0x09 {
            let n = self.order.len() as isize; if n == 0 { return true; }
            let d = if win::shift() { -1 } else { 1 }; let i = self.order.iter().position(|x| *x == id).map_or(if d > 0 { 0 } else { n - 1 }, |i| (i as isize + d).rem_euclid(n));
            let next = self.order[i as usize]; self.set_focus(Some(c), next); if (MAXSCROLL..=TEMPLATE).contains(&next) { self.f[(next - MAXSCROLL) as usize].all(); }
            if let Some(q) = self.ui.rect_of(next) { let v = self.ext[self.tab].0; if q.y <= v.y || q.bottom() >= v.bottom() { self.scroll_to(self.off[self.tab] + q.center().y - v.center().y); } } else { let e = self.ext[self.tab].1; self.scroll_to(if d > 0 && i > 0 { e } else { 0. }); }
        } else if (MAXSCROLL..=TEMPLATE).contains(&id) {
            if vk == 0x0D && id == MAXSCROLL { self.commit(); } else { match self.f[(id - MAXSCROLL) as usize].key(vk, None) { Ed::No => return false, Ed::Changed if id == TEMPLATE => self.template_changed(), _ => {} } }
        } else if (AFTER..=TOASTTIME).contains(&id) &&(vk == 0x26 || vk == 0x28) {
            let (v, i) = choices(id, &self.langs); let i = i.unwrap_or(0); let j = if vk == 0x26 { i.saturating_sub(1) } else { (i + 1).min(v.len() - 1) }; if i != j { choose(id, v[j].0.clone()); }
        } else if vk == 0x20 && matches!(id, CHECK..=HIST | AUTOUP | 42..=44) { self.toggle(id); } else { return false; }
        c.redraw(); true
    }
}

impl Win for Prefs {
    fn paint(&mut self, c: &Rc<Core>, p: &P) {
        let k = c.k.get(); p.set(k, 0., 0.); let (w, h) = (c.size.get().0 as f64 / k, c.size.get().1 as f64 / k);
        p.clear(th().bg); self.ui.begin(); self.order.clear();
        match self.tab { 0 => self.general(c, p, w, h), 1 => self.keys(c, p, w, h), 2 => self.save_page(c, p, w, h), 3 => self.ocr_page(c, p, w, h), _ => self.about(p, w) }
        self.tabs(p, w);
    }
    fn ev(&mut self, c: &Rc<Core>, e: &Ev) -> bool {
        match self.ui.ev(c, e) {
            Out::Down(id, n) => match id {
                AFTER..=TOASTTIME => { self.set_focus(Some(c), id); if std::mem::take(&mut self.skip) != id { self.drop_menu(c, id); } }
                MAXSCROLL..=TEMPLATE => { self.set_focus(Some(c), id); self.field_mouse(id, true, n); if n == 1 { self.drag = id; } c.redraw(); }
                BAR => self.grab = Some(self.ui.mouse.y - self.thumb().y),
                _ => {}
            },
            Out::Click(id) => { self.click(c, id); c.redraw(); }
            _ => {}
        }
        match e {
            Ev::Move(_) => {
                if let Some(g) = self.grab { let (v, ext) = self.ext[self.tab]; let free = v.h - self.thumb().h; if free > 0. { self.scroll_to((self.ui.mouse.y - g - v.y) / free * (ext - v.h)); c.redraw(); } }
                else if self.drag != 0 { self.field_mouse(self.drag, false, 1); c.redraw(); }
            }
            Ev::Up { .. } => { self.grab = None; self.drag = 0; }
            Ev::Wheel { d, p } => { let q = *p / c.k.get(); if self.ext[self.tab].0.has(q) { self.scroll_to(self.off[self.tab] - d / 120. * 48.); c.redraw(); } }
            Ev::Key { vk, down, rep } => { if self.rec.is_some() { self.record_key(*vk, *down, *rep); c.redraw(); return true; } return *down && !win::alt() && self.key(c, *vk); }
            Ev::Char(u) => { if (MAXSCROLL..=TEMPLATE).contains(&self.focus) { if self.f[(self.focus - MAXSCROLL) as usize].ch(*u) == Ed::Changed && self.focus == TEMPLATE { self.template_changed(); } c.redraw(); } }
            Ev::Timer(1) => c.redraw(),
            Ev::Active(false) => { self.grab = None; self.drag = 0; self.stop_rec(); if self.focus == MAXSCROLL { self.commit(); } c.redraw(); }
            // Açık listenin kutusuna tıklamak yalnız listeyi kapatır (tık menüden önce buraya etkinleştirme getirir)
            Ev::Active(true) => {
                self.skip = 0;
                if self.menu.take().is_some_and(|m| m.alive()) && win::key_async(1) { let (x, y) = win::cursor(); let (ox, oy) = c.to_screen(pt(0., 0.)); let id = self.ui.at(pt((x - ox) as f64, (y - oy) as f64) / c.k.get()); if (AFTER..=TOASTTIME).contains(&id) { self.skip = id; } }
            }
            Ev::Close => { self.commit(); return false; }
            Ev::Destroyed => { self.commit(); self.stop_rec(); self.menu = None; CUR.with_borrow_mut(|w| *w = None); }
            _ => return false,
        }
        true
    }
}
