//! Sürekli açık kalan küçük süreç: yalnız kısayolları ve tepsi simgesini tutar. Çizim ve görüntü işleri için kısa ömürlü işçi başlatır.
use crate::{app, session, settings, update, win::{hs, inst, reg_class}};
use std::{cell::RefCell, os::windows::process::CommandExt, process::{Child, Command}, time::{Duration, Instant}};
use windows::core::*;
use windows::Win32::{Foundation::*, System::{DataExchange::COPYDATASTRUCT, ProcessStatus::EmptyWorkingSet, Threading::GetCurrentProcess}, UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}};

pub const RELOAD: u32 = WM_APP + 10; pub const ERRORS: u32 = WM_APP + 11; pub const SUSPEND: u32 = WM_APP + 12; pub const SWEEP: u32 = WM_APP + 13; pub const RENEW: u32 = WM_APP + 14; const TRAY: u32 = WM_APP + 1;
const T_CLICK: usize = 1; const T_SWEEP: usize = 2; const T_RETRY: usize = 3; const T_TRIM: usize = 4; const T_UPDATE: usize = 5;
#[derive(Default)] struct D { child: Option<(Child, Instant)>, errors: u32, queue: Vec<String>, taskbar: u32 }
thread_local! { static ST: RefCell<D> = Default::default(); }

pub fn find() -> Option<HWND> { unsafe { FindWindowExW(Some(HWND_MESSAGE), None, w!("Vizor.Bekci"), None).ok() } }
fn worker() -> Option<HWND> { unsafe { FindWindowExW(Some(HWND_MESSAGE), None, w!("Vizor.Is"), None).ok() } }
pub fn ask(m: u32, w: usize) -> u32 { match find() { Some(h) => { let mut r = 0usize; unsafe { SendMessageTimeoutW(h, m, WPARAM(w), LPARAM(0), SMTO_NORMAL, 2000, Some(&mut r)); } r as u32 } None => 0 } }
pub fn post(m: u32) { if let Some(h) = find() { unsafe { let _ = PostMessageW(Some(h), m, WPARAM(0), LPARAM(0)); } } }
pub fn text_of(l: LPARAM) -> Option<String> { unsafe { let c = &*(l.0 as *const COPYDATASTRUCT); if c.dwData != 0x565A || c.cbData > 65536 || c.lpData.is_null() { return None; } Some(String::from_utf16_lossy(std::slice::from_raw_parts(c.lpData as *const u16, c.cbData as usize / 2))) } }
pub fn send_text(h: HWND, s: &str) -> bool { let (_v, c) = app::data(s); let mut r = 0usize; unsafe { let mut pid = 0; GetWindowThreadProcessId(h, Some(&mut pid)); let _ = AllowSetForegroundWindow(pid); SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&c as *const _ as isize), SMTO_ABORTIFHUNG, 2000, Some(&mut r)); } r == 1 }

/// Komutu çalışan işçiye verir, yoksa işçi başlatır.
fn go(h: HWND, cmd: &str) {
    if let Some(w) = worker() { if send_text(w, cmd) { return; } }
    ST.with_borrow_mut(|d| {
        let alive = d.child.as_mut().is_some_and(|(c, t)| matches!(c.try_wait(), Ok(None)) && t.elapsed() < Duration::from_millis(1500)); if alive { d.queue.push(cmd.into()); unsafe { SetTimer(Some(h), T_RETRY, 25, None); } return; } // işçi henüz açılıyor (ya da kapanıyor): kısa süre sonra yeniden dene
        if let Ok(c) = Command::new(std::env::current_exe().unwrap_or_default()).args(["--is", cmd]).creation_flags(0).spawn() { unsafe { let _ = AllowSetForegroundWindow(c.id()); } d.child = Some((c, Instant::now())); }
    });
    unsafe { SetTimer(Some(h), T_TRIM, 3000, None); }
}
/// Kısayol numarası 100 + 20·sıra + komut; hata maskesinde ikinci kısayollar üst 16 bittedir.
fn hotkeys(h: HWND, on: bool) {
    for i in 0..40 { unsafe { let _ = UnregisterHotKey(Some(h), 100 + i); } } if !on { return; } let mut e = 0; let s = settings::cur();
    for (n, (i, c)) in (0..2).flat_map(|n| settings::COMMANDS.iter().enumerate().map(move |c| (n, c))) { let k = s.hotkey(c.0, n); if k.is_empty() { continue; } let ok = settings::parse_hotkey(k).is_some_and(|(m, v)| unsafe { RegisterHotKey(Some(h), (100 + 20 * n + i) as i32, HOT_KEY_MODIFIERS(m | 0x4000), v).is_ok() }); if !ok { e |= 1 << (16 * n + i); } } ST.with_borrow_mut(|d| d.errors = e);
}
fn tray(m: NOTIFY_ICON_MESSAGE) { let h = HWND(MAIN.get() as _); unsafe {
    let mut n = NOTIFYICONDATAW { cbSize: size_of::<NOTIFYICONDATAW>() as u32, hWnd: h, uID: 1, uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP, uCallbackMessage: TRAY, ..Default::default() }; for (d, s) in n.szTip.iter_mut().zip("Vizor".encode_utf16()) { *d = s; }
    if m != NIM_DELETE { let s = GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem()); n.hIcon = LoadImageW(Some(inst()), PCWSTR(1 as _), IMAGE_ICON, s, s, LR_SHARED).map(|i| HICON(i.0)).unwrap_or_default(); } let _ = Shell_NotifyIconW(m, &n);
} }
/// Görsel arama için yazılan geçici sayfaları siler: görsel diskte kalmasın.
fn sweep() { if let Ok(d) = std::fs::read_dir(std::env::temp_dir().join("Vizor")) { for f in d.flatten() { let n = f.file_name().to_string_lossy().into_owned(); if n.starts_with("ara-") && n.ends_with(".html") { let _ = std::fs::remove_file(f.path()); } } } }

unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    match m {
        WM_HOTKEY => { if let Some(c) = settings::COMMANDS.get(w.0.wrapping_sub(100) % 20) { go(h, c.0); } } WM_COPYDATA => { if let Some(s) = text_of(l) { ST.with_borrow_mut(|d| d.queue.push(s)); SetTimer(Some(h), T_RETRY, 1, None); } return LRESULT(1); }
        TRAY => match l.0 as u32 { WM_LBUTTONUP => { SetTimer(Some(h), T_CLICK, 220, None); } WM_RBUTTONUP => go(h, "tray"), _ => {} },
        WM_TIMER => { let _ = KillTimer(Some(h), w.0); match w.0 { T_CLICK => go(h, "area"), T_SWEEP => sweep(), T_UPDATE => { update::clean_old(); if update::due() { go(h, "autoupdate"); } else { SetTimer(Some(h), T_TRIM, 3000, None); } SetTimer(Some(h), T_UPDATE, 3_600_000, None); } T_TRIM => { ST.with_borrow_mut(|d| if d.child.as_mut().is_some_and(|c| !matches!(c.0.try_wait(), Ok(None))) { d.child = None; }); let _ = EmptyWorkingSet(GetCurrentProcess()); } T_RETRY => for c in ST.with_borrow_mut(|d| std::mem::take(&mut d.queue)) { go(h, &c); }, _ => {} } }
        RELOAD => { settings::load(); hotkeys(h, true); return LRESULT(ST.with_borrow(|d| d.errors) as isize); } ERRORS => return LRESULT(ST.with_borrow(|d| d.errors) as isize), SUSPEND => hotkeys(h, w.0 == 0), SWEEP => { SetTimer(Some(h), T_SWEEP, 60_000, None); }
        // İşçi exe'yi yenisiyle değiştirdi: aynı yoldan yenisi açılır, oturum silinmeden yer bırakılır
        RENEW => if Command::new(std::env::current_exe().unwrap_or_default()).arg("--yenilendi").spawn().is_ok() { tray(NIM_DELETE); hotkeys(h, false); PostQuitMessage(0); },
        WM_CLOSE | WM_ENDSESSION if m == WM_CLOSE || w.0 != 0 => { tray(NIM_DELETE); hotkeys(h, false); if let Some(w) = worker() { let mut r = 0usize; SendMessageTimeoutW(w, WM_CLOSE, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 2000, Some(&mut r)); } session::wipe(); sweep(); PostQuitMessage(0); } WM_QUERYENDSESSION => return LRESULT(1),
        _ => { if m != 0 && m == ST.with_borrow(|d| d.taskbar) { tray(NIM_ADD); return LRESULT(0); } return DefWindowProcW(h, m, w, l); }
    } LRESULT(0)
} }
/// `cmd`: başlangıç komutu; boşsa karşılama bildirimi, "-" ise sessiz.
pub fn run(cmd: &str) {
    let renewed = cmd == "yenilendi"; if renewed { for _ in 0..100 { if find().is_none() { break; } std::thread::sleep(Duration::from_millis(50)); } }
    if let Some(h) = find() { unsafe { let mut p = 0; GetWindowThreadProcessId(h, Some(&mut p)); let _ = AllowSetForegroundWindow(p); } if cmd != "-" { send_text(h, if cmd.is_empty() { "reopen" } else { cmd }); } return; }
    if !renewed { session::wipe(); } sweep(); update::clean_new(); reg_class(w!("Vizor.Bekci"), Some(wp), Default::default());
    unsafe {
        // Tepsi "TaskbarCreated" yayınını yalnız üst düzey pencereler alır; komutlar için ileti penceresi ayrı durur
        let top = CreateWindowExW(WS_EX_TOOLWINDOW, w!("Vizor.Bekci"), &hs("Vizor"), WS_POPUP, 0, 0, 0, 0, None, None, Some(inst()), None); let Ok(h) = CreateWindowExW(Default::default(), w!("Vizor.Bekci"), None, Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(inst()), None) else { return };
        MAIN.set(h.0 as isize); ST.with_borrow_mut(|d| d.taskbar = RegisterWindowMessageW(w!("TaskbarCreated"))); let _ = top; hotkeys(h, true); tray(NIM_ADD); if cmd.is_empty() { go(h, "hello"); } else if cmd != "-" { go(h, cmd); } if ST.with_borrow(|d| d.errors) != 0 && !cmd.is_empty() { go(h, "clash"); }
        SetTimer(Some(h), T_TRIM, 3000, None); SetTimer(Some(h), T_UPDATE, 60_000, None); let mut m = MSG::default(); while GetMessageW(&mut m, None, 0, 0).as_bool() { DispatchMessageW(&m); }
    }
}
thread_local! { static MAIN: std::cell::Cell<isize> = const { std::cell::Cell::new(0) }; }
