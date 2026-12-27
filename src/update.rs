//! Güncelleme: GitHub'daki son sürümü denetler, onayla indirir, SHA-256 özetini doğrular ve exe'yi yerinde değiştirir.
//! Bütün ağ işi kısa ömürlü işçidedir; winhttp ve bcrypt gecikmeli yüklenir (bkz. build.rs), arka plan süreci bunları hiç açmaz.
//! Sıra: `stage` yeni dosyayı exe'nin yanına koyar → son pencere kapanınca `swap` adları değiştirir → arka plan süreci yenisini başlatıp çekilir.
use crate::{app, daemon, output, prefs, settings, toast, win};
use serde::{Deserialize, Serialize};
use std::{cell::{Cell, RefCell}, ffi::c_void, fs, io::{self, Write}, path::{Path, PathBuf}, rc::Rc, time::{SystemTime, UNIX_EPOCH}};
use windows::core::{w, PCWSTR};
use windows::Win32::{Networking::WinHttp::*, Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE}, UI::Shell::*};

const REPO: &str = "mertflx/Vizor";
const ASSET: &str = "Vizor.exe";
const DAY: u64 = 24 * 3600;
const MAX_EXE: usize = 64 << 20;
/// Yalnız sınama derlemesinde dolu: istekler GitHub yerine 127.0.0.1'deki bu kapıya gider.
const TEST_PORT: Option<&str> = option_env!("VIZOR_SINAMA_KAPISI");

// ---- Sürüm ----
pub type Ver = [u32; 3];
/// "v1.6.0" ya da "1.6.0"; başka biçim kabul edilmez.
pub fn parse(s: &str) -> Option<Ver> {
    let v: Vec<u32> = s.strip_prefix('v').unwrap_or(s).split('.').map(|p| if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) { p.parse().ok() } else { None }).collect::<Option<_>>()?;
    v.try_into().ok()
}
pub fn name(v: Ver) -> String { format!("{}.{}.{}", v[0], v[1], v[2]) }
fn current() -> Ver { parse(env!("CARGO_PKG_VERSION")).unwrap_or_default() }
fn page(v: Option<Ver>) -> String { match v { Some(v) => format!("https://github.com/{REPO}/releases/tag/v{}", name(v)), None => format!("https://github.com/{REPO}/releases/latest") } }
fn open_page(v: Option<Ver>) { if let Err(e) = output::open_url(&page(v)) { toast::show("Hata: tarayıcı açılamadı", &e, vec![]); } }

// ---- Son denetim (ayarlardan ayrı dosya: uzun yaşayan işçinin ayar kaydı üstüne yazmasın) ----
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct State { checked: u64, latest: String, told: String }
fn state_path() -> PathBuf { PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Vizor").join("guncelleme.json") }
fn state() -> State { fs::read(state_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
fn save(s: &State) { if settings::READ_ONLY.load(std::sync::atomic::Ordering::Relaxed) { return; } let p = state_path(); if let Some(d) = p.parent() { let _ = fs::create_dir_all(d); } let _ = fs::write(p, serde_json::to_vec(s).unwrap_or_default()); }
fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
fn elapsed(checked: u64, now: u64) -> bool { now < checked || now - checked >= DAY }
/// Arka plan süreci işçiyi boşuna başlatmasın diye önce buna bakar.
pub fn due() -> bool { settings::with(|s| s.auto_update) && elapsed(state().checked, now()) }
/// Bilinen, kurulmamış yeni sürüm.
pub fn available() -> Option<Ver> { parse(&state().latest).filter(|v| *v > current()) }

// ---- Ağ ----
struct Net(*mut c_void);
impl Drop for Net { fn drop(&mut self) { unsafe { let _ = WinHttpCloseHandle(self.0); } } }
fn net(h: *mut c_void) -> Result<Net, String> { if h.is_null() { Err(offline(())) } else { Ok(Net(h)) } }
fn offline<E>(_: E) -> String { "GitHub'a ulaşılamadı. Bağlantını denetle.".into() }

/// HTTPS GET. Sertifikayı Windows doğrular; http'ye düşen yönlendirme izlenmez.
fn get(host: &str, path: &str, max: usize) -> Result<Vec<u8>, String> {
    let (host, port, flags) = match TEST_PORT { Some(p) => ("127.0.0.1", p.parse().unwrap_or(0), WINHTTP_OPEN_REQUEST_FLAGS(0)), None => (host, 443, WINHTTP_FLAG_SECURE) };
    let (host, path) = (win::hs(host), win::hs(path));
    unsafe {
        let s = net(WinHttpOpen(w!("Vizor"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        WinHttpSetTimeouts(s.0, 10_000, 10_000, 20_000, 20_000).map_err(offline)?;
        let c = net(WinHttpConnect(s.0, &host, port, 0))?;
        let q = net(WinHttpOpenRequest(c.0, w!("GET"), &path, PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags))?;
        WinHttpSendRequest(q.0, None, None, 0, 0, 0).map_err(offline)?; WinHttpReceiveResponse(q.0, std::ptr::null_mut()).map_err(offline)?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(q.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut code as *mut u32 as _), &mut n, std::ptr::null_mut()).map_err(offline)?;
        if code != 200 { return Err(format!("GitHub {code} yanıtı verdi. Daha sonra yeniden dene.")); }
        let mut out = vec![]; let mut buf = vec![0u8; 64 << 10];
        loop {
            let mut n = 0u32; WinHttpReadData(q.0, buf.as_mut_ptr() as _, buf.len() as u32, &mut n).map_err(offline)?;
            if n == 0 { return Ok(out); }
            if out.len() + n as usize > max { return Err("Yanıt beklenenden büyük.".into()); }
            out.extend_from_slice(&buf[..n as usize]);
        }
    }
}

struct Release { ver: Ver, sha: String }
/// GitHub'ın sürüm yanıtı. Özeti olmayan dosya kabul edilmez.
fn parse_release(b: &[u8]) -> Option<Release> {
    #[derive(Deserialize)] struct A { name: String, digest: Option<String> }
    #[derive(Deserialize)] struct J { tag_name: String, assets: Vec<A> }
    let j: J = serde_json::from_slice(b).ok()?; let a = j.assets.into_iter().find(|a| a.name == ASSET)?;
    let sha = a.digest?.strip_prefix("sha256:")?.to_ascii_lowercase(); if sha.len() != 64 { return None; }
    Some(Release { ver: parse(&j.tag_name)?, sha })
}
fn latest() -> Result<Release, String> { parse_release(&get("api.github.com", &format!("/repos/{REPO}/releases/latest"), 2 << 20)?).ok_or_else(|| "Sürüm bilgisi okunamadı.".into()) }

pub fn sha256(b: &[u8]) -> String { let mut h = [0u8; 32]; if unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, b, &mut h) }.is_err() { return String::new(); } h.iter().map(|b| format!("{b:02x}")).collect() }

// ---- Dosyalar ----
fn exe() -> PathBuf { std::env::current_exe().unwrap_or_default() }
/// `Vizor.exe` → `Vizor.exe.yeni`: çalıştırılamayan uzantı, kullanıcının kendi yedekleriyle çakışmaz.
fn beside(exe: &Path, ext: &str) -> PathBuf { let mut s = exe.as_os_str().to_owned(); s.push(ext); s.into() }

enum Fail { Current, Folder, Other(String) }
/// Son sürümü indirip doğrular ve exe'nin yanına bırakır.
fn stage() -> Result<Ver, Fail> {
    let r = latest().map_err(Fail::Other)?; if r.ver <= current() { return Err(Fail::Current); }
    let p = beside(&exe(), ".yeni"); let mut f = fs::File::create(&p).map_err(|_| Fail::Folder)?; // yazılamayan klasör indirmeden önce anlaşılsın
    let done = (|| {
        let b = get("github.com", &format!("/{REPO}/releases/download/v{}/{ASSET}", name(r.ver)), MAX_EXE)?;
        if sha256(&b) != r.sha { return Err("İndirilen dosya doğrulanamadı, kurulmadı.".to_string()); }
        f.write_all(&b).and_then(|_| f.sync_all()).map_err(|e| e.to_string())
    })();
    drop(f); if let Err(e) = done { let _ = fs::remove_file(&p); return Err(Fail::Other(e)); } Ok(r.ver)
}
/// Çalışan exe'nin adını değiştirip yenisini yerine koyar; olmazsa eskisini geri getirir.
pub fn swap(exe: &Path) -> io::Result<()> {
    let (new, old) = (beside(exe, ".yeni"), beside(exe, ".eski")); if !new.is_file() { return Err(io::ErrorKind::NotFound.into()); }
    let _ = fs::remove_file(&old); fs::rename(exe, &old)?;
    fs::rename(&new, exe).inspect_err(|_| { let _ = fs::rename(&old, exe); })
}
/// Yarım kalmış indirmeyi siler. Yalnız arka plan süreci açılırken: o sırada indiren işçi olamaz.
pub fn clean_new() { let _ = fs::remove_file(beside(&exe(), ".yeni")); }
/// Önceki sürümü siler; eski süreçler kapandıktan sonra çağrılır.
pub fn clean_old() { let _ = fs::remove_file(beside(&exe(), ".eski")); }

// ---- Durum ----
#[derive(Clone, PartialEq, Debug)]
pub enum St { Idle, Checking, Current, Loading, Waiting(Ver), Failed(String) }
thread_local! { static ST: RefCell<St> = const { RefCell::new(St::Idle) }; static READY: Cell<bool> = const { Cell::new(false) }; }
pub fn set(s: St) { ST.set(s); prefs::refresh(); }
/// Ayarlar > Hakkında: (açıklama, düğme yazısı). Düğme boşsa gösterilmez.
pub fn status() -> (String, &'static str) {
    const CHECK: &str = "Güncellemeleri denetle"; let new = available();
    match ST.with_borrow(|s| s.clone()) {
        St::Checking => ("Denetleniyor…".into(), ""), St::Loading => ("İndiriliyor…".into(), ""),
        St::Waiting(v) => (format!("{} indi. Vizor pencereleri kapanınca kurulur.", name(v)), ""),
        St::Failed(e) => (e, if new.is_some() { "Güncelle" } else { CHECK }),
        _ if new.is_some() => (format!("{} hazır", name(new.unwrap())), "Güncelle"),
        St::Current => ("Vizor güncel".into(), CHECK), St::Idle => (String::new(), CHECK),
    }
}
pub fn click() { if available().is_some() { install() } else { check() } }
fn idle() -> bool { !READY.get() && !ST.with_borrow(|s| matches!(s, St::Checking | St::Loading)) }

// ---- Eylemler ----
/// Yakalama, tam ekran oyun, sunu ya da kilitli ekran sırasında bildirim çıkmasın.
fn quiet() -> bool { app::busy() || TEST_PORT.is_none() && !unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| s == QUNS_ACCEPTS_NOTIFICATIONS || s == QUNS_APP) }
fn record(v: Ver) -> State { let mut s = state(); s.checked = now(); s.latest = name(v); save(&s); s }

/// Günlük denetim. Uygun an değilse ya da bağlantı yoksa kaydetmez; bir saat sonra yeniden denenir.
pub fn auto() {
    if !idle() || !due() || quiet() { return; }
    win::bg(latest, |r| {
        let Ok(r) = r else { return }; if quiet() { return; }
        let mut s = record(r.ver); prefs::refresh(); if r.ver <= current() || s.told == s.latest || !idle() || !settings::with(|s| s.show_toasts) { return; }
        s.told = s.latest.clone(); save(&s); let v = r.ver;
        toast::show(&format!("Vizor {} hazır", name(v)), "Sonra da saatin yanındaki simgeden güncelleyebilirsin.", vec![("Güncelle".into(), Rc::new(install)), ("Yenilikler".into(), Rc::new(move || open_page(Some(v))))]);
    });
}
/// Ayarlar'daki düğme: sonuç aynı pencerede görünür.
pub fn check() {
    if !idle() { return; } set(St::Checking);
    win::bg(latest, |r| match r { Ok(r) => { let mut s = record(r.ver); s.told = s.latest.clone(); save(&s); set(St::Current); } Err(e) => set(St::Failed(e)) });
}
pub fn install() {
    if !idle() { return; } set(St::Loading); toast::show("Güncelleme indiriliyor…", "", vec![]);
    win::bg(stage, |r| match r {
        Ok(v) => {
            READY.set(true); set(St::Waiting(v)); toast::hide(); prefs::close(); // başka pencere yoksa işçi hemen kapanır ve kurar
            if win::any_visible() { toast::show(&format!("Vizor {} indi", name(v)), "Açık Vizor pencerelerini kapatınca kurulur.", vec![]); }
        }
        Err(Fail::Current) => { set(St::Current); toast::show("Vizor güncel", "", vec![]); }
        Err(Fail::Folder) => { set(St::Failed("Vizor'un klasörüne yazılamıyor.".into())); toast::show("Hata: Vizor'un klasörüne yazılamıyor", "İndirme sayfası açılıyor; yeni dosyayı eskisinin yerine kendin koy.", vec![]); open_page(None); }
        Err(Fail::Other(e)) => failed(&e),
    });
}
fn failed(e: &str) { set(St::Failed(e.into())); toast::show("Hata: güncellenemedi", e, vec![("Tekrar dene".into(), Rc::new(install)), ("İndirme sayfası".into(), Rc::new(|| open_page(None)))]); }

/// İnen sürüm varsa kurar. Some(true): kuruldu, arka plan süreci yenilenmeli; Some(false): olmadı, bildirim gösterildi.
pub fn apply() -> Option<bool> {
    if !READY.replace(false) { return None; }
    match swap(&exe()) { Ok(_) => Some(true), Err(e) => { clean_new(); failed(&e.to_string()); Some(false) } }
}
/// Vizor'dan çıkılırken: yeniden başlatmadan kurar, sonraki açılış yeni sürümdür.
pub fn apply_on_quit() { if READY.replace(false) { let _ = swap(&exe()); } }
/// Yeni sürümün ilk açılışı.
pub fn welcome() { let v = current(); toast::show(&format!("Vizor {} kuruldu", name(v)), "", vec![("Yenilikler".into(), Rc::new(move || open_page(Some(v))))]); }
pub fn renew() { daemon::post(daemon::RENEW); }

// ---- Sınama ----
pub fn test(ck: &mut dyn FnMut(&str, bool)) {
    ck("sürüm okuma", parse("v1.6.0") == Some([1, 6, 0]) && parse("1.10.2") == Some([1, 10, 2]) && ["", "v1.6", "1.6.0.1", "1.6.x", "v1.6.0-beta", "1.+6.0", "../1.6.0"].iter().all(|s| parse(s).is_none()));
    ck("sürüm sırası", parse("1.10.0") > parse("1.9.9") && parse("2.0.0") > parse("1.99.99")); ck("kendi sürümü okunur", current() != [0; 3]);
    ck("sha256", sha256(b"abc") == "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    let j = |tag: &str, file: &str, dig: &str| parse_release(format!(r#"{{"tag_name":"{tag}","x":1,"assets":[{{"name":"{file}","digest":{dig},"size":3}}]}}"#).as_bytes()).map(|r| r.ver); let good = format!("\"sha256:{}\"", "a".repeat(64));
    ck("sürüm yanıtı", j("v1.6.0", ASSET, &good) == Some([1, 6, 0])); ck("eksik sürüm yanıtı reddedilir", j("v1.6.0", "baska.exe", &good).is_none() && j("v1.6.0", ASSET, "null").is_none() && j("v1.6.0", ASSET, "\"md5:aa\"").is_none() && j("son", ASSET, &good).is_none() && parse_release(b"{}").is_none());
    ck("günde bir denetim", !elapsed(1000, 1000 + DAY - 1) && elapsed(1000, 1000 + DAY) && elapsed(5000, 1000));
    let d = std::env::temp_dir().join(format!("vizor-guncelleme-{}", std::process::id())); let _ = fs::create_dir_all(&d); let e = d.join("Vizor.exe"); let is = |p: &Path, s: &str| fs::read_to_string(p).is_ok_and(|t| t == s);
    let _ = fs::write(&e, "1"); ck("inen dosya yoksa exe'ye dokunulmaz", swap(&e).is_err() && is(&e, "1"));
    let _ = fs::write(beside(&e, ".yeni"), "2"); let _ = fs::write(beside(&e, ".eski"), "0"); ck("exe değişir", swap(&e).is_ok() && is(&e, "2") && is(&beside(&e, ".eski"), "1") && !beside(&e, ".yeni").exists());
    { use std::os::windows::fs::OpenOptionsExt; let _ = fs::write(beside(&e, ".yeni"), "3"); let lock = fs::OpenOptions::new().read(true).share_mode(1).open(beside(&e, ".yeni")); ck("kilitli dosyada eskisi geri gelir", lock.is_ok() && swap(&e).is_err() && is(&e, "2")); }
    let _ = fs::remove_dir_all(&d);
}
