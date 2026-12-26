//! Görüntüyü bir yapay zeka sohbetine götürür: panoya kopyalar, sohbeti varsayılan tarayıcıda açar ve yazı kutusu
//! hazır olunca yapıştırır. Siteler adresle görsel almadığı için tek ortak yol budur. Mesaj gönderilmez.
use std::{collections::HashSet, net::TcpStream, os::windows::process::CommandExt, process::Command, time::{Duration, Instant}};
use windows::core::BOOL;
use windows::Win32::{Foundation::*, System::{Com::*, DataExchange::GetClipboardSequenceNumber}, UI::{Accessibility::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};

/// (kimlik, ad, adres). İlki varsayılandır.
pub const SERVICES: [(&str, &str, &str); 13] = [
    ("chatgpt", "ChatGPT", "https://chatgpt.com/"),
    ("dot", "ChatGPT Dot", "https://chatgpt.com/dots"),
    ("claude", "Claude", "https://claude.ai/new"),
    ("perplexity", "Perplexity", "https://www.perplexity.ai/"),
    ("gemini", "Gemini", "https://gemini.google.com/app"),
    ("minimax", "MiniMax", "https://agent.minimax.io/"),
    ("opencode", "OpenCode", "http://localhost:4096/"),
    ("copilot", "Copilot", "https://copilot.microsoft.com/"),
    ("grok", "Grok", "https://grok.com/"),
    ("deepseek", "DeepSeek", "https://chat.deepseek.com/"),
    ("qwen", "Qwen", "https://chat.qwen.ai/"),
    ("mistral", "Mistral", "https://chat.mistral.ai/chat"),
    ("kimi", "Kimi", "https://www.kimi.com/"),
];
/// Bilinmeyen kimlik varsayılana döner.
fn service(id: &str) -> &'static (&'static str, &'static str, &'static str) { SERVICES.iter().find(|s| s.0 == id).unwrap_or(&SERVICES[0]) }
pub fn name(id: &str) -> &'static str { service(id).1 }
pub fn url(id: &str) -> &'static str { service(id).2 }

/// OpenCode bu bilgisayarda çalışan bir sunucudur; açık mı?
pub fn opencode_up() -> bool { TcpStream::connect_timeout(&([127, 0, 0, 1], 4096).into(), Duration::from_millis(300)).is_ok() }
/// Sunucuyu görünen bir komut penceresinde başlatır; tarayıcıyı kendisi açar.
pub fn opencode_start() -> Result<(), String> {
    const NEW_CONSOLE: u32 = 0x10; let home = std::env::var_os("USERPROFILE").unwrap_or_default();
    Command::new("cmd").args(["/k", "opencode web --port 4096"]).current_dir(home).creation_flags(NEW_CONSOLE).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// Adresin sunucu bölümü: "https://a.com/x" → "a.com". Tarayıcı şemayı gizlemiş olabilir.
fn host(u: &str) -> &str { let u = u.split_once("://").map_or(u, |x| x.1); let u = u.split(['/', '?', '#']).next().unwrap_or(""); u.strip_prefix("www.").unwrap_or(u) }
/// `u` sayfası bu hizmetin mi? Benzer adlı başka siteler sayılmaz.
pub fn same_site(u: &str, service_url: &str) -> bool { let h = host(u); !h.is_empty() && h.eq_ignore_ascii_case(host(service_url)) }

fn title(h: HWND) -> String { let mut b = [0u16; 512]; let n = unsafe { GetWindowTextW(h, &mut b) }; String::from_utf16_lossy(&b[..n as usize]) }
/// Tarayıcı açılmadan önceki pencereler: başlığı değişmeyen pencere yeni sekmeyi henüz göstermiyordur.
pub type Before = HashSet<(isize, String)>;
pub fn before() -> Before {
    unsafe extern "system" fn f(h: HWND, l: LPARAM) -> BOOL { unsafe { if IsWindowVisible(h).as_bool() { (*(l.0 as *mut Before)).insert((h.0 as isize, title(h))); } BOOL(1) } }
    let mut v = Before::new(); unsafe { let _ = EnumWindows(Some(f), LPARAM(&mut v as *mut _ as isize)); } v
}
pub fn clip_seq() -> u32 { unsafe { GetClipboardSequenceNumber() } }

#[derive(PartialEq, Clone, Copy)] enum Focus { No, Page, Field }
/// Klavye odağı hizmetin sayfasında mı, yazı kutusunda mı? Adres çubuğu sayfanın (Document) içinde olmadığı için sayılmaz.
fn focus(ui: &IUIAutomation, walk: &IUIAutomationTreeWalker, site: &str) -> Focus { unsafe {
    let Ok(first) = ui.GetFocusedElement() else { return Focus::No }; let kind = first.CurrentControlType().unwrap_or_default(); let mut e = first;
    for depth in 0..60 {
        if e.CurrentControlType().is_ok_and(|k| k == UIA_DocumentControlTypeId) {
            let u = e.GetCurrentPropertyValue(UIA_ValueValuePropertyId).map(|v| v.to_string()).unwrap_or_default();
            if same_site(&u, site) { return if depth > 0 && [UIA_EditControlTypeId, UIA_GroupControlTypeId, UIA_CustomControlTypeId].contains(&kind) { Focus::Field } else { Focus::Page }; }
        }
        match walk.GetParentElement(&e) { Ok(p) => e = p, Err(_) => break }
    } Focus::No
} }
fn paste() { let k = |vk: VIRTUAL_KEY, up: bool| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, ..Default::default() } } }; unsafe { SendInput(&[k(VK_CONTROL, false), k(VK_V, false), k(VK_V, true), k(VK_CONTROL, true)], size_of::<INPUT>() as i32); } }

/// Arka planda çalışır: sayfanın yazı kutusu odaklanınca Ctrl+V basar. Süre dolarsa ya da pano değişirse false; yanlış yere yapıştırmaz.
pub fn paste_when_ready(site: &str, before: Before, seq: u32, limit: Duration) -> bool { unsafe {
    let _ = CoInitializeEx(None, COINIT_MULTITHREADED); let Ok(ui) = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) else { return false }; let Ok(walk) = ui.ControlViewWalker() else { return false };
    let (t0, mut armed, mut state) = (Instant::now(), HashSet::new(), (Focus::No, 0isize, Instant::now()));
    while t0.elapsed() < limit {
        std::thread::sleep(Duration::from_millis(80)); if clip_seq() != seq { return false; }
        let h = GetForegroundWindow(); let id = h.0 as isize; if h.is_invalid() { continue; } if !before.contains(&(id, title(h))) { armed.insert(id); }
        // Aynı başlıklı eski sekme: yeni sekme açılana kadar beklenir, hiç değişmezse sekme zaten yenidir
        let f = if armed.contains(&id) || t0.elapsed() > Duration::from_secs(6) { focus(&ui, &walk, site) } else { Focus::No };
        if (f, id) != (state.0, state.1) { state = (f, id, Instant::now()); }
        // Kutu, sayfanın kodu yüklenmeden de görünebilir; bu yüzden odak bir süre yerinde kalmalı
        let need = match f { Focus::No => continue, Focus::Field => 900, Focus::Page => 5000 }; if state.2.elapsed() < Duration::from_millis(need) { continue; }
        if [VK_CONTROL, VK_SHIFT, VK_MENU, VK_LWIN, VK_RWIN].iter().any(|k| GetAsyncKeyState(k.0 as i32) < 0) { continue; }
        if GetForegroundWindow() == h { paste(); return true; }
    } false
} }
