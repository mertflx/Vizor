//! Görseli varsayılan tarayıcıda görsel arama servisine gönderir (VisualSearch.cs karşılığı).
//! API anahtarı gerekmez: geçici bir yerel sayfa, görseli servisin kendi yükleme formuna POST eder.
use crate::geom::*;
use crate::output;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::Win32::Graphics::Imaging::{GUID_WICPixelFormat32bppBGRA, WICBitmapInterpolationModeFant};
use windows::Win32::System::Com::CoCreateGuid;

fn base64(d: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity((d.len() + 2) / 3 * 4);
    for c in d.chunks(3) {
        let n = c.iter().enumerate().fold(0u32, |n, (i, &b)| n | (b as u32) << (16 - 8 * i));
        for i in 0..4 { o.push(if i <= c.len() { T[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' }); }
    }
    o
}

/// `engine`: "google" (varsayılan) | "bing".
pub fn page(r: &Raster, engine: &str) -> Result<String, String> {
    let f = (1600.0 / r.w.max(r.h) as f64).min(1.0);
    let small;
    let b: &Raster = if f < 1.0 {
        let (w, h) = (((r.w as f64 * f).round() as i32).max(1), ((r.h as f64 * f).round() as i32).max(1));
        small = Raster::new(w, h, output::scale(&r.px, r.w, r.h, w, h, &GUID_WICPixelFormat32bppBGRA, WICBitmapInterpolationModeFant)?);
        &small
    } else { r };
    let data = base64(&output::jpg(b, 90)?);
    let ts = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let (url, field, name, raw) = match engine {
        "bing" => ("https://www.bing.com/images/search?view=detailv2&iss=sbiupload&FORM=SBIHMP&sbisrc=ImgPaste".to_string(), "imageBin", "Bing", true),
        _ => (format!("https://lens.google.com/v3/upload?hl=tr&ep=subb&re=df&st={ts}&vpw={}&vph={}", b.w, b.h), "encoded_image", "Google Lens", false),
    };
    let kind = if raw { "hidden" } else { "file" };
    Ok(format!(r#"<!doctype html><html lang="tr"><meta charset="utf-8"><meta name="referrer" content="no-referrer"><title>Vizör – Görsel arama</title>
<style>body{{font:16px "Segoe UI",sans-serif;display:grid;place-items:center;height:100vh;margin:0;background:#d9f26b;color:#16241a}}img{{max-width:320px;max-height:240px;border-radius:10px;display:block;margin:0 auto 18px}}@media(prefers-color-scheme:dark){{body{{background:#1a1a1a;color:#f2f2f0}}}}</style>
<div><img id="i" alt=""><p>{name} açılıyor…</p></div>
<form id="f" method="post" enctype="multipart/form-data" action="{url}"><input id="x" name="{field}" type="{kind}" hidden></form>
<script>
const d="{data}";document.getElementById("i").src="data:image/jpeg;base64,"+d;const x=document.getElementById("x");
if({raw})x.value=d;else{{const s=atob(d),a=new Uint8Array(s.length);for(let i=0;i<s.length;i++)a[i]=s.charCodeAt(i);const t=new DataTransfer();t.items.add(new File([a],"image.jpg",{{type:"image/jpeg"}}));x.files=t.files}}
setTimeout(()=>document.getElementById("f").submit(),60);
</script></html>"#))
}

/// Sayfayı geçici dosyaya yazıp açar. Görsel diskte kalmasın diye dosyayı 1 dakika sonra ÇAĞIRAN silmeli.
pub fn open(r: &Raster, engine: &str) -> Result<PathBuf, String> {
    let html = page(r, engine)?;
    let dir = std::env::temp_dir().join("Vizor");
    std::fs::create_dir_all(&dir).map_err(|e| format!("Klasör oluşturulamadı: {e}"))?;
    let id = unsafe { CoCreateGuid() }.map_err(|e| e.message())?.to_u128();
    let f = dir.join(format!("ara-{id:032x}.html"));
    std::fs::write(&f, html).map_err(|e| format!("Dosya yazılamadı: {e}"))?;
    if let Err(e) = output::open_url(&f.to_string_lossy()) {
        let _ = std::fs::remove_file(&f);
        return Err(e);
    }
    Ok(f)
}
