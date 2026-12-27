//! Ayarlar (Settings.cs), kısayol adları (App.xaml.cs / WPF Key) ve dosya adı şablonu (Output.cs).
use serde::{Deserialize, Serialize, Serializer};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard};
use windows::core::GUID;
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{FOLDERID_Pictures, FOLDERID_RoamingAppData, SHGetKnownFolderPath, KF_FLAG_DEFAULT};

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "PascalCase", default)]
pub struct ToolStyle {
    pub color: String,
    #[serde(serialize_with = "number")]
    pub size: f64,
    pub style: i32,
}
impl Default for ToolStyle { fn default() -> Self { ToolStyle { color: "#FFF5333F".into(), size: 4., style: 0 } } }

/// Tam sayılar C# gibi "4" yazılır ("4.0" değil).
fn number<S: Serializer>(v: &f64, s: S) -> Result<S::Ok, S::Error> {
    if v.fract() == 0. && v.abs() < 1e15 { s.serialize_i64(*v as i64) } else { s.serialize_f64(*v) }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(rename_all = "PascalCase", default)]
pub struct Settings {
    // Genel
    pub after_area: String,   // editor | thumbnail
    pub esc_action: String,   // close | copy | save
    pub auto_copy: bool,
    pub auto_save: bool,
    pub hide_after_export: bool,
    pub show_toasts: bool,
    pub toast_position: String, // top-left | top | top-right | bottom-left | bottom | bottom-right
    pub toast_seconds: i32,     // 0 = otomatik (kısa bildirim 2,2 sn, ayrıntılı 6 sn)
    pub theme: String,        // system | light | dark
    pub lens: bool,
    pub expand_canvas: bool,
    /// Ölçümde "aynı renk" sayılan en büyük kanal farkı (0 = birebir aynı).
    pub measure_tolerance: i32,
    // Kaydetme
    pub folder: String,
    pub format: String,       // png | jpg | auto
    pub template: String,
    // OCR / arama
    pub ocr_language: String, // boş = otomatik
    pub ocr_join_lines: bool,
    pub search_engine: String, // google | bing
    pub ai_service: String,    // kimlik, bkz. ai::SERVICES
    pub color_format: String,  // hex | hexplain | rgb | hsl | oklch
    // Kaydırmalı yakalama
    pub max_scroll_height: i32,
    /// Komut adı → "Ctrl+Shift+2" biçiminde kısayol; boş = atanmamış.
    pub hotkeys: BTreeMap<String, String>,
    /// İsteğe bağlı ikinci kısayollar (yalnız atanmış olanlar).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub hotkeys2: BTreeMap<String, String>,
    pub tools: BTreeMap<String, ToolStyle>,
    pub custom_colors: Vec<String>,
    // Kalıcı geçmiş (bkz. library)
    pub keep_history: bool,
    pub history_days: i32, // 0 = süresiz
    /// Günde bir GitHub'da yeni sürüm aranır (bkz. update).
    pub auto_update: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            after_area: "editor".into(), esc_action: "close".into(), auto_copy: false, auto_save: false,
            hide_after_export: true, show_toasts: true, toast_position: "bottom".into(), toast_seconds: 0, theme: "system".into(), lens: false, expand_canvas: true, measure_tolerance: 12,
            folder: pictures("Vizor"), format: "png".into(), template: "Ekran %Y-%m-%d %H.%M.%S".into(),
            ocr_language: String::new(), ocr_join_lines: false, search_engine: "google".into(), ai_service: "chatgpt".into(), color_format: "hex".into(),
            max_scroll_height: 20000, hotkeys: BTreeMap::new(), hotkeys2: BTreeMap::new(), tools: BTreeMap::new(), custom_colors: Vec::new(),
            keep_history: false, history_days: 30, auto_update: true,
        }
    }
}

impl Settings {
    /// Aracın biçimi; yoksa varsayılanıyla eklenir.
    pub fn style_for(&mut self, tool: &str) -> &mut ToolStyle {
        self.tools.entry(tool.to_string()).or_insert_with(|| ToolStyle {
            color: match tool { "Highlight" => "#FFFFE14D", "Spotlight" => "#FF000000", _ => "#FFF5333F" }.into(),
            size: 4.,
            style: matches!(tool, "Arrow" | "Rect" | "Oval") as i32,
        })
    }
    /// Bozuk dosyada Err; BOM kabul edilir.
    pub fn from_json(s: &str) -> serde_json::Result<Settings> { serde_json::from_str(s.trim_start_matches('\u{feff}')) }
    pub fn to_json(&self) -> String { serde_json::to_string_pretty(self).unwrap_or_default() }
}

/// Ölçüm toleransını tekerlek yönünde bir adım değiştirir.
pub fn step_tolerance(up: bool) { with(|s| s.measure_tolerance = (s.measure_tolerance + if up { 3 } else { -3 }).clamp(0, 120)); }
pub fn tolerance() -> i32 { with(|s| s.measure_tolerance.clamp(0, 120)) }

/// Kısayol atanabilen komutlar: (ad, Türkçe etiket, varsayılan).
pub const COMMANDS: [(&str, &str, &str); 15] = [
    ("full", "Tam ekran", "Ctrl+Shift+1"),
    ("area", "Alan seç", "Ctrl+Shift+2"),
    ("ocr", "Metin / QR tanı", "Ctrl+Shift+3"),
    ("search", "Görsel arama", "Ctrl+Shift+4"),
    ("scroll", "Kaydırmalı yakalama", "Ctrl+Shift+5"),
    ("ai", "Yapay zekaya sor", "Win+Shift+Y"),
    ("scrollmanual", "Elle kaydırmalı yakalama", ""),
    ("repeat", "Son alanı tekrarla", ""),
    ("activewindow", "Etkin pencere", ""),
    ("window", "Pencere seç", ""),
    ("delayed", "Gecikmeli yakalama (3 sn)", ""),
    ("clipboard", "Panodan yükle", ""),
    ("reopen", "Düzenleyiciyi aç", ""),
    ("history", "Geçmişi aç", ""),
    ("measure", "Ekranda piksel ölç", "Ctrl+Shift+6"),
];

fn known_folder(id: &GUID, env: &str) -> PathBuf {
    // SAFETY: dönen dize sıfırla biter ve CoTaskMemFree ile bir kez bırakılır.
    unsafe {
        if let Ok(p) = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None) {
            let s = p.to_string();
            CoTaskMemFree(Some(p.0 as *const _));
            if let Ok(s) = s { return s.into(); }
        }
    }
    std::env::var_os(env).map(PathBuf::from).unwrap_or_default()
}
fn pictures(sub: &str) -> String {
    let mut p = known_folder(&FOLDERID_Pictures, "USERPROFILE");
    p.push(sub);
    p.to_string_lossy().into_owned()
}
fn file_path(app: &str) -> PathBuf { known_folder(&FOLDERID_RoamingAppData, "APPDATA").join(app).join("settings.json") }

static CURRENT: LazyLock<Mutex<Settings>> = LazyLock::new(Default::default);
/// Testler gerçek ayar dosyasını değiştirmesin.
pub static READ_ONLY: AtomicBool = AtomicBool::new(false);

fn lock() -> MutexGuard<'static, Settings> { CURRENT.lock().unwrap_or_else(|e| e.into_inner()) }

/// Ayarlar üzerinde işlem. f içinden with/cur/save/style_for çağrılmamalı (kilitlenir).
pub fn with<T>(f: impl FnOnce(&mut Settings) -> T) -> T { f(&mut lock()) }
impl Settings {
    /// Komutun kısayolu; `slot` 0 birinci, 1 ikinci. Atanmamışsa boş.
    pub fn hotkey(&self, id: &str, slot: usize) -> &str { [&self.hotkeys, &self.hotkeys2][slot].get(id).map_or("", |s| s) }
    /// Kısayolu atar; aynı tuş başka yerdeyse oradan kalkar. Birinci boşalırsa ikinci onun yerine geçer.
    pub fn set_hotkey(&mut self, id: &str, slot: usize, combo: &str) {
        if !combo.is_empty() { for m in [&mut self.hotkeys, &mut self.hotkeys2] { for v in m.values_mut() { if v.eq_ignore_ascii_case(combo) { v.clear(); } } } }
        [&mut self.hotkeys, &mut self.hotkeys2][slot].insert(id.into(), combo.into());
        self.hotkeys2.retain(|_, v| !v.is_empty());
        for (id, _, _) in COMMANDS { if self.hotkey(id, 0).is_empty() { if let Some(v) = self.hotkeys2.remove(id) { self.hotkeys.insert(id.into(), v); } } }
    }
}
pub fn cur() -> Settings { lock().clone() }
pub fn style_for(tool: &str) -> ToolStyle { with(|s| s.style_for(tool).clone()) }

fn read(p: &std::path::Path) -> Option<Settings> { Settings::from_json(&std::fs::read_to_string(p).ok()?).ok() }

pub fn load() {
    let path = file_path("Vizor");
    // Eski adla (Kadraj) kaydedilmiş ayarları bir kez taşı
    let old = file_path("Kadraj");
    if !READ_ONLY.load(Ordering::Relaxed) && !path.exists() && old.exists() {
        if let Some(mut s) = read(&old) {
            let pics = pictures("Kadraj");
            if s.folder == pics && !std::path::Path::new(&pics).is_dir() { s.folder = Settings::default().folder; }
            with(|c| *c = s);
            save();
        }
    }
    let mut s = if path.exists() { read(&path).unwrap_or_default() } else { cur() };
    for (id, _, def) in COMMANDS { s.hotkeys.entry(id.into()).or_insert_with(|| def.into()); }
    with(|c| *c = s);
}

/// Diske atomik yazar; hatalar yutulur.
pub fn save() {
    if READ_ONLY.load(Ordering::Relaxed) { return; }
    let path = file_path("Vizor");
    // Kilit yazma boyunca tutulur: eşzamanlı kayıtlar aynı .tmp dosyasında çakışmasın.
    let s = lock();
    let Some(dir) = path.parent() else { return };
    let tmp = path.with_extension("json.tmp");
    if std::fs::create_dir_all(dir).is_ok() && std::fs::write(&tmp, s.to_json()).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

// ---- Kısayol tuşları ----

/// WPF Key adı → sanal tuş kodu (A..Z, D0..D9, NumPad0..9, F1..F24 ayrıca hesaplanır).
const KEYS: &[(&str, u32)] = &[
    ("Cancel", 3), ("Back", 8), ("Tab", 9), ("Clear", 12), ("Return", 13), ("Enter", 13), ("Pause", 19), ("Capital", 20), ("CapsLock", 20),
    ("KanaMode", 21), ("HangulMode", 21), ("JunjaMode", 23), ("FinalMode", 24), ("HanjaMode", 25), ("KanjiMode", 25), ("Escape", 27),
    ("ImeConvert", 28), ("ImeNonConvert", 29), ("ImeAccept", 30), ("ImeModeChange", 31), ("Space", 32), ("PageUp", 33), ("Prior", 33),
    ("PageDown", 34), ("Next", 34), ("End", 35), ("Home", 36), ("Left", 37), ("Up", 38), ("Right", 39), ("Down", 40), ("Select", 41),
    ("Print", 42), ("Execute", 43), ("Snapshot", 44), ("PrintScreen", 44), ("Insert", 45), ("Delete", 46), ("Help", 47),
    ("LWin", 91), ("RWin", 92), ("Apps", 93), ("Sleep", 95), ("Multiply", 106), ("Add", 107), ("Separator", 108), ("Subtract", 109),
    ("Decimal", 110), ("Divide", 111), ("NumLock", 144), ("Scroll", 145), ("LeftShift", 160), ("RightShift", 161), ("LeftCtrl", 162),
    ("RightCtrl", 163), ("LeftAlt", 164), ("RightAlt", 165), ("BrowserBack", 166), ("BrowserForward", 167), ("BrowserRefresh", 168),
    ("BrowserStop", 169), ("BrowserSearch", 170), ("BrowserFavorites", 171), ("BrowserHome", 172), ("VolumeMute", 173), ("VolumeDown", 174),
    ("VolumeUp", 175), ("MediaNextTrack", 176), ("MediaPreviousTrack", 177), ("MediaStop", 178), ("MediaPlayPause", 179), ("LaunchMail", 180),
    ("SelectMedia", 181), ("LaunchApplication1", 182), ("LaunchApplication2", 183), ("Oem1", 186), ("OemSemicolon", 186), ("OemPlus", 187),
    ("OemComma", 188), ("OemMinus", 189), ("OemPeriod", 190), ("OemQuestion", 191), ("Oem2", 191), ("Oem3", 192), ("OemTilde", 192),
    ("AbntC1", 193), ("AbntC2", 194), ("NumPadComma", 194), ("OemOpenBrackets", 219), ("Oem4", 219), ("Oem5", 220), ("OemPipe", 220), ("Oem6", 221),
    ("OemCloseBrackets", 221), ("OemQuotes", 222), ("Oem7", 222), ("Oem8", 223), ("OemBackslash", 226), ("Oem102", 226), ("ImeProcessed", 229),
    ("OemAttn", 240), ("DbeAlphanumeric", 240), ("OemFinish", 241), ("DbeKatakana", 241), ("OemCopy", 242), ("DbeHiragana", 242),
    ("DbeSbcsChar", 243), ("OemAuto", 243), ("OemEnlw", 244), ("DbeDbcsChar", 244), ("OemBackTab", 245), ("DbeRoman", 245),
    ("DbeNoRoman", 246), ("Attn", 246), ("DbeEnterWordRegisterMode", 247), ("CrSel", 247), ("DbeEnterImeConfigureMode", 248), ("ExSel", 248),
    ("EraseEof", 249), ("DbeFlushString", 249), ("Play", 250), ("DbeCodeInput", 250), ("DbeNoCodeInput", 251), ("Zoom", 251),
    ("NoName", 252), ("DbeDetermineString", 252), ("Pa1", 253), ("DbeEnterDialogConversionMode", 253), ("OemClear", 254),
];

fn key_vk(n: &str) -> Option<u32> {
    // "01" gibi biçimler ad değildir: rakam kısmı başta sıfır içeremez.
    let num = |s: &str| if s.len() > 1 && s.starts_with('0') || !s.bytes().all(|b| b.is_ascii_digit()) { None } else { s.parse::<u32>().ok() };
    if let [c @ b'A'..=b'Z'] = n.as_bytes() { return Some(*c as u32); }
    if let Some(d) = n.strip_prefix("NumPad").and_then(num).filter(|d| *d <= 9) { return Some(96 + d); }
    if let Some(d) = n.strip_prefix('D').and_then(num).filter(|d| *d <= 9) { return Some(48 + d); }
    if let Some(d) = n.strip_prefix('F').and_then(num).filter(|d| (1..=24).contains(d)) { return Some(111 + d); }
    KEYS.iter().find(|k| k.0 == n).map(|k| k.1)
}

/// "Ctrl+Shift+2" → (MOD_* bitleri, sanal tuş kodu).
pub fn parse_hotkey(s: &str) -> Option<(u32, u32)> {
    let (mut mods, mut vk) = (0, 0);
    for p in s.split('+') {
        match p {
            "Ctrl" => mods |= 2,
            "Alt" => mods |= 1,
            "Shift" => mods |= 4,
            "Win" => mods |= 8,
            _ => {
                let p = p.trim();
                vk = match p.as_bytes() { [d @ b'0'..=b'9'] => *d as u32, _ => key_vk(p)? };
            }
        }
    }
    (vk != 0).then_some((mods, vk))
}

/// Tek başına kısayol olabilen, yazı yazmayan tuşlar: Pause, Page Up/Down, End, Home, Print Screen, Insert, menü tuşu, F1–F24, Scroll Lock, tarayıcı, ses, medya ve uygulama tuşları.
pub fn solo_key(vk: u32) -> bool { matches!(vk, 0x13 | 0x21..=0x24 | 0x2C | 0x2D | 0x5D | 0x70..=0x87 | 0x91 | 0xA6..=0xB7) ||
    // Brezilya klavyesinin ek tuşları (0xC2: sayısal takım virgülü). Klavye programları boş tuşu bunlara çevirir; etkin düzende yazı yazmıyorsa serbesttir.
    matches!(vk, 0xC1 | 0xC2) && unsafe { windows::Win32::UI::Input::KeyboardAndMouse::MapVirtualKeyW(vk, windows::Win32::UI::Input::KeyboardAndMouse::MAPVK_VK_TO_CHAR) } == 0 }

/// Sanal tuş kodunun ayar dosyasındaki adı.
pub fn key_name(vk: u32) -> Option<String> {
    Some(match vk {
        48..=57 | 65..=90 => (vk as u8 as char).to_string(),
        96..=105 => format!("NumPad{}", vk - 96),
        112..=135 => format!("F{}", vk - 111),
        44 => "PrintScreen".into(),
        0xC2 => "NumPadComma".into(),
        16 => "LeftShift".into(),
        17 => "LeftCtrl".into(),
        18 => "LeftAlt".into(),
        // Tabloda her kodun ilk adı WPF'in ToString sonucudur.
        _ => KEYS.iter().find(|k| k.1 == vk)?.0.into(),
    })
}

// ---- Dosya adı ----

const MONTHS: [&str; 12] = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];
const MONTHS_SHORT: [&str; 12] = ["Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara"];
const DAYS: [&str; 7] = ["Pazar", "Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi"];
const DAYS_SHORT: [&str; 7] = ["Paz", "Pzt", "Sal", "Çar", "Per", "Cum", "Cmt"];

fn leap(y: i32) -> bool { y % 4 == 0 && y % 100 != 0 || y % 400 == 0 }
/// 0 = Pazar.
fn weekday(y: i32, doy: i32) -> i32 { let p = y - 1; (p + p / 4 - p / 100 + p / 400 + doy).rem_euclid(7) }
fn weeks_in(y: i32) -> i32 { let first = weekday(y, 1); if first == 4 || leap(y) && first == 3 { 53 } else { 52 } }
fn iso_week(y: i32, doy: i32) -> i32 {
    let day = (weekday(y, doy) + 6) % 7 + 1;
    let w = (doy - day + 10) / 7;
    if w < 1 { weeks_in(y - 1) } else if w > weeks_in(y) { 1 } else { w }
}

pub fn file_name(template: &str, t: SYSTEMTIME) -> String {
    let (y, m, d, h) = (t.wYear as i32, (t.wMonth as usize).clamp(1, 12), t.wDay as i32, t.wHour);
    let doy = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334][m - 1] + d + (m > 2 && leap(y)) as i32;
    let wd = weekday(y, doy) as usize;
    let mut s = String::new();
    let mut it = template.chars().peekable();
    while let Some(c) = it.next() {
        if c != '%' || it.peek().is_none() { s.push(c); continue; }
        let c = it.next().unwrap();
        s += &match c {
            'Y' => format!("{y:04}"),
            'y' => format!("{:02}", y % 100),
            'm' => format!("{m:02}"),
            'b' => MONTHS_SHORT[m - 1].into(),
            'B' => MONTHS[m - 1].into(),
            'd' => format!("{d:02}"),
            'j' => doy.to_string(),
            'A' => DAYS[wd].into(),
            'a' => DAYS_SHORT[wd].into(),
            'W' => iso_week(y, doy).to_string(),
            'H' => format!("{h:02}"),
            'I' => ((h + 11) % 12 + 1).to_string(),
            'p' => if h < 12 { "ÖÖ" } else { "ÖS" }.into(),
            'M' => format!("{:02}", t.wMinute),
            'S' => format!("{:02}", t.wSecond),
            'Q' => ((m + 2) / 3).to_string(),
            '%' => "%".into(),
            _ => format!("%{c}"),
        };
    }
    let s: String = s.chars().map(|c| if c < ' ' || "\"<>|:*?\\/".contains(c) { '-' } else { c }).collect();
    let s = s.trim().trim_end_matches('.');
    if s.is_empty() { "Ekran".into() } else { s.into() }
}
