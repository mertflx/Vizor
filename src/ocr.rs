//! Windows'un yerleşik OCR motoru (çevrimdışı) + QR/barkod çözümü (Ocr.cs karşılığı).
use crate::geom::*;
use crate::output::scale;
use std::collections::HashSet;
use windows::core::HSTRING;
use windows::Globalization::Language;
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::Graphics::Imaging::{GUID_WICPixelFormat32bppPBGRA, WICBitmapInterpolationModeFant};
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

/// (dil etiketi, görünen ad)
pub fn languages() -> Vec<(String, String)> {
    let run = || -> windows::core::Result<Vec<(String, String)>> {
        OcrEngine::AvailableRecognizerLanguages()?.into_iter().map(|l| Ok((l.LanguageTag()?.to_string(), l.DisplayName()?.to_string()))).collect()
    };
    run().unwrap_or_default()
}

fn engine(tag: &str) -> Option<OcrEngine> {
    if !tag.is_empty() {
        let t = HSTRING::from(tag);
        if Language::IsWellFormed(&t).unwrap_or(false) {
            if let Ok(e) = Language::CreateLanguage(&t).and_then(|l| OcrEngine::TryCreateFromLanguage(&l)) { return Some(e); }
        }
    }
    OcrEngine::TryCreateFromUserProfileLanguages().ok().or_else(|| {
        let l = OcrEngine::AvailableRecognizerLanguages().ok()?.into_iter().next()?;
        OcrEngine::TryCreateFromLanguage(&l).ok()
    })
}

struct Line { x: f64, y: f64, r: f64, h: f64, text: String, words: Vec<Word> }
/// Sözcük ve görüntüdeki yeri (piksel).
pub type Word = (R, String);

/// Metni (ya da kodları) okur; ikinci değer "QR/barkod okundu" demektir.
/// Engelleyen çağrı: arayüz dışı bir iş parçacığından çağrılmalı.
pub fn read(img: &Raster, lang: &str, join_lines: bool) -> Result<(String, bool), String> {
    unsafe { let _ = RoInitialize(RO_INIT_MULTITHREADED); }
    let codes = codes(img);
    if !codes.is_empty() { return Ok((codes, true)); }
    let s = lines(scan(img, lang, 1.)?.0);
    Ok((if join_lines { join(&s) } else { s }, false))
}

/// Tanınan parçalar ve büyütülmüş görüntünün (x, y katsayısı, kenar payı) dönüşümü.
fn scan(img: &Raster, lang: &str, by: f64) -> Result<(Vec<Line>, (f64, f64, f64)), String> {
    let eng = engine(lang).ok_or("Windows'ta OCR dili kurulu değil. Ayarlar > OCR ve Yapay Zeka bölümünden dil ekleyebilirsin.")?;
    let (big, w, h, t) = enlarge(img, OcrEngine::MaxImageDimension().map_err(err)? as f64, by)?;
    Ok((recognize(&eng, &big, w, h).map_err(err)?, t))
}
/// Satır satır sözcükler, soldan sağa. Engelleyen çağrı. Motor bazen bir satırı tümden atlıyor; `by` ile başka ölçekte yeniden okunabilir.
pub fn words(img: &Raster, lang: &str, by: f64) -> Result<Vec<Vec<Word>>, String> {
    unsafe { let _ = RoInitialize(RO_INIT_MULTITHREADED); }
    let (parts, (kx, ky, pad)) = scan(img, lang, by)?;
    Ok(merge(parts).into_iter().map(|l| {
        let mut w: Vec<Word> = l.words.into_iter().map(|(q, t)| (r((q.x - pad) / kx, (q.y - pad) / ky, q.w / kx, q.h / ky), t)).collect();
        w.sort_by(|a, b| a.0.x.total_cmp(&b.0.x)); w
    }).collect())
}

fn err(e: windows::core::Error) -> String { format!("Metin tanınamadı: {}", e.message()) }

/// Küçük ekran yazıları büyütülünce belirgin biçimde daha iyi tanınıyor.
fn enlarge(img: &Raster, max: f64, by: f64) -> Result<(Vec<u8>, i32, i32, (f64, f64, f64)), String> {
    let f = (if img.h < 1400 && img.w < 2400 { 2.5f64 } else { 1.5 } * by).min(max / img.w.max(img.h) as f64);
    let (w, h) = (((img.w as f64 * f) as i32).max(40), ((img.h as f64 * f) as i32).max(40));
    let pad = if (w + 40) as f64 > max || (h + 40) as f64 > max { 0 } else { 20 };
    let premul = |p: &[u8]| { let a = p[3] as u32; let m = |c: u8| ((c as u32 * a + 127) / 255) as u8; [m(p[0]), m(p[1]), m(p[2]), p[3]] };
    let src: Vec<u8> = img.px.chunks_exact(4).flat_map(premul).collect();
    let scaled = scale(&src, img.w, img.h, w, h, &GUID_WICPixelFormat32bppPBGRA, WICBitmapInterpolationModeFant)?;
    // Zemin rengiyle kenar payı bırakılır.
    let c = img.at(0, 0);
    let bg = premul(&[c.b, c.g, c.r, c.a]);
    let (bw, bh) = (w + 2 * pad, h + 2 * pad);
    let mut big = bg.repeat(bw as usize * bh as usize);
    for y in 0..h {
        let d = ((y + pad) as usize * bw as usize + pad as usize) * 4;
        let s = y as usize * w as usize * 4;
        for (d, s) in big[d..d + w as usize * 4].chunks_exact_mut(4).zip(scaled[s..s + w as usize * 4].chunks_exact(4)) {
            let k = 255 - s[3] as u32;
            for i in 0..4 { d[i] = (s[i] as u32 + (d[i] as u32 * k + 127) / 255).min(255) as u8; }
        }
    }
    Ok((big, bw, bh, (w as f64 / img.w as f64, h as f64 / img.h as f64, pad as f64)))
}

fn recognize(eng: &OcrEngine, px: &[u8], w: i32, h: i32) -> windows::core::Result<Vec<Line>> {
    let writer = DataWriter::new()?;
    writer.WriteBytes(px)?;
    let bmp = SoftwareBitmap::CreateCopyFromBuffer(&writer.DetachBuffer()?, BitmapPixelFormat::Bgra8, w, h)?;
    let res = eng.RecognizeAsync(&bmp)?.join();
    let _ = bmp.Close();
    let mut out = Vec::new();
    for l in res?.Lines()? {
        let mut words = vec![]; let (mut x, mut y, mut r, mut b) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for word in l.Words()? {
            let q = word.BoundingRect()?; words.push((crate::geom::r(q.X as f64, q.Y as f64, q.Width as f64, q.Height as f64), word.Text()?.to_string()));
            x = x.min(q.X as f64); y = y.min(q.Y as f64);
            r = r.max(q.X as f64 + q.Width as f64); b = b.max(q.Y as f64 + q.Height as f64);
        }
        out.push(Line { x, y, r, h: b - y, text: l.Text()?.to_string(), words });
    }
    Ok(out)
}

/// Motor aynı satırı parçalara bölebiliyor: aynı hizadaki yakın parçalar birleştirilir, uzak sütunlar ayrı kalır.
fn merge(parts: Vec<Line>) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    for p in parts {
        let same = |q: &Line| (q.y + q.h).min(p.y + p.h) - q.y.max(p.y) > 0.5 * q.h.min(p.h) && q.x.max(p.x) - q.r.min(p.r) < 1.5 * q.h.max(p.h);
        match lines.iter_mut().find(|q| same(q)) {
            None => lines.push(p),
            Some(z) => {
                z.words.extend(p.words);
                let top = z.y.min(p.y);
                z.text = if z.x <= p.x { format!("{} {}", z.text, p.text) } else { format!("{} {}", p.text, z.text) };
                z.h = (z.y + z.h).max(p.y + p.h) - top;
                z.x = z.x.min(p.x); z.y = top; z.r = z.r.max(p.r);
            }
        }
    }
    lines
}
fn lines(parts: Vec<Line>) -> String {
    let lines = merge(parts);
    let mut o = String::new();
    let mut prev: Option<(f64, f64)> = None;
    for l in &lines {
        if let Some((y, h)) = prev { o.push_str(if l.y > y + h * 2.6 { "\n\n" } else { "\n" }); }
        o.push_str(&l.text);
        prev = Some((l.y, l.h));
    }
    o.trim().to_string()
}

/// Satır sonlarını kaldırır, tireyle bölünmüş sözcükleri birleştirir, paragrafları korur.
pub fn join(s: &str) -> String {
    s.replace('\r', "").split("\n\n").map(|p| {
        let c: Vec<char> = p.chars().collect();
        let mut o = String::with_capacity(p.len());
        let mut i = 0;
        while i < c.len() {
            if c[i] == '-' && i > 0 && c[i - 1].is_alphabetic() && c.get(i + 1) == Some(&'\n') && c.get(i + 2).is_some_and(|n| n.is_lowercase()) { i += 2; continue; }
            o.push(if c[i] == '\n' { ' ' } else { c[i] });
            i += 1;
        }
        o
    }).collect::<Vec<_>>().join("\n\n")
}

/// QR / DataMatrix / Aztec; birden çok, ters renkli ve döndürülmüş kodlar.
fn codes(img: &Raster) -> String {
    use rxing::{BarcodeFormat as F, DecodeHints};
    // Saydam pikseller beyaz sayılır.
    let luma: Vec<u8> = img.px.chunks_exact(4).map(|p| {
        let y = (7424 * p[0] as u32 + 38550 * p[1] as u32 + 19562 * p[2] as u32) >> 16;
        ((y * p[3] as u32 + 255 * (255 - p[3] as u32)) / 255) as u8
    }).collect();
    let mut hints = DecodeHints { TryHarder: Some(true), AlsoInverted: Some(true), PossibleFormats: Some(HashSet::from([F::QR_CODE, F::DATA_MATRIX, F::AZTEC])), ..Default::default() };
    let Ok(res) = rxing::helpers::detect_multiple_in_luma_with_hints(luma, img.w as u32, img.h as u32, &mut hints) else { return String::new() };
    let mut out: Vec<&str> = Vec::new();
    for t in res.iter().map(|x| x.getText()) {
        if !t.is_empty() && !out.contains(&t) { out.push(t); }
    }
    out.join("\n")
}
