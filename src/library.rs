//! Kalıcı yakalama geçmişi: diskteki depo ve "Geçmiş" penceresi.
//! Her yakalama `<no>.png` (tam), `<no>.jpg` (küçük resim) ve `liste.jsonl` içinde bir satırdır; `no` Unix zamanıdır (ms).
//! Dosyaları değiştiren her iş `Local\Vizor.Gecmis` kilidini tutar (arka plan süreciyle işçiler aynı klasörü kullanır).
use crate::{app, geom::*, gfx::*, output, settings, theme::th, toast, ui::*, win::{self, Core, Ev, Opt, Win, Wnd}};
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, collections::{HashMap, HashSet}, fs, io::{Read, Seek, SeekFrom, Write}, path::PathBuf, rc::Rc, time::{Duration, SystemTime, UNIX_EPOCH}};
use windows::core::w;
use windows::Win32::{Foundation::{CloseHandle, FILETIME, HANDLE, RECT, SYSTEMTIME, WAIT_ABANDONED, WAIT_OBJECT_0}, System::{Com::*, SystemInformation::GetLocalTime, Threading::*, Time::*}, UI::{HiDpi::AdjustWindowRectExForDpi, WindowsAndMessaging::*}};

pub const CAP: u64 = 1 << 30;
const THUMB: (f64, f64) = (320., 200.);
const DAY_MS: u64 = 86_400_000;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Item { pub id: u64, pub w: i32, pub h: i32, pub app: String, pub title: String, pub bytes: u64 }

// ---------------------------------------------------------------- Depo

pub fn dir() -> PathBuf { let mut p = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()); p.push(if settings::READ_ONLY.load(std::sync::atomic::Ordering::Relaxed) { "Vizor\\gecmis-sinama" } else { "Vizor\\gecmis" }); p }
fn png(id: u64) -> PathBuf { dir().join(format!("{id}.png")) }
fn jpg(id: u64) -> PathBuf { dir().join(format!("{id}.jpg")) }
fn index() -> PathBuf { dir().join("liste.jsonl") }
fn now_ms() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }

struct Lock(HANDLE);
impl Drop for Lock { fn drop(&mut self) { unsafe { let _ = ReleaseMutex(self.0); let _ = CloseHandle(self.0); } } }
fn lock() -> Option<Lock> {
    unsafe {
        let h = CreateMutexW(None, false, w!("Local\\Vizor.Gecmis")).ok()?;
        // Sahibi ölen kilit de bizimdir: liste satır satır okunduğu için yarım yazım zarar vermez
        let r = WaitForSingleObject(h, 5000); if r == WAIT_OBJECT_0 || r == WAIT_ABANDONED { Some(Lock(h)) } else { let _ = CloseHandle(h); None }
    }
}

/// (kayıtlar, dosyadaki satır sayısı). Okunamayan satırlar atlanır; dosya okunamıyorsa None (yoksa boş liste).
fn read() -> Option<(Vec<Item>, usize)> {
    let b = match fs::read(index()) { Ok(b) => b, Err(e) if e.kind() == std::io::ErrorKind::NotFound => vec![], Err(_) => return None };
    let lines: Vec<&[u8]> = b.split(|c| *c == b'\n').filter(|l| !l.is_empty()).collect();
    Some((lines.iter().filter_map(|l| serde_json::from_slice(l).ok()).collect(), lines.len()))
}
/// Listeyi atomik olarak yeniden yazar.
fn write(v: &[Item]) -> bool {
    let mut b = vec![]; for i in v { if serde_json::to_writer(&mut b, i).is_ok() { b.push(b'\n'); } }
    let t = index().with_extension("jsonl.tmp"); fs::write(&t, b).is_ok() && fs::rename(&t, index()).is_ok()
}
fn append(i: &Item) -> std::io::Result<()> {
    let mut f = fs::OpenOptions::new().create(true).read(true).append(true).open(index())?;
    let mut line = serde_json::to_vec(i)?; line.push(b'\n');
    // Yarım kalmış son satıra eklenip onunla birlikte bozulmasın
    if f.metadata()?.len() > 0 { let mut last = [0u8]; f.seek(SeekFrom::End(-1))?; f.read_exact(&mut last)?; if last[0] != b'\n' { line.insert(0, b'\n'); } }
    f.write_all(&line)
}

/// Görüntüyü en-boy oranını koruyarak `mw`×`mh` içine küçültür (büyütmez). Kaynağın kopyası çıkarılmaz.
fn shrink(i: &Raster, mw: f64, mh: f64) -> Img {
    let z = (mw / i.w as f64).min(mh / i.h as f64).min(1.); let f = |v: i32| ((v as f64 * z + 1e-6) as i32).max(1);
    let (w, h) = (f(i.w), f(i.h)); let mut px = crate::pixels::scale_view(i, z, 0., 0., ir(0, 0, w, h));
    // scale_view alfayla çarpılmış verir; JPEG için beyaz zemine oturtulur
    for p in px.chunks_exact_mut(4) { let a = p[3]; if a != 255 { for c in &mut p[..3] { *c = c.saturating_add(255 - a); } p[3] = 255; } }
    Raster::new(w, h, px)
}

/// Arka plan iş parçacığında WIC için.
struct Com(bool);
impl Com { fn new() -> Com { Com(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok() }) } }
impl Drop for Com { fn drop(&mut self) { if self.0 { unsafe { CoUninitialize() } } } }

/// Geçmiş kapatılmış olsa da eldeki kayıtların süresi dolunca silinmesi sürer. Klasör yoksa hiçbir şey yapmaz.
pub fn expire(days: i32) { if days > 0 && index().exists() { win::bg(move || { unsafe { let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL); } prune(days, CAP); }, |_| {}); } }
/// Hemen döner; kodlama ve temizlik arka planda, düşük öncelikle yapılır.
pub fn add(i: Img, app: String, title: String) {
    let (on, days) = settings::with(|s| (s.keep_history, s.history_days)); if !on { expire(days); return; }
    win::bg(move || {
        unsafe { let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL); }
        let _com = Com::new(); add_now(&i, &app, &title); drop(i); prune(days, CAP);
    }, |_| {});
}
pub fn add_now(i: &Raster, app: &str, title: &str) -> Option<u64> { add_at(i, app, title, now_ms()) }
/// `at`: yakalama zamanı (Unix ms); doluysa boş numaraya kadar artırılır.
pub fn add_at(i: &Raster, app: &str, title: &str, at: u64) -> Option<u64> {
    // Uzun süren kodlama kilidin dışında
    let full = output::png(i).ok()?; let small = output::jpg(&shrink(i, THUMB.0, THUMB.1), 85).ok()?;
    let _l = lock()?; fs::create_dir_all(dir()).ok()?;
    let mut id = at; while png(id).exists() { id += 1; }
    let item = Item { id, w: i.w, h: i.h, app: app.into(), title: title.into(), bytes: (full.len() + small.len()) as u64 };
    if fs::write(png(id), full).and_then(|_| fs::write(jpg(id), small)).and_then(|_| append(&item)).is_err() { let _ = fs::remove_file(png(id)); let _ = fs::remove_file(jpg(id)); return None; }
    Some(id)
}

/// Klasördeki png numaraları (tek dizin taraması; kayıt başına dosya sorgusu yapılmaz).
fn pngs() -> HashSet<u64> { fs::read_dir(dir()).map(|d| d.flatten().filter_map(|e| e.file_name().to_str()?.strip_suffix(".png")?.parse().ok()).collect()).unwrap_or_default() }
fn newest_first(mut v: Vec<Item>) -> Vec<Item> { v.sort_unstable_by(|a, b| b.id.cmp(&a.id)); v }

/// En yeni başta; yalnız png'si duranlar.
pub fn list() -> Vec<Item> {
    let _l = lock(); let Some((mut v, _)) = read() else { return vec![] };
    if !v.is_empty() { let have = pngs(); v.retain(|i| have.contains(&i.id)); }
    newest_first(v)
}

fn delete(id: u64) { let _ = fs::remove_file(png(id)); let _ = fs::remove_file(jpg(id)); }
pub fn remove(id: u64) {
    let Some(_l) = lock() else { return }; let Some((mut v, _)) = read() else { return };
    delete(id); v.retain(|i| i.id != id); write(&v);
}
pub fn clear() {
    let Some(_l) = lock() else { return }; let Ok(d) = fs::read_dir(dir()) else { return };
    for e in d.flatten() { let n = e.file_name(); let n = n.to_string_lossy(); if n.starts_with("liste.jsonl") || n.split_once('.').is_some_and(|(s, x)| matches!(x, "png" | "jpg") && s.parse::<u64>().is_ok()) { let _ = fs::remove_file(e.path()); } }
}

/// `days` günden eskileri (0: hiçbiri), sonra toplam `cap`i aşmayana dek en eskileri siler; sahipsiz resimleri temizler.
pub fn prune(days: i32, cap: u64) { sweep(days, cap); }
/// `prune`un kendisi; kalanları (en yeni başta) döndürür, böylece pencere listeyi bir kez okur.
fn sweep(days: i32, cap: u64) -> Vec<Item> {
    let Some(_l) = lock() else { return vec![] };
    // Liste okunamıyorsa hiçbir şey silinmez: her dosya sahipsiz görünürdü
    let Some((all, lines)) = read() else { return vec![] };
    let files: Vec<_> = fs::read_dir(dir()).map(|d| d.flatten().collect()).unwrap_or_default();
    let have: HashSet<u64> = files.iter().filter_map(|e| e.file_name().to_str()?.strip_suffix(".png")?.parse().ok()).collect();
    let cut = if days > 0 { now_ms().saturating_sub(days as u64 * DAY_MS) } else { 0 };
    let (mut keep, mut total, mut full, mut gone) = (vec![], 0u64, false, HashSet::new());
    for i in newest_first(all) {
        full |= total.saturating_add(i.bytes) > cap;
        if !full && i.id >= cut && have.contains(&i.id) { total += i.bytes; keep.push(i); } else { delete(i.id); gone.insert(i.id); }
    }
    let ids: HashSet<u64> = keep.iter().map(|i| i.id).collect(); let old = SystemTime::now() - Duration::from_secs(600);
    for e in &files {
        let n = e.file_name(); let Some((s, x)) = n.to_str().and_then(|n| n.split_once('.')) else { continue }; let Ok(id) = s.parse::<u64>() else { continue };
        if matches!(x, "png" | "jpg") && !ids.contains(&id) && !gone.contains(&id) && e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t < old) { let _ = fs::remove_file(e.path()); }
    }
    if keep.len() != lines { write(&keep); }
    keep
}

// ---------------------------------------------------------------- Tarih ve arama

fn local(ms: u64) -> SYSTEMTIME {
    let v = ms * 10_000 + 116_444_736_000_000_000; let ft = FILETIME { dwLowDateTime: v as u32, dwHighDateTime: (v >> 32) as u32 };
    let (mut u, mut l) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe { let _ = FileTimeToSystemTime(&ft, &mut u); if SystemTimeToTzSpecificLocalTime(None, &u, &mut l).is_err() { l = u; } } l
}
/// Takvim gününün sıra numarası (gruplama ve "Dün" için).
fn day_no(t: &SYSTEMTIME) -> i64 { let (m, d) = (t.wMonth as i64, t.wDay as i64); let y = t.wYear as i64 - (m <= 2) as i64; y * 365 + y / 4 - y / 100 + y / 400 + (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d }
/// Büyük/küçük harf farkını siler; İ, I, ı, i aynı sayılır.
fn fold(s: &str) -> String { s.chars().filter(|c| *c != '\u{307}').flat_map(|c| if matches!(c, 'İ' | 'I' | 'ı') { 'i'.to_lowercase() } else { c.to_lowercase() }).collect() }
fn haystack(i: &Item, t: SYSTEMTIME) -> String { fold(&format!("{}\n{}\n{} {:02}:{:02} {}", i.app, i.title, settings::file_name("%d.%m.%Y", t), t.wHour, t.wMinute, settings::file_name("%B %A", t))) }
fn found(hay: &str, q: &str) -> bool { q.split_whitespace().all(|t| hay.contains(t)) }
/// Boşlukla ayrılan her sözcük uygulamada, başlıkta ya da tarih/saat yazısında geçmeli.
pub fn matches(i: &Item, q: &str) -> bool { found(&haystack(i, local(i.id)), &fold(q)) }

fn size_text(b: u64) -> String {
    let mb = b as f64 / (1 << 20) as f64;
    if b == 0 { "0 MB".into() } else if mb < 1. { format!("{} KB", (b >> 10).max(1)) } else if mb < 10. { format!("{mb:.1} MB").replace('.', ",") } else if mb < 1024. { format!("{mb:.0} MB") } else { format!("{:.1} GB", mb / 1024.).replace('.', ",") }
}

// ---------------------------------------------------------------- Pencere

const CLIENT: (f64, f64) = (900., 640.); const MIN: (f64, f64) = (560., 380.);
const BAR_H: f64 = 56.; const STRIP: f64 = 40.; const PAD: f64 = 16.; const GAP: f64 = 12.; const CARD_MIN: f64 = 200.; const HEAD: f64 = 32.;
const JOBS: usize = 4; const LRU: usize = 80;
// Öğe numaraları; kart i: CARD + 4·i + (0 kart, 1 kopyala, 2 klasör, 3 sil)
const SEARCH: Id = 1; const FOLDER: Id = 2; const CLEAR_ALL: Id = 3; const ENABLE: Id = 4; const SCROLL: Id = 5; const CARD: Id = 100;
const ICON_FOLDER: &str = "M3,6 H9 L11,8.5 H21 V19 H3 Z";
const ICON_TRASH: &str = "M4,7 H20 M9,7 V4 H15 V7 M6,7 L7,20 H17 L18,7 M10,10.5 V16.5 M14,10.5 V16.5";

thread_local! { static CUR: RefCell<Option<Rc<Wnd<Lib>>>> = const { RefCell::new(None) }; }
fn get() -> Option<Rc<Wnd<Lib>>> { CUR.with_borrow(|w| w.clone()).filter(|w| w.c.alive()) }
/// Ertelenen işlerden kendi penceremize dönüş.
fn back(f: impl FnOnce(&mut Lib)) { if let Some(w) = get() { f(&mut w.b.borrow_mut()); w.c.redraw(); } }

struct Entry { it: Item, hay: String, day: i64, time: SYSTEMTIME }
struct Row { y: f64, h: f64, head: Option<String>, from: usize, n: usize }
/// Küçük resim: `bx` hazırlandığı kutu (aygıt pikseli); `img` None ise okunamadı.
struct Pic { img: Option<Img>, bx: (i32, i32), used: u64 }
struct Lib {
    ui: Ui, q: Edit, all: Vec<Entry>, shown: Vec<usize>,
    rows: Vec<Row>, laid: u64, // yerleşimin yapıldığı genişlik (0: yeniden hesapla)
    cols: usize, card: (f64, f64), total: f64, view: R, off: f64,
    pics: HashMap<u64, Pic>, pending: HashSet<u64>, clock: u64,
    wanted: usize, // son boyamada görünen + bir satır ilerisi
    confirm: bool, inside: bool, focus: bool, select: bool, grab: Option<f64>, double: bool,
    frame: (f64, f64), // başlık ve kenarların DIP payı (en küçük boyut için)
}

pub fn core() -> Option<Rc<Core>> { get().map(|w| w.c.clone()) }
/// Testler olay gönderebilsin.
pub fn tap(id: Id) {
    let Some(w) = get() else { return }; let to = |id: Id| w.b.borrow().ui.rect_of(id).map(|q| q.center() * w.c.k.get()); let send = |e: Ev| { w.send(e); w.draw_now(); };
    // Kart düğmeleri yalnız üzerine gelince vardır; gerçek fare araya girmesin diye beklemeden tıklanır
    if id >= CARD { if let Some(p) = to(id - (id - CARD) % 4) { send(Ev::Move(p)); } } if let Some(p) = to(id) { send(Ev::Move(p)); send(Ev::Down { b: 0, p, n: 1 }); send(Ev::Up { b: 0, p }); }
}
pub fn send(e: Ev) -> bool { get().is_some_and(|w| w.send(e)) }

pub fn open() {
    if let Some(w) = get() {
        unsafe { if IsIconic(w.c.hwnd).as_bool() { let _ = ShowWindow(w.c.hwnd, SW_RESTORE); } }
        back(Lib::load); w.c.activate(); return;
    }
    let m = win::mon_cursor(); let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_THICKFRAME | WS_MAXIMIZEBOX;
    let mut q = RECT { left: 0, top: 0, right: (CLIENT.0 * m.k).round() as i32, bottom: (CLIENT.1 * m.k).round() as i32 };
    unsafe { let _ = AdjustWindowRectExForDpi(&mut q, style, false, Default::default(), (m.k * 96.).round() as u32); }
    let (ow, oh) = (q.right - q.left, q.bottom - q.top); let frame = (ow as f64 / m.k - CLIENT.0, oh as f64 / m.k - CLIENT.1);
    let (w, h) = (ow.min(m.work.w), oh.min(m.work.h)); let q = ir(m.work.x + (m.work.w - w) / 2, m.work.y + (m.work.h - h) / 2, w, h);
    let mut l = Lib { ui: Ui::default(), q: Edit::new(""), all: vec![], shown: vec![], rows: vec![], laid: 0, cols: 1, card: (CARD_MIN, 0.), total: 0., view: R::default(), off: 0., pics: HashMap::new(), pending: HashSet::new(), clock: 0, wanted: 0, confirm: false, inside: false, focus: false, select: false, grab: None, double: false, frame };
    l.load();
    let n = Wnd::new(l, Opt { title: "Vizör – Geçmiş", style, ..Default::default() }, q);
    CUR.with_borrow_mut(|c| *c = Some(n.clone()));
    n.c.place(q, false); win::dark_title(n.c.hwnd, th().dark); n.c.show(true); n.draw_now(); n.c.activate();
}

/// Kart menüsü ve düğmeleri (ertelenmiş çağrılır).
#[derive(Clone, Copy)] enum Do { Open, Copy, Pin, Reveal, Delete }
fn act(what: Do, id: u64) {
    let load = || output::load_file(&png(id)).map_err(|e| toast::show("Hata: görüntü açılamadı", &e, vec![])).ok();
    match what {
        Do::Open => app::open_file(&png(id)),
        Do::Copy => { if let Some(i) = load() { app::copy_toast(&i); } }
        Do::Pin => { if let Some(i) = load() { let (x, y) = win::cursor(); let (w, h) = (i.w, i.h); app::pin(i, x - w / 2, y - h / 2); } }
        Do::Reveal => output::reveal(&png(id)),
        Do::Delete => { remove(id); back(|l| { l.all.retain(|e| e.it.id != id); l.pics.remove(&id); l.filter(false); }); }
    }
}
fn context(id: u64, owner: windows::Win32::Foundation::HWND) {
    win::defer(move || {
        if get().is_none() { return; }
        let m = |t: &str, ic: &'static str, d: Do| mi(t, ic, "", move || act(d, id)); let (x, y) = win::cursor();
        menu(vec![m("Aç", "edit", Do::Open), m("Kopyala", "copy", Do::Copy), m("Sabitle", "pin", Do::Pin), m("Klasörde göster", "", Do::Reveal), sep(), m("Sil", "close", Do::Delete)], ir(x, y, 0, 0), Some(owner));
    });
}

impl Lib {
    /// Diskten bir kez okur (süresi dolanlar bu sırada temizlenir).
    fn load(&mut self) {
        let days = settings::with(|s| s.history_days);
        self.all = sweep(days, CAP).into_iter().map(|it| { let time = local(it.id); Entry { hay: haystack(&it, time), day: day_no(&time), time, it } }).collect();
        self.filter(false);
    }
    fn filter(&mut self, top: bool) {
        let q = fold(&self.q.text()); self.shown = (0..self.all.len()).filter(|&i| found(&self.all[i].hay, &q)).collect();
        self.laid = 0; self.ui.hover = 0; if top { self.off = 0.; }
    }
    fn layout(&mut self, width: f64) {
        if self.laid == width.to_bits() { return; } self.laid = width.to_bits();
        let avail = width - 2. * PAD - 4.; self.cols = ((avail + GAP) / (CARD_MIN + GAP)).floor().max(1.) as usize;
        let cw = ((avail - GAP * (self.cols - 1) as f64) / self.cols as f64).floor(); let th = ((cw - 12.) * THUMB.1 / THUMB.0).round(); self.card = (cw, th + 56.);
        let today = day_no(&unsafe { GetLocalTime() });
        self.rows.clear(); let (mut y, mut i) = (4., 0);
        while i < self.shown.len() {
            let e = &self.all[self.shown[i]]; let day = e.day;
            let head = match today - day { 0 => "Bugün".into(), 1 => "Dün".into(), _ => format!("{} {} {}", e.time.wDay, settings::file_name("%B", e.time), e.time.wYear) };
            self.rows.push(Row { y, h: HEAD, head: Some(head), from: i, n: 0 }); y += HEAD;
            let end = i + self.shown[i..].iter().take_while(|&&j| self.all[j].day == day).count();
            while i < end { let n = self.cols.min(end - i); self.rows.push(Row { y, h: self.card.1, head: None, from: i, n }); y += self.card.1 + GAP; i += n; }
        }
        self.total = y + 4.;
    }
    fn max_off(&self) -> f64 { (self.total - self.view.h).max(0.) }
    fn scroll_to(&mut self, v: f64) { self.off = v.min(self.max_off()).max(0.); tip::hide(); }

    // ---------- Küçük resimler ----------
    /// Kartın küçük resim kutusu (aygıt pikseli).
    fn thumb_box(&self, k: f64) -> (i32, i32) { (((self.card.0 - 12.) * k).round() as i32, ((self.card.1 - 56.) * k).round() as i32) }
    /// İstenen sırayla eksikleri arka planda çözer; aynı anda en çok `JOBS` iş.
    fn request(&mut self, wanted: &[usize], k: f64) {
        let bx = self.thumb_box(k);
        for &i in wanted {
            let it = &self.all[self.shown[i]].it; let (id, w, h) = (it.id, it.w, it.h);
            self.clock += 1; if let Some(p) = self.pics.get_mut(&id) { p.used = self.clock; if p.bx == bx { continue; } }
            if self.pending.len() >= JOBS || !self.pending.insert(id) { continue; }
            // Kutudaki boyut: özgün görüntüden büyük olmaz
            let z = (bx.0 as f64 / w as f64).min(bx.1 as f64 / h as f64).min(1.); let (tw, th) = (((w as f64 * z).round() as i32).max(1), ((h as f64 * z).round() as i32).max(1));
            let path = jpg(id);
            win::bg(move || { let _com = Com::new(); output::load_file(&path).ok().map(|i| if i.w == tw && i.h == th { i } else { output::resample(&i, tw, th) }) }, move |img| back(|l| l.arrived(id, img, bx)));
        }
    }
    fn arrived(&mut self, id: u64, img: Option<Img>, bx: (i32, i32)) {
        self.pending.remove(&id); self.clock += 1; self.pics.insert(id, Pic { img, bx, used: self.clock });
        // Çok büyük ekranda görünenler sınırı aşarsa onlar tutulur (yoksa sürekli yeniden çözülürdü)
        while self.pics.len() > LRU.max(self.wanted) { let Some(old) = self.pics.iter().min_by_key(|p| p.1.used).map(|p| *p.0) else { break }; self.pics.remove(&old); }
    }

    // ---------- Çizim ----------
    fn message(&mut self, p: &P, v: R, title: &str, line: &str) -> f64 {
        let c = th(); let t = text(title, Font::Ui, 16., 600); let y = (v.y + v.h / 2. - 46.).round();
        p.text(&t, pt((v.w - t.w) / 2., y), c.text);
        let l = text16(&line.encode_utf16().collect::<Vec<_>>(), Font::Ui, 13., 400, None).trim(v.w - 32., 1e4); p.text(&l, pt((v.w - l.w) / 2., y + 30.), c.subtle); y + 62.
    }
    fn enable_button(&mut self, p: &P, x: f64, y: f64) { let b = Btn { accent: true, ..Default::default() }; let w = Ui::btn_size("Geçmişi aç", b, 6.).0; self.ui.btn(p, ENABLE, r(x, y, w, 28.), "Geçmişi aç", b, ""); }
    fn card(&mut self, p: &P, i: usize, q: R, hot: bool) {
        let c = th(); let k = p.view().0; let q = sn(k, q); let view = self.view;
        p.border(q, 9., c.panel, if hot { c.ink } else { c.line });
        let b = sn(k, r(q.x + 6., q.y + 6., q.w - 12., self.card.1 - 56.)); p.rr(b, 5., c.field);
        let e = &self.all[self.shown[i]];
        if let Some(img) = self.pics.get(&e.it.id).and_then(|x| x.img.as_ref()) {
            // Aygıt pikseline oturtulur: hazır boyuttaki resim yeniden ölçeklenmeden kopyalanır
            let (bw, bh) = ((b.w * k).round(), (b.h * k).round()); let (mut w, mut h) = (img.w as f64, img.h as f64);
            if w > bw + 1. || h > bh + 1. { let z = (bw / w).min(bh / h); w *= z; h *= z; }
            let d = r((b.x * k).round() + ((bw - w) / 2.).floor(), (b.y * k).round() + ((bh - h) / 2.).floor(), w, h);
            p.set(1., 0., 0.); p.img(img, d, 1., None); p.set(k, 0., 0.);
        }
        let name = match (e.it.app.is_empty(), e.it.title.is_empty()) { (false, false) => format!("{} – {}", e.it.app, e.it.title), (false, true) => e.it.app.clone(), (true, false) => e.it.title.clone(), _ => format!("{} × {}", e.it.w, e.it.h) };
        let name: String = name.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        let t = text(&name, Font::Ui, 13., 400).trim(q.w - 18., 1e4); p.text(&t, pt(q.x + 9., b.bottom() + 6.), c.text);
        let t = text(&format!("{:02}:{:02}  ·  {}", e.time.wHour, e.time.wMinute, size_text(e.it.bytes)), Font::Ui, 12., 400).trim(q.w - 18., 1e4); p.text(&t, pt(q.x + 9., b.bottom() + 25.), c.subtle);
        let id = CARD + 4 * i as Id;
        if let Some(v) = q.intersect(view).filter(|v| v.h > 0.) { self.ui.hit(id, v, "", IDC_HAND); }
        if !hot { return; }
        let tools = r(b.right() - 98., b.y + 4., 94., 32.);
        if tools.y < view.y || tools.bottom() > view.bottom() { return; }
        p.border(tools, 8., c.panel, c.line);
        for (n, (ic, tip)) in [(crate::icons::icon("copy"), "Kopyala"), (ICON_FOLDER, "Klasörde göster"), (ICON_TRASH, "Sil")].into_iter().enumerate() {
            self.ui.icon(p, id + 1 + n as Id, r(tools.x + 2. + 30. * n as f64, tools.y + 2., 30., 28.), ic, false, true, tip);
        }
    }
    fn grid(&mut self, p: &P, k: f64) {
        let c = th(); let v = self.view; self.off = snap(k, self.off.min(self.max_off()).max(0.));
        let first = self.rows.partition_point(|x| x.y + x.h <= self.off);
        let mut wanted = vec![]; let mut i = first; p.clip(v);
        while i < self.rows.len() && self.rows[i].y < self.off + v.h {
            let (y, from, n) = (v.y + self.rows[i].y - self.off, self.rows[i].from, self.rows[i].n);
            if let Some(h) = &self.rows[i].head { let t = text(h, Font::Ui, 13., 600); p.text(&t, pt(PAD + 2., y + (HEAD - t.h) / 2.), c.text); }
            for col in 0..n {
                let q = r(PAD + col as f64 * (self.card.0 + GAP), y, self.card.0, self.card.1);
                let hot = self.inside && self.grab.is_none() && v.has(self.ui.mouse) && q.has(self.ui.mouse);
                wanted.push(from + col); self.card(p, from + col, q, hot);
            }
            i += 1;
        }
        p.pop();
        // Bir satır ilerisi de hazırlanır
        if let Some(x) = self.rows[i..].iter().find(|x| x.n > 0) { wanted.extend(x.from..x.from + x.n); }
        self.wanted = wanted.len(); self.request(&wanted, k);
        if self.max_off() > 0.5 {
            let t = self.scroll_thumb(); p.rr(sn(k, t), 3., if self.grab.is_some() || self.ui.hover == SCROLL { c.subtle } else { c.line });
            self.ui.hit(SCROLL, r(v.right() - 12., v.y, 12., v.h), "", IDC_ARROW);
        }
    }
    fn scroll_thumb(&self) -> R { let v = self.view; let h = (v.h * v.h / self.total.max(1.)).max(28.); r(v.right() - 9., v.y + (v.h - h) * self.off / self.max_off().max(1.), 6., h) }
    fn drag_thumb(&mut self, grab: f64) { let v = self.view; let free = v.h - self.scroll_thumb().h; if free > 0. { self.scroll_to((self.ui.mouse.y - grab - v.y) / free * self.max_off()); } }
    fn top_bar(&mut self, p: &P, w: f64, strip: bool, days: i32) {
        let c = th(); let b = Btn::default(); let bs = |s: &str| Ui::btn_size(s, b, 6.).0;
        let cw = bs("Tümünü sil").max(bs("Emin misin?")); let cx = w - PAD - cw; let fw = bs("Klasörü aç"); let fx = cx - 8. - fw;
        self.ui.btn(p, FOLDER, r(fx, 13., fw, 30.), "Klasörü aç", b, "");
        self.ui.btn(p, CLEAR_ALL, r(cx, 13., cw, 30.), if self.confirm { "Emin misin?" } else { "Tümünü sil" }, Btn { off: self.all.is_empty(), ..b }, if self.confirm { "Silinenler geri getirilemez" } else { "" });
        let bytes: u64 = self.all.iter().map(|e| e.it.bytes).sum();
        let count = if self.shown.len() == self.all.len() { format!("{} görüntü · {}", self.all.len(), size_text(bytes)) } else { format!("{} / {} görüntü · {}", self.shown.len(), self.all.len(), size_text(bytes)) };
        let t = text(&count, Font::Ui, 12., 400); let room = fx - PAD - 12. - 12.;
        let sw = (room - t.w.ceil()).clamp(150., 340.); let s = r(PAD, 13., sw, 30.);
        self.q.field(&mut self.ui, p, SEARCH, s, self.focus, "");
        if self.q.t.is_empty() { let h = text("Ara: uygulama, başlık, tarih", Font::Ui, 13., 400).trim(sw - 16., 1e4); p.text(&h, pt(s.x + 9., s.y + (s.h - h.h) / 2.), c.subtle); }
        let t = t.trim((fx - s.right() - 20.).max(0.), 1e4); p.text(&t, pt(s.right() + 12., s.y + (s.h - t.h) / 2.), c.subtle);
        if strip {
            let q = r(PAD, BAR_H, w - 2. * PAD, 34.); p.border(q, 8., c.panel, c.line);
            let bw = bs("Geçmişi aç"); let long = text(&format!("Kalıcı geçmiş kapalı · {}", retention(days)), Font::Ui, 12., 400);
            let t = if long.w > q.w - bw - 30. { text("Kalıcı geçmiş kapalı", Font::Ui, 12., 400) } else { long };
            p.text(&t, pt(q.x + 12., q.y + (q.h - t.h) / 2.), c.text); self.enable_button(p, q.right() - bw - 3., q.y + 3.);
        }
    }

    // ---------- Davranış ----------
    fn click(&mut self, c: &Core, id: Id) {
        if id != CLEAR_ALL && self.confirm { self.confirm = false; c.kill(2); }
        // Çift tık iki kez açmasın, iki kayıt silmesin, "Emin misin?" sorusunu kendi onaylamasın
        if self.double && (id == CLEAR_ALL || id >= CARD) { return; }
        match id {
            FOLDER => win::defer(|| { if let Err(e) = fs::create_dir_all(dir()).map_err(|e| e.to_string()).and_then(|_| output::open_url(&dir().to_string_lossy())) { toast::show("Hata: klasör açılamadı", &e, vec![]); } }),
            CLEAR_ALL => {
                if self.confirm { self.confirm = false; c.kill(2); tip::hide(); win::defer(|| { clear(); back(|l| { l.pics.clear(); l.load(); }); }); }
                else if !self.all.is_empty() { self.confirm = true; c.timer(2, 4000); }
            }
            ENABLE => { settings::with(|s| s.keep_history = true); settings::save(); self.laid = 0; }
            CARD.. => {
                let (i, n) = (((id - CARD) / 4) as usize, (id - CARD) % 4); let Some(&j) = self.shown.get(i) else { return };
                let item = self.all[j].it.id; let d = [Do::Open, Do::Copy, Do::Reveal, Do::Delete][n as usize]; tip::hide(); win::defer(move || act(d, item));
            }
            _ => {}
        }
    }
    fn key(&mut self, c: &Core, vk: u16) -> bool {
        let empty = self.q.t.is_empty(); let page = (self.view.h - 40.).max(40.);
        match vk {
            0x1B => if empty { c.close() } else { self.q.set(""); self.filter(true) },
            0x57 if win::ctrl() => c.close(),
            0x26 => self.scroll_to(self.off - 64.), 0x28 => self.scroll_to(self.off + 64.),
            0x21 => self.scroll_to(self.off - page), 0x22 => self.scroll_to(self.off + page),
            0x24 if empty => self.scroll_to(0.), 0x23 if empty => self.scroll_to(self.total),
            _ => match self.q.key(vk, None) { Ed::No => return false, Ed::Changed => self.filter(true), Ed::Moved => {} },
        }
        c.redraw(); true
    }
}
fn retention(days: i32) -> String { if days > 0 { format!("Açınca görüntüler bu bilgisayarda {days} gün saklanır.") } else { "Açınca görüntüler bu bilgisayarda süresiz saklanır.".into() } }

impl Win for Lib {
    fn min(&self) -> (f64, f64) { (MIN.0 + self.frame.0, MIN.1 + self.frame.1) }
    fn paint(&mut self, c: &Rc<Core>, p: &P) {
        let k = c.k.get(); p.set(k, 0., 0.); let (w, h) = (c.size.get().0 as f64 / k, c.size.get().1 as f64 / k);
        let col = th(); p.clear(col.bg); self.ui.begin();
        let (keep, days) = settings::with(|s| (s.keep_history, s.history_days));
        let strip = !keep && !self.all.is_empty();
        let top = snap(k, BAR_H + if strip { STRIP } else { 0. });
        self.view = r(0., top, w, (h - top).max(0.)); let v = self.view;
        if !keep && self.all.is_empty() {
            let y = self.message(p, v, "Kalıcı geçmiş kapalı", &retention(days));
            let bw = Ui::btn_size("Geçmişi aç", Btn::default(), 6.).0; self.enable_button(p, ((w - bw) / 2.).round(), y);
        } else if self.all.is_empty() { self.message(p, v, "Henüz görüntü yok", "Yakaladığın görüntüler burada görünür."); }
        else if self.shown.is_empty() { self.message(p, v, "Eşleşen görüntü yok", "Başka bir sözcük ya da tarih dene."); }
        else { self.layout(w); self.grid(p, k); }
        self.top_bar(p, w, strip, days);
        p.rect(r(0., top - 1., w, 1. / k.max(1.)), col.line);
        // Kaydırmadan sonra farenin altındaki öğe değişmiş olabilir
        if self.inside && self.ui.press == 0 { self.ui.hover = self.ui.at(self.ui.mouse); }
    }
    fn ev(&mut self, c: &Rc<Core>, e: &Ev) -> bool {
        match self.ui.ev(c, e) {
            Out::Down(SEARCH, n) => { self.q.field_mouse(&self.ui, SEARCH, true, n); self.select = n == 1; c.redraw(); }
            Out::Down(SCROLL, _) => {
                let t = self.scroll_thumb(); let y = self.ui.mouse.y;
                let g = if y >= t.y && y <= t.bottom() { y - t.y } else { t.h / 2. };
                self.grab = Some(g); self.drag_thumb(g); c.redraw();
            }
            Out::Down(_, n) => self.double = n > 1,
            Out::Click(id) => { self.click(c, id); c.redraw(); }
            _ => {}
        }
        match e {
            Ev::Move(_) => {
                let was = std::mem::replace(&mut self.inside, true);
                if let Some(g) = self.grab { self.drag_thumb(g); c.redraw(); }
                else if self.select { self.q.field_mouse(&self.ui, SEARCH, false, 1); c.redraw(); }
                else if !was { c.redraw(); }
            }
            Ev::Leave => { self.inside = false; c.redraw(); }
            Ev::Up { b: 0, .. } => { self.grab = None; self.select = false; c.redraw(); }
            Ev::Up { b: 1, p } => {
                let q = *p / c.k.get(); let id = self.ui.at(q);
                if id >= CARD { if let Some(&j) = self.shown.get(((id - CARD) / 4) as usize) { tip::hide(); context(self.all[j].it.id, c.hwnd); } }
            }
            Ev::Wheel { d, .. } => { self.scroll_to(self.off - d / 120. * 96.); c.redraw(); }
            Ev::Key { vk, down: true, .. } => return !win::alt() && self.key(c, *vk),
            Ev::Char(u) => { if self.q.ch(*u) == Ed::Changed { self.filter(true); c.redraw(); } }
            Ev::Focus(on) => { self.focus = *on; if *on { c.timer(1, 530); } else { c.kill(1); } c.redraw(); }
            Ev::Timer(1) => c.redraw(),
            Ev::Timer(2) => { c.kill(2); self.confirm = false; c.redraw(); }
            Ev::Active(false) => { self.grab = None; self.select = false; }
            Ev::Destroyed => CUR.with_borrow_mut(|w| *w = None),
            _ => return false,
        }
        true
    }
}
