//! İşçi süreç kapanırken açık belgeleri diske bırakır, sonraki işçi kaldığı yerden sürdürür.
//! Görüntüler `<id>.png`, belgeler `<sıra>.json` olarak yazılır; böylece büyük pikseller bir kez kaydedilir.
use crate::{doc::*, geom::*, output};
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, collections::{HashMap, HashSet}, fs, path::{Path, PathBuf}, sync::{Arc, Weak}};

pub fn dir() -> PathBuf { let mut p = PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()); p.push(if crate::settings::READ_ONLY.load(std::sync::atomic::Ordering::Relaxed) { "Vizor\\oturum-sinama" } else { "Vizor\\oturum" }); p }
pub fn wipe() { let _ = fs::remove_dir_all(dir()); }
thread_local! { static LIVE: RefCell<HashMap<u64, Weak<Raster>>> = Default::default(); }
fn png(id: u64) -> PathBuf { dir().join(format!("{id}.png")) }
pub fn find(id: u64) -> Option<Img> {
    if let Some(r) = LIVE.with_borrow(|l| l.get(&id).and_then(Weak::upgrade)) { return Some(r); } let i = output::load_file(&png(id)).ok()?; let i = Arc::try_unwrap(i).ok()?; let i = Raster::with_id(i.w, i.h, i.px, id); LIVE.with_borrow_mut(|l| l.insert(id, Arc::downgrade(&i))); Some(i)
}
pub mod img {
    use super::*; pub fn serialize<S: serde::Serializer>(i: &Img, s: S) -> Result<S::Ok, S::Error> { s.serialize_u64(i.id) }
    pub fn deserialize<'d, D: serde::Deserializer<'d>>(d: D) -> Result<Img, D::Error> { let id = u64::deserialize(d)?; find(id).ok_or_else(|| serde::de::Error::custom("görüntü yok")) }
}
pub mod opt_img {
    use super::*; pub fn serialize<S: serde::Serializer>(i: &Option<Img>, s: S) -> Result<S::Ok, S::Error> { i.as_ref().map(|i| i.id).serialize(s) }
    pub fn deserialize<'d, D: serde::Deserializer<'d>>(d: D) -> Result<Option<Img>, D::Error> { match Option::<u64>::deserialize(d)? { None => Ok(None), Some(id) => find(id).map(Some).ok_or_else(|| serde::de::Error::custom("görüntü yok")) } }
}
fn atomic(p: &Path, b: &[u8]) -> bool { let t = p.with_extension(format!("{:?}-yeni", std::thread::current().id()).replace(['(', ')'], "")); fs::write(&t, b).is_ok() && fs::rename(&t, p).is_ok() }
/// Görüntü henüz yazılmadıysa arka planda yazar.
pub fn keep(i: &Img) {
    if LIVE.with_borrow_mut(|l| { l.retain(|_, w| w.strong_count() > 0); l.insert(i.id, Arc::downgrade(i)).is_some() }) { return; }
    let i = i.clone(); crate::win::bg(move || { write_png(&i); }, |_| {});
}
fn write_png(i: &Raster) -> bool { let p = png(i.id); if p.exists() { return true; } let _ = fs::create_dir_all(dir()); output::png_fast(i).is_ok_and(|b| atomic(&p, &b)) }

#[derive(Serialize, Deserialize, Default, Clone)] pub struct Index { pub docs: Vec<u64>, pub cur: i32, pub clip: Option<Ann>, pub area: Option<IR> }
pub fn index() -> Index { fs::read(dir().join("oturum.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Index { cur: -1, ..Default::default() }) }
pub fn save_index(i: &Index) { let _ = fs::create_dir_all(dir()); if let Some(m) = i.clip.as_ref().and_then(|a| a.image.as_ref()) { write_png(m); } let _ = serde_json::to_vec(i).map(|b| atomic(&dir().join("oturum.json"), &b)); }
pub fn save_doc(id: u64, d: &Doc) { let _ = fs::create_dir_all(dir()); let v = d.rasters(); std::thread::scope(|s| for i in &v { s.spawn(move || write_png(i)); }); let _ = serde_json::to_vec(&(v.iter().map(|r| r.id).collect::<Vec<_>>(), d)).map(|b| atomic(&dir().join(format!("{id}.json")), &b)); }
pub fn load_doc(id: u64) -> Option<Doc> { let b = fs::read(dir().join(format!("{id}.json"))).ok()?; serde_json::from_slice::<(Vec<u64>, Doc)>(&b).ok().map(|x| x.1) }
/// Artık hiçbir belgenin kullanmadığı dosyaları siler.
pub fn sweep(ix: &Index) {
    let mut keep: HashSet<String> = ix.docs.iter().map(|d| format!("{d}.json")).collect(); keep.insert("oturum.json".into()); if let Some(m) = ix.clip.as_ref().and_then(|a| a.image.as_ref()) { keep.insert(format!("{}.png", m.id)); }
    for d in &ix.docs { let Ok(b) = fs::read(dir().join(format!("{d}.json"))) else { continue }; match serde_json::from_slice::<(Vec<u64>, serde::de::IgnoredAny)>(&b) { Ok((v, _)) => keep.extend(v.iter().map(|i| format!("{i}.png"))), Err(_) => return } }
    if let Ok(e) = fs::read_dir(dir()) { for f in e.flatten() { if !keep.contains(&f.file_name().to_string_lossy().into_owned()) { let _ = fs::remove_file(f.path()); } } }
}
