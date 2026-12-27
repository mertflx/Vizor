#![windows_subsystem = "windows"]
#![allow(dead_code)]
mod ai; mod app; mod canvas; mod daemon; mod doc; mod editor; mod geom; mod gfx; mod hdr; mod icons; mod library; mod ocr; mod output; mod overlay; mod pin; mod pixels; mod popups; mod prefs; mod redact; mod render; mod scroll; mod search; mod session; mod settings; mod stitch; mod test; mod theme; mod thumb; mod toast; mod ui; mod update; mod win;
use std::io::Write;

fn log(s: &str) { let mut p = std::path::PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()); p.push("Vizor"); let _ = std::fs::create_dir_all(&p); let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() }; if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p.join("hata.log")) { let _ = writeln!(f, "{}\n{s}\n", settings::file_name("%Y-%m-%d %H.%M.%S", t)); } }
/// Direct2D/WinRT nesneleri süreç kapanışında sırasız bırakılınca çıkış kodu bozuluyor; iş bitince doğrudan sonlanır.
pub fn quit(code: i32) -> ! { unsafe { use windows::Win32::System::Threading::*; let _ = TerminateProcess(GetCurrentProcess(), code as u32); } std::process::exit(code) }
fn main() {
    std::panic::set_hook(Box::new(|i| log(&i.to_string()))); let a: Vec<String> = std::env::args().skip(1).collect(); let a0 = a.first().map_or("", |s| s.as_str());
    if matches!(a0, "--selftest" | "--uitest" | "--tanit") { settings::READ_ONLY.store(true, std::sync::atomic::Ordering::Relaxed); } settings::load();
    match a0 {
        "--selftest" => { theme::apply(); quit(test::core(a.get(1).map_or(".", |s| s))) } "--uitest" => { theme::apply(); quit(test::ui(a.get(1).map_or(".", |s| s))) }
        "--tanit" => { theme::apply(); quit(test::promo(a.get(1).map_or(".", |s| s))) }
        "--is" => { theme::apply(); app::worker(a.get(1).map_or("reopen", |s| s)); quit(0); } "" => daemon::run(""), "--quiet" => daemon::run("-"), s if s.starts_with("--") => daemon::run(&s[2..]),
        f => { let p = std::path::absolute(f).unwrap_or_default(); if p.is_file() { daemon::run(&format!("open:{}", p.display())) } }
    }
}
