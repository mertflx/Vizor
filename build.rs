// Simge, sürüm bilgisi ve manifest: Windows SDK'daki rc.exe ile.
use std::{env, fs, path::Path, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=vizor.rc"); println!("cargo:rerun-if-changed=Vizor.ico"); println!("cargo:rerun-if-changed=app.manifest");
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("vizor.res"); let bin = Path::new("C:/Program Files (x86)/Windows Kits/10/bin");
    let rc = fs::read_dir(bin).unwrap().filter_map(|d| Some(d.ok()?.path().join("x64/rc.exe"))).filter(|p| p.exists()).max().expect("rc.exe bulunamadı");
    assert!(Command::new(rc).args(["/nologo", "/fo"]).arg(&out).arg("vizor.rc").status().unwrap().success()); println!("cargo:rustc-link-arg-bins={}", out.display());
    // Yalnız güncellemede gereken kitaplıklar ilk çağrıda yüklensin: arka plan süreci küçük kalsın
    for a in ["delayimp.lib", "/DELAYLOAD:winhttp.dll", "/DELAYLOAD:bcrypt.dll"] { println!("cargo:rustc-link-arg-bins={a}"); }
    println!("cargo:rerun-if-env-changed=VIZOR_SINAMA_KAPISI");
}
