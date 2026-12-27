//! İşçi süreç: yakalama komutları, düzenleyici geçmişi, bildirimli eylemler. Görünen pencere kalmayınca oturumu diske bırakıp kapanır.
use crate::{ai, canvas::DocRef, daemon, doc::Doc, editor, geom::*, ocr, output, overlay::{self, Mode}, scroll, session, settings, toast, update, ui::{menu, mi, sep, Mi}, win::*};
use std::{cell::{Cell, RefCell}, path::Path, rc::Rc};
use windows::core::*;
use windows::Win32::{Foundation::*, System::{DataExchange::COPYDATASTRUCT, Registry::*, Threading::*}, UI::WindowsAndMessaging::*};

struct Slot { id: u64, doc: Option<DocRef>, saved: bool }
#[derive(Default)] struct App { hist: Vec<Slot>, cur: i32, area: Option<IR>, loaded: bool, lock: Option<HANDLE>, win: Option<HWND> }
thread_local! { static A: RefCell<App> = RefCell::new(App { cur: -1, ..Default::default() }); static BUSY: Cell<bool> = const { Cell::new(false) }; pub static KEEP: Cell<bool> = const { Cell::new(false) }; static GONE: Cell<bool> = const { Cell::new(false) }; }
const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");

// ---- Yaşam döngüsü ----
/// `Vizor.exe --is <komut>`: komutu çalıştırır, işi bitince kapanır.
pub fn worker(cmd: &str) {
    unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe { match m {
        WM_COPYDATA => { if let Some(s) = daemon::text_of(l) { defer(move || command(&s)); } LRESULT(1) } WM_CLOSE => { GONE.set(true); update::apply_on_quit(); session::wipe(); PostQuitMessage(0); LRESULT(0) } _ => DefWindowProcW(h, m, w, l),
    } } }
    unsafe { let _ = windows::Win32::System::Ole::OleInitialize(None); } reg_class(w!("Vizor.Is"), Some(wp), Default::default()); let h = unsafe { CreateWindowExW(Default::default(), w!("Vizor.Is"), None, Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(inst()), None) }.ok(); A.with_borrow_mut(|a| a.win = h);
    seed_ids(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64)); let c = cmd.to_string(); defer(move || command(&c)); crate::win::run();
}
/// Önceki oturumu ilk gerektiğinde açar. Kapanmakta olan önceki işçi yazmayı bitirene kadar bekler.
fn session() {
    if A.with_borrow_mut(|a| std::mem::replace(&mut a.loaded, true)) || KEEP.get() { return; }
    let lock = unsafe { CreateMutexW(None, false, w!("Local\\Vizor.Oturum")) }.ok(); if let Some(l) = lock { unsafe { WaitForSingleObject(l, 5000); } } let ix = session::index(); editor::clip_set(ix.clip); A.with_borrow_mut(|a| { a.lock = lock; a.area = a.area.or(ix.area); let new = std::mem::take(&mut a.hist); a.cur = if new.is_empty() { ix.cur } else { (ix.docs.len() + new.len()) as i32 - 1 }; a.hist = ix.docs.iter().map(|&id| Slot { id, doc: None, saved: true }).collect(); a.hist.extend(new); });
}
pub fn check_exit() {
    if KEEP.get() || GONE.get() || BUSY.get() || any_visible() || pending() { return; } let renewed = update::apply(); if renewed == Some(false) { return; } GONE.set(true);
    // Önce pencere kapanır: bundan sonra gelen komut yeni bir işçiye gider
    if let Some(h) = A.with_borrow_mut(|a| a.win.take()) { unsafe { let _ = DestroyWindow(h); } } editor::with(|e, _| e.cv.end_text(true)); let (loaded, slots) = A.with_borrow_mut(|a| (a.loaded, std::mem::take(&mut a.hist)));
    if loaded { for s in &slots { if let Some(d) = &s.doc { if !s.saved { session::save_doc(s.id, &d.borrow()); } } } let ix = A.with_borrow(|a| session::Index { docs: slots.iter().map(|s| s.id).collect(), cur: a.cur, clip: editor::clip_get(), area: a.area }); session::save_index(&ix); session::sweep(&ix); } if renewed.is_some() { update::renew(); } unsafe { PostQuitMessage(0); }
}
fn command(s: &str) { if let Some(f) = s.strip_prefix("open:") { open_file(Path::new(f)) } else if s == "tray" { tray_menu() } else if s == "hello" { hello() } else if s == "clash" { clash() } else if s == "autoupdate" { update::auto() } else if s == "yenilendi" { update::welcome() } else { run(s) } }
fn hello() { let h = |i: &str| settings::with(|s| s.hotkeys.get(i).cloned().unwrap_or_default()); toast::show("Vizor çalışıyor", &format!("Alan seç: {}   •   Tam ekran: {}\nTüm komutlar saatin yanındaki simgede.", h("area"), h("full")), vec![]); if hotkey_errors() != 0 { clash(); } }
fn clash() { let m = hotkey_errors(); if m == 0 { return; } let l: Vec<_> = settings::COMMANDS.iter().enumerate().filter(|(i, _)| (m | m >> 16) >> i & 1 == 1).map(|(_, c)| c.1).collect(); toast::show("Bazı kısayollar kullanımda", &format!("{} kısayolunu başka bir uygulama kullanıyor.", l.join(", ")), vec![("Ayarlar".into(), Rc::new(crate::prefs::open))]); }

// ---- Komutlar ----
pub fn busy() -> bool { BUSY.get() }
pub fn run(id: &str) { let id = id.to_string(); defer(move || { if BUSY.get() { return; } exec(&id); BUSY.set(false); }); }
/// Menü ya da tepsi kapanıp görüntüye girmesin.
fn later(id: &'static str) { after(220, move || run(id)); }
fn exec(id: &str) {
    match id { "reopen" => return show_editor(), "clipboard" => return match output::read_clipboard() { Some(i) => open_editor(i, None), None => toast::show("Panoda görsel yok", "", vec![]) }, "settings" => return crate::prefs::open(), "history" => return crate::library::open(), "quit" => { daemon::post(WM_CLOSE); return; } _ if !settings::COMMANDS.iter().any(|c| c.0 == id) && id != "add" => return, _ => {} }
    BUSY.set(true); let ed = editor::get(); let was = ed.as_ref().is_some_and(|e| e.c.visible() && unsafe { !IsIconic(e.c.hwnd).as_bool() }); let back = || if was { if let Some(e) = editor::get() { e.c.show(true); e.c.activate(); } }; if was { ed.unwrap().c.hide(); flush(); sleep(90); }
    if id == "delayed" { for i in (1..=3).rev() { toast::show(&format!("{i}…"), "", vec![]); sleep(1000); } } if toast::hide() { flush(); sleep(50); }
    if id == "repeat" { session(); } let shot = Rc::new(Shot::take()); let cur = cursor(); let last = A.with_borrow(|a| a.area);
    if id == "measure" { // Tıklama ölçüyü panoya kopyalar; Shift+tekerlekle değişen tolerans sonraki sefere kalır
        let q = overlay::pick(shot, Mode::Measure, "Renk ölçümü  •  Shift+tekerlek: tolerans  •  Tıkla: ölçüyü kopyala  •  L: büyüteç  •  Esc: çık"); settings::save(); back();
        if let Some(q) = q { let t = format!("{} × {}", q.w, q.h); output::copy_text(&t); toast::show("Ölçü kopyalandı", &format!("{t} px"), vec![]); } return;
    }
    let q = match (id, last, shot.active) {
        ("full" | "delayed", ..) => Some(mon_at(cur.0 as f64, cur.1 as f64).b), ("repeat", Some(q), _) => Some(q), ("activewindow", _, Some(q)) => Some(q), ("window", ..) => overlay::pick(shot.clone(), Mode::Window, "Yakalanacak pencereye tıkla  •  Esc: vazgeç"),
        _ => overlay::pick(shot.clone(), Mode::Area, match id { "ocr" => "Metni tanınacak alanı seç", "search" => "Görsel aranacak alanı seç", "ai" => "Yapay zekaya sorulacak alanı seç", "scroll" => "Kaydırılacak alanı seç", "scrollmanual" => "Alanı seç, sonra kendin kaydır", _ => "Sürükle: alan  •  Tıkla: pencere  •  L: büyüteç  •  Z: yakınlaş  •  Enter: tüm ekran" }),
    };
    let Some(q) = q else { back(); return }; if matches!(id, "area" | "repeat") { A.with_borrow_mut(|a| a.area = Some(q)); session(); }
    if matches!(id, "scroll" | "scrollmanual") { drop(shot); if let Some(i) = scroll::run(q, id == "scroll", Rc::new(Cell::new(false))) { remember(&i, q); open_editor(i, Some(q)); } return; }
    let img = shot.crop(q); drop(shot); if id == "ocr" { back(); run_ocr(img); return; } if id == "search" { back(); run_search(img); return; } if id == "ai" { back(); run_ai(img, None); return; } remember(&img, q);
    if id == "add" && editor::with(|e, _| { if e.cv.doc.is_some() { e.cv.add_image(img.clone(), true); true } else { false } }) == Some(true) { show_editor_at(); return; }
    if settings::with(|s| s.auto_copy) { output::copy_image(&img); } if settings::with(|s| s.auto_save) { save_image(&img, false, HWND::default()); } if matches!(id, "area" | "repeat") && settings::with(|s| s.after_area == "thumbnail") { crate::thumb::open(img, cur.0, cur.1); return; } open_editor(img, Some(q));
}

/// Açıksa kalıcı geçmişe ekler; kapalıyken pencere adına bile bakmaz.
fn remember(i: &Img, q: IR) { if settings::with(|s| s.keep_history) { let (app, title) = label_at(q); crate::library::add(i.clone(), app, title); } else { crate::library::expire(settings::with(|s| s.history_days)); } }

// ---- Düzenleyici ve geçmiş ----
pub fn open_editor(i: Img, at: Option<IR>) { open_doc(Doc::new(i), at) }
fn open_doc(d: Doc, at: Option<IR>) {
    session(); let (w, h) = (d.raster.w, d.raster.h); let d: DocRef = Rc::new(RefCell::new(d)); let id = crate::doc::rand(); A.with_borrow_mut(|a| { a.hist.push(Slot { id, doc: Some(d.clone()), saved: false }); while a.hist.len() > 12 { a.hist.remove(0); } a.cur = a.hist.len() as i32 - 1; });
    let e = editor::create(); size(&e.c, w, h, at); editor::with(|e, _| e.load(d)); show_editor_at(); park();
}
/// Etkin olmayan belgeleri diske taşır: bellekte yalnız ekrandaki kalır.
fn park() {
    if KEEP.get() { return; } let v: Vec<(u64, Doc)> = A.with_borrow(|a| a.hist.iter().enumerate().filter(|(i, s)| *i as i32 != a.cur && s.doc.is_some()).map(|(_, s)| (s.id, s.doc.as_ref().unwrap().borrow().clone())).collect());
    for (id, d) in v { bg(move || session::save_doc(id, &d), move |_| A.with_borrow_mut(|a| { let c = a.cur; if let Some((_, s)) = a.hist.iter_mut().enumerate().find(|(i, s)| s.id == id && *i as i32 != c) { s.doc = None; s.saved = true; } })); }
}
pub fn history(d: i32) {
    session(); let n = A.with_borrow(|a| { let n = a.cur + d; (n >= 0 && (n as usize) < a.hist.len()).then_some(n as usize) }); let Some(n) = n else { toast::show(if d < 0 { "Daha eski görüntü yok" } else { "Daha yeni görüntü yok" }, "", vec![]); return };
    let Some(doc) = doc_at(n) else { A.with_borrow_mut(|a| { a.hist.remove(n); a.cur = a.cur.min(a.hist.len() as i32 - 1); }); toast::show("Hata: görüntü açılamadı", "", vec![]); return }; A.with_borrow_mut(|a| a.cur = n as i32);
    if editor::get().is_none() { let (w, h) = { let d = doc.borrow(); (d.raster.w, d.raster.h) }; let e = editor::create(); size(&e.c, w, h, None); } editor::with(|e, _| e.load(doc)); show_editor_at(); park();
}
fn doc_at(n: usize) -> Option<DocRef> { let (id, d) = A.with_borrow(|a| (a.hist[n].id, a.hist[n].doc.clone())); let d = match d { Some(d) => d, None => Rc::new(RefCell::new(session::load_doc(id)?)) }; A.with_borrow_mut(|a| { a.hist[n].doc = Some(d.clone()); a.hist[n].saved = false; }); Some(d) }
fn size(c: &Core, dw: i32, dh: i32, at: Option<IR>) {
    let m = at.map_or_else(mon_cursor, |a| mon_at((a.x + a.w / 2) as f64, (a.y + a.h / 2) as f64)); let k = m.k; if c.maximized() { unsafe { let _ = ShowWindow(c.hwnd, SW_RESTORE); } } let f = |v: i32, pad: f64, min: f64, max: i32| (v as f64 + pad * k).clamp(min * k, (max as f64 * 0.9).max(min * k)) as i32; let (w, h) = (f(dw, 60., 1080., m.work.w).min(m.work.w), f(dh, 110., 560., m.work.h).min(m.work.h));
    c.place(ir(m.work.x + (m.work.w - w) / 2, m.work.y + (m.work.h - h) / 2, w, h), false);
}
fn show_editor() {
    if editor::get().is_some_and(|e| e.b.borrow().cv.doc.is_some()) { return show_editor_at(); } session(); let n = A.with_borrow(|a| a.cur.min(a.hist.len() as i32 - 1)); if n >= 0 { A.with_borrow_mut(|a| a.cur = n); return history(0); }
    toast::show("Henüz görüntü yok", &format!("Alan seçmek için {}", settings::with(|s| s.hotkeys.get("area").cloned().unwrap_or_default())), vec![]);
}
fn show_editor_at() { if let Some(e) = editor::get() { unsafe { if IsIconic(e.c.hwnd).as_bool() { let _ = ShowWindow(e.c.hwnd, SW_RESTORE); } } e.c.show(true); e.c.activate(); editor::with(|e, _| e.cv.fit()); } }
pub fn after_export() { if settings::with(|s| s.hide_after_export) { if let Some(e) = editor::get() { e.c.hide(); } } }
pub fn open_file(p: &Path) { match output::load_file(p) { Ok(i) => { let mut d = Doc::new(i); d.source = Some(p.display().to_string()); open_doc(d, None); } Err(e) => toast::show("Hata: dosya açılamadı", &e, vec![]) } }
pub fn open_dialog() { let h = editor::get().filter(|e| e.c.visible()).map_or(HWND::default(), |e| e.c.hwnd); BUSY.set(true); let f = output::open_dialog(h); BUSY.set(false); if let Some(f) = f { open_file(&f); } }

// ---- Bildirimli eylemler ----
pub fn new_name() -> String { settings::file_name(&settings::with(|s| s.template.clone()), unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }) }
/// Kaydeder ve bildirim gösterir; kaydedildiyse true.
pub fn save_image(i: &Raster, ask: bool, owner: HWND) -> bool {
    let s = settings::cur(); let f = if ask { let b = BUSY.replace(true); let f = output::save_as(i, owner, &s.folder, &new_name()); BUSY.set(b); f } else { output::save(i, &s.folder, &new_name(), &s.format).map(Some) };
    match f { Ok(None) => false, Ok(Some(f)) => { let g = f.clone(); toast::show("Kaydedildi", &f.display().to_string(), vec![("Klasörde göster".into(), Rc::new(move || output::reveal(&g)))]); true } Err(e) => { toast::show("Hata: kaydedilemedi", &e, vec![]); false } }
}
pub fn copy_toast(i: &Raster) { toast::show(if output::copy_image(i) { "Kopyalandı" } else { "Hata: pano kullanılamıyor" }, "", vec![]); }
pub fn pin(i: Img, x: i32, y: i32) { crate::pin::open(i, x, y); }
pub fn run_search(i: Img) {
    match crate::search::open(&i, &settings::with(|s| s.search_engine.clone())) { Ok(_) => { daemon::post(daemon::SWEEP); toast::show("Görsel arama tarayıcıda açılıyor", "Sonuç gelmezse görseli kopyalayıp arama sayfasına yapıştırabilirsin.", vec![("Görseli kopyala".into(), Rc::new(move || { output::copy_image(&i); }))]); } Err(e) => toast::show("Hata: görsel arama açılamadı", &e, vec![]) }
}
/// Görüntüyü yapay zeka sohbetinde açar. `service` boşsa ayarlardaki hizmet.
pub fn run_ai(i: Img, service: Option<&'static str>) {
    let id = service.map_or_else(|| settings::with(|s| s.ai_service.clone()), String::from); let (n, url) = (ai::name(&id), ai::url(&id)); if !output::copy_image(&i) { toast::show("Hata: pano meşgul", "Tekrar dene.", vec![]); return; }
    if id == "opencode" && !ai::opencode_up() { toast::show("OpenCode çalışmıyor", "Görüntü panoda. OpenCode başlatılsın mı?", vec![("Başlat".into(), Rc::new(move || { let b = ai::before(); if !output::copy_image(&i) { return; } match ai::opencode_start() { Ok(_) => paste_into(n, url, b, 90), Err(e) => toast::show("Hata: OpenCode başlatılamadı", &e, vec![]) } }))]); return; }
    let b = ai::before(); match output::open_url(url) { Ok(_) => { toast::show(&format!("{n} açılıyor"), "Görüntü mesaj kutusuna yapıştırılacak.", vec![]); paste_into(n, url, b, 40); } Err(e) => toast::show("Hata: tarayıcı açılamadı", &e, vec![]) }
}
fn paste_into(n: &'static str, url: &'static str, b: ai::Before, secs: u64) { let seq = ai::clip_seq(); bg(move || ai::paste_when_ready(url, b, seq, std::time::Duration::from_secs(secs)), move |ok| if !ok && ai::clip_seq() == seq { toast::show(&format!("{n} yazı kutusu bulunamadı"), "Görüntü panoda: kutuya tıklayıp Ctrl+V bas.", vec![]); }); }
pub fn run_ocr(i: Img) {
    let s = settings::cur(); bg(move || ocr::read(&i, &s.ocr_language, s.ocr_join_lines), |x| { match x {
        Ok((t, _)) if t.is_empty() => toast::show("Metin bulunamadı", "", vec![]),
        Ok((t, code)) => { output::copy_text(&t); let mut b: toast::Buttons = vec![]; if !code && t.contains('\n') { let t = t.clone(); b.push(("Satır sonlarını kaldır".into(), Rc::new(move || { output::copy_text(&ocr::join(&t)); toast::show("Tek paragraf olarak kopyalandı", "", vec![]); }))); } if is_url(&t) { let t = t.trim().to_string(); b.push(("Bağlantıyı aç".into(), Rc::new(move || { let _ = output::open_url(&t); }))); } toast::show(if code { "Kod okundu ve kopyalandı" } else { "Metin kopyalandı" }, &t, b); }
        Err(e) => toast::show("Hata: metin tanınamadı", &e, vec![("Ayarlar".into(), Rc::new(crate::prefs::open))]),
    } });
}
/// Yalnız tek parça http/https adresleri: kod içeriği güvenilmez, başka şema çalıştırılmaz.
pub fn is_url(t: &str) -> bool { let t = t.trim(); let l = t.to_ascii_lowercase(); (l.starts_with("http://") || l.starts_with("https://")) && l.split("//").nth(1).is_some_and(|h| !h.is_empty() && !h.starts_with('/')) && !t.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '<' | '>')) }

// ---- Arka plan süreciyle ----
/// Kısayolları yeniden kaydeder; kaydedilemeyen komutların COMMANDS sırasına göre bit maskesi döner.
pub fn reload_hotkeys() -> u32 { daemon::ask(daemon::RELOAD, 0) }
pub fn hotkey_errors() -> u32 { daemon::ask(daemon::ERRORS, 0) }
pub fn suspend_hotkeys(on: bool) { daemon::ask(daemon::SUSPEND, on as usize); }
pub fn autostart() -> bool { let mut n = 0u32; unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN_KEY, w!("Vizor"), RRF_RT_REG_SZ, None, None, Some(&mut n)).is_ok() } }
pub fn set_autostart(on: bool) { unsafe { if on { let s: Vec<u16> = format!("\"{}\" --quiet\0", std::env::current_exe().unwrap_or_default().display()).encode_utf16().collect(); let _ = RegSetKeyValueW(HKEY_CURRENT_USER, RUN_KEY, w!("Vizor"), REG_SZ.0, Some(s.as_ptr() as _), s.len() as u32 * 2); } else { let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, w!("Vizor")); } } }

fn tray_menu() {
    let k = |i: &str| settings::with(|s| s.hotkeys.get(i).cloned().unwrap_or_default()); let m = |t: &str, ic: &'static str, id: &'static str| -> Mi { mi(t, ic, &k(id), move || later(id)) }; let (x, y) = cursor();
    let more = mi("Diğer", "more", "", || {}).sub(vec![m("Son alanı tekrarla", "", "repeat"), m("Etkin pencereyi yakala", "", "activewindow"), m("Pencere seç", "", "window"), m("3 sn gecikmeli yakala", "", "delayed"), m("Elle kaydırmalı yakala", "", "scrollmanual"), sep(), mi("Dosya aç…", "", "", open_dialog), m("Panodan yükle", "paste", "clipboard")]);
    let mut v = vec![m("Düzenleyiciyi aç", "edit", "reopen"), sep(), m("Tam ekran yakala", "max", "full"), m("Alan yakala", "crop", "area"), m("Kaydırmalı yakala", "save", "scroll"), m("Metin / QR tanı", "ocr", "ocr"), m("Görsel ara", "search", "search"), m("Ekranda piksel ölç", "Ruler", "measure"), m("Yapay zekaya sor", "ai", "ai"), more, sep(),
        mi("Önceki görüntü", "undo", "", || history(if editor::get().is_some_and(|e| e.c.visible()) { -1 } else { 0 })), m("Geçmiş", "history", "history"), mi("Ayarlar", "gear", "", crate::prefs::open), mi("Çıkış", "close", "", || run("quit"))];
    if let Some(n) = update::available() { v.splice(0..0, [mi(&format!("Vizor {} sürümüne güncelle", update::name(n)), "", "", update::install), sep()]); } menu(v, ir(x, y, 0, 0), None);
}
pub fn data(s: &str) -> (Vec<u16>, COPYDATASTRUCT) { let v: Vec<u16> = s.encode_utf16().collect(); let c = COPYDATASTRUCT { dwData: 0x565A, cbData: v.len() as u32 * 2, lpData: v.as_ptr() as _ }; (v, c) }
