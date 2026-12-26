//! Açık/koyu renkler. Limon yalnız dolgudur, üstüne her zaman `on_accent` gelir; yazı ve ince çizgide `ink` kullanılır.
use crate::{geom::*, settings, win};
use std::cell::Cell;
use windows::{core::w, Win32::System::Registry::*};

#[derive(Clone, Copy)] pub struct Th { pub dark: bool, pub bg: Col, pub panel: Col, pub field: Col, pub hover: Col, pub line: Col, pub text: Col, pub subtle: Col, pub accent: Col, pub on_accent: Col, pub ink: Col, pub canvas: Col, pub edge: Col, pub check_a: Col, pub check_b: Col }
pub const LIME: Col = rgb(0xD9, 0xF2, 0x6B); pub const INK: Col = rgb(0x16, 0x24, 0x1A);
const fn h(v: u32) -> Col { rgb((v >> 16) as u8, (v >> 8) as u8, v as u8) }
const LIGHT: Th = Th { dark: false, bg: h(0xFCFCFB), panel: h(0xFFFFFF), field: h(0xF2F2F0), hover: h(0xE9E9E6), line: h(0xDDDDD9), text: INK, subtle: h(0x656763), accent: LIME, on_accent: INK, ink: INK, canvas: h(0xEFEFEC), edge: h(0xCFCFCA), check_a: h(0xFFFFFF), check_b: h(0xEDEDEB) };
const DARK: Th = Th { dark: true, bg: h(0x1A1A1A), panel: h(0x232323), field: h(0x2D2D2D), hover: h(0x363636), line: h(0x3A3A3A), text: h(0xF2F2F0), subtle: h(0xA5A5A2), accent: LIME, on_accent: INK, ink: LIME, canvas: h(0x262626), edge: h(0x4A4A4A), check_a: h(0x303030), check_b: h(0x3A3A3A) };
thread_local! { static TH: Cell<Th> = const { Cell::new(DARK) }; }
pub fn th() -> Th { TH.get() }
fn system_dark() -> bool { let (mut v, mut n) = (1u32, 4u32); unsafe { let _ = RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"), w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)); } v == 0 }
pub fn apply() { let t = settings::cur().theme; TH.set(if t == "dark" || t == "system" && system_dark() { DARK } else { LIGHT }); for c in win::windows() { win::dark_title(c.hwnd, th().dark); c.redraw(); } }
