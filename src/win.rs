//! Pencere, ileti döngüsü, zamanlayıcı ve monitör yardımcıları. Fare konumları fiziksel istemci pikselidir.
use crate::{geom::*, gfx::{self, Surface, P}};
use std::{any::Any, cell::{Cell, RefCell}, collections::{HashMap, VecDeque}, path::PathBuf, rc::{Rc, Weak}, sync::Mutex};
use windows::core::*;
use windows::Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::{LibraryLoader::GetModuleHandleW, SystemInformation::GetTickCount64}, UI::{Controls::{MARGINS, WM_MOUSELEAVE}, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}};

#[derive(Clone, Debug)]
pub enum Ev {
    Move(Pt), Leave, Down { b: u8, p: Pt, n: u32 }, Up { b: u8, p: Pt }, Wheel { d: f64, p: Pt }, Key { vk: u16, down: bool, rep: bool }, Char(u16),
    Focus(bool), Active(bool), Timer(usize), Resize, Dpi, Close, Destroyed, Drop(PathBuf), Theme, Moved,
}
pub struct Shadow { pub q: R, pub rad: f64, pub blur: f64, pub dx: f64, pub dy: f64, pub op: f64 }
pub trait Win: 'static {
    fn paint(&mut self, c: &Rc<Core>, p: &P);
    fn ev(&mut self, _c: &Rc<Core>, _e: &Ev) -> bool { false }
    /// Katmanlı pencerede içeriğin altındaki gölge (fiziksel piksel).
    fn shadow(&self, _c: &Core) -> Option<Shadow> { None }
    /// Başlık çubuğu mu? (yalnız `frameless`)
    fn caption(&self, _c: &Core, _p: Pt) -> bool { false }
    fn min(&self) -> (f64, f64) { (0., 0.) }
    /// Kendi yüzeyini yöneten pencere (seçim ekranı) burada boyar ve true döndürür.
    fn paint_raw(&mut self, _c: &Core, _dc: HDC) -> bool { false }
}
#[derive(Default)]
pub struct Opt { pub title: &'static str, pub style: WINDOW_STYLE, pub ex: WINDOW_EX_STYLE, pub layered: bool, pub noact: bool, pub frameless: bool, pub owner: Option<HWND>, pub drop: bool }
pub struct Core { pub hwnd: HWND, pub k: Cell<f64>, pub size: Cell<(i32, i32)>, layered: bool, noact: bool, frameless: bool, alpha: Cell<u8>, surf: RefCell<Option<Surface>>, sh: RefCell<(i32, i32, Vec<u8>)>, posted: Cell<bool>, inside: Cell<bool>, placing: Cell<bool>, pub cur: Cell<PCWSTR>, dead: Cell<bool> }
pub struct Wnd<T> { pub c: Rc<Core>, pub b: RefCell<T> }

const WM_REDRAW: u32 = WM_APP + 1; const WM_DEFER: u32 = WM_APP + 2; const WM_BG: u32 = WM_APP + 3;
type Job = Box<dyn FnOnce()>;
#[derive(Default)] struct Loop { q: VecDeque<Job>, timers: HashMap<usize, Job>, next: usize, done: HashMap<usize, Box<dyn FnOnce(Box<dyn Any>)>>, wins: Vec<Weak<Core>>, hidden: Option<HWND>, depth: u32 }
thread_local! { static L: RefCell<Loop> = Default::default(); }
static BG: Mutex<Vec<(usize, Box<dyn Any + Send>)>> = Mutex::new(vec![]);

pub fn inst() -> HINSTANCE { unsafe { GetModuleHandleW(None).unwrap().into() } }
pub fn hs(s: &str) -> HSTRING { HSTRING::from(s) }
pub fn reg_class(name: PCWSTR, f: WNDPROC, style: WNDCLASS_STYLES) { unsafe {
    let ic = LoadIconW(Some(inst()), PCWSTR(1 as _)).unwrap_or_default(); RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, style, lpfnWndProc: f, hInstance: inst(), hIcon: ic, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), lpszClassName: name, ..Default::default() });
} }
fn hidden() -> HWND {
    if let Some(h) = L.with_borrow(|l| l.hidden) { return h; }
    unsafe extern "system" fn wp(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe { match m {
        WM_DEFER => { while let Some(j) = L.with_borrow_mut(|l| l.q.pop_front()) { job(j); } crate::app::check_exit(); LRESULT(0) }
        WM_TIMER => { let _ = KillTimer(Some(h), w.0); if let Some(j) = L.with_borrow_mut(|l| l.timers.remove(&w.0)) { job(j); } crate::app::check_exit(); LRESULT(0) }
        WM_BG => { let v = std::mem::take(&mut *BG.lock().unwrap()); for (id, r) in v { if let Some(f) = L.with_borrow_mut(|l| l.done.remove(&id)) { job(Box::new(move || f(r))); } } crate::app::check_exit(); LRESULT(0) }
        _ => DefWindowProcW(h, m, w, l),
    } } }
    reg_class(w!("Vizor.Ic"), Some(wp), Default::default()); let h = unsafe { CreateWindowExW(Default::default(), w!("Vizor.Ic"), None, Default::default(), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(inst()), None).unwrap() };
    L.with_borrow_mut(|l| l.hidden = Some(h)); h
}
fn job(j: Job) { L.with_borrow_mut(|l| l.depth += 1); j(); L.with_borrow_mut(|l| l.depth -= 1); }
/// İşi, açık olay işleyicileri bittikten sonra çalıştırır.
pub fn defer(f: impl FnOnce() + 'static) { let h = hidden(); L.with_borrow_mut(|l| l.q.push_back(Box::new(f))); unsafe { let _ = PostMessageW(Some(h), WM_DEFER, WPARAM(0), LPARAM(0)); } }
pub fn after(ms: u32, f: impl FnOnce() + 'static) -> usize { let h = hidden(); let id = L.with_borrow_mut(|l| { l.next += 1; let i = l.next; l.timers.insert(i, Box::new(f)); i }); unsafe { SetTimer(Some(h), id, ms, None); } id }
pub fn cancel(id: usize) { let h = hidden(); if L.with_borrow_mut(|l| l.timers.remove(&id)).is_some() { unsafe { let _ = KillTimer(Some(h), id); } } }
/// `job` arka planda, `done` sonucu arayüz iş parçacığında çalışır.
pub fn bg<R1: Send + 'static>(job: impl FnOnce() -> R1 + Send + 'static, done: impl FnOnce(R1) + 'static) {
    let h = hidden().0 as isize; let id = L.with_borrow_mut(|l| { l.next += 1; let i = l.next; l.done.insert(i, Box::new(move |b| if let Ok(v) = b.downcast::<R1>() { done(*v) })); i });
    std::thread::spawn(move || { let r = job(); BG.lock().unwrap().push((id, Box::new(r))); unsafe { let _ = PostMessageW(Some(HWND(h as _)), WM_BG, WPARAM(0), LPARAM(0)); } });
}
/// Bekleyen iş, zamanlayıcı ya da arka plan işi var mı?
pub fn pending() -> bool { L.with_borrow(|l| !l.done.is_empty() || !l.timers.is_empty() || !l.q.is_empty() || l.depth > 0) }

/// İletileri `stop` true olana ya da süre dolana kadar işler. Uygulama kapanıyorsa false.
pub fn pump(ms: Option<u32>, mut stop: impl FnMut() -> bool) -> bool { unsafe {
    let end = ms.map(|m| GetTickCount64() + m as u64); let mut m = MSG::default();
    loop {
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() { if m.message == WM_QUIT { PostQuitMessage(m.wParam.0 as i32); return false; } let _ = TranslateMessage(&m); DispatchMessageW(&m); if stop() { return true; } }
        if stop() { return true; } let left = match end { Some(e) => { let n = GetTickCount64(); if n >= e { return true; } (e - n) as u32 } None => 0xFFFF_FFFF };
        MsgWaitForMultipleObjectsEx(None, left, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
    }
} }
pub fn sleep(ms: u32) -> bool { pump(Some(ms), || false) }
pub fn run() { unsafe { let mut m = MSG::default(); while GetMessageW(&mut m, None, 0, 0).as_bool() { let _ = TranslateMessage(&m); DispatchMessageW(&m); } } }
use windows::Win32::UI::WindowsAndMessaging::{MsgWaitForMultipleObjectsEx, MWMO_INPUTAVAILABLE, QS_ALLINPUT};

pub fn windows() -> Vec<Rc<Core>> { L.with_borrow_mut(|l| { l.wins.retain(|w| w.upgrade().is_some_and(|c| !c.dead.get())); l.wins.iter().filter_map(|w| w.upgrade()).collect() }) }
pub fn any_visible() -> bool { windows().iter().any(|c| c.visible()) }

impl Core {
    pub fn redraw(&self) { if self.dead.get() { return; } unsafe { if !self.layered { let _ = InvalidateRect(Some(self.hwnd), None, false); } else if !self.posted.replace(true) { let _ = PostMessageW(Some(self.hwnd), WM_REDRAW, WPARAM(0), LPARAM(0)); } } }
    /// Yalnız `paint_raw` çağrılsın diye bir pikseli geçersiz kılar.
    pub fn poke(&self) { if !self.dead.get() { unsafe { let _ = InvalidateRect(Some(self.hwnd), Some(&RECT { left: 0, top: 0, right: 1, bottom: 1 }), false); } } }
    /// Gölge parametreleri boyut değişmeden değiştiyse yeniden hesaplatır.
    pub fn reshadow(&self) { self.sh.borrow_mut().2.clear(); self.redraw(); }
    pub fn visible(&self) -> bool { !self.dead.get() && unsafe { IsWindowVisible(self.hwnd).as_bool() } }
    pub fn alive(&self) -> bool { !self.dead.get() }
    pub fn show(&self, act: bool) { unsafe { let _ = ShowWindow(self.hwnd, if act { SW_SHOW } else { SW_SHOWNOACTIVATE }); } }
    pub fn hide(&self) { unsafe { let _ = ShowWindow(self.hwnd, SW_HIDE); } }
    pub fn close(&self) { let h = self.hwnd; if !self.dead.get() { defer(move || unsafe { if IsWindow(Some(h)).as_bool() { let _ = DestroyWindow(h); } }) } }
    pub fn activate(&self) { unsafe { let _ = SetForegroundWindow(self.hwnd); let _ = SetFocus(Some(self.hwnd)); } }
    pub fn capture(&self) { unsafe { SetCapture(self.hwnd); } }
    pub fn release(&self) { unsafe { let _ = ReleaseCapture(); } }
    pub fn timer(&self, id: usize, ms: u32) { unsafe { SetTimer(Some(self.hwnd), id, ms, None); } }
    pub fn kill(&self, id: usize) { unsafe { let _ = KillTimer(Some(self.hwnd), id); } }
    pub fn rect(&self) -> IR { win_rect(self.hwnd) }
    pub fn to_screen(&self, p: Pt) -> (i32, i32) { let mut q = POINT { x: p.x.round() as i32, y: p.y.round() as i32 }; unsafe { let _ = ClientToScreen(self.hwnd, &mut q); } (q.x, q.y) }
    pub fn set_alpha(&self, a: f64) { let v = (a.clamp(0., 1.) * 255.) as u8; if self.alpha.replace(v) != v { unsafe { let bf = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: v, AlphaFormat: 1 }; let _ = UpdateLayeredWindow(self.hwnd, None, None, None, None, None, COLORREF(0), Some(&bf), ULW_ALPHA); } } }
    /// Fiziksel pikselle yerleştirir; farklı ölçekli monitöre geçişte ölçek ilk çağrıda değiştiği için iki kez uygulanır.
    pub fn place(&self, q: IR, act: bool) { self.placing.set(true); unsafe { let f = SWP_NOZORDER | if act { Default::default() } else { SWP_NOACTIVATE }; for _ in 0..2 { let _ = SetWindowPos(self.hwnd, None, q.x, q.y, q.w, q.h, f); } } self.placing.set(false); self.k.set(dpi(self.hwnd)); }
    pub fn maximized(&self) -> bool { unsafe { IsZoomed(self.hwnd).as_bool() } }
    /// Son çizilen içerik (testler için; ekran yakalanmaz).
    pub fn snapshot(&self) -> Option<Img> { self.surf.borrow_mut().as_mut().map(|s| s.to_img()) }
    pub fn drop_surface(&self) { *self.surf.borrow_mut() = None; }
}
fn dpi(h: HWND) -> f64 { unsafe { GetDpiForWindow(h) as f64 / 96. } }
pub fn win_rect(h: HWND) -> IR { let mut q = RECT::default(); unsafe { if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut q as *mut _ as _, 16).is_err() { let _ = GetWindowRect(h, &mut q); } } rc(q) }
pub fn rc(q: RECT) -> IR { ir(q.left, q.top, q.right - q.left, q.bottom - q.top) }

impl<T: Win> Wnd<T> {
    pub fn new(b: T, o: Opt, q: IR) -> Rc<Wnd<T>> { unsafe {
        reg_class(w!("Vizor.Pencere"), Some(first), CS_DBLCLKS); let ex = o.ex | if o.layered { WS_EX_LAYERED | WS_EX_TOOLWINDOW } else { Default::default() } | if o.noact { WS_EX_NOACTIVATE } else { Default::default() };
        let h = CreateWindowExW(ex, w!("Vizor.Pencere"), &hs(o.title), o.style, q.x, q.y, q.w, q.h, o.owner, None, Some(inst()), None).expect("Pencere açılamadı");
        let mut cr = RECT::default(); let _ = GetClientRect(h, &mut cr);
        let c = Rc::new(Core { hwnd: h, k: Cell::new(dpi(h)), size: Cell::new((cr.right, cr.bottom)), layered: o.layered, noact: o.noact, frameless: o.frameless, alpha: Cell::new(255), surf: Default::default(), sh: Default::default(), posted: Cell::new(false), inside: Cell::new(false), placing: Cell::new(false), cur: Cell::new(IDC_ARROW), dead: Cell::new(false) });
        let w = Rc::new(Wnd { c: c.clone(), b: RefCell::new(b) }); SetWindowLongPtrW(h, GWLP_USERDATA, Rc::into_raw(w.clone()) as isize); SetWindowLongPtrW(h, GWLP_WNDPROC, proc::<T> as *const () as isize); L.with_borrow_mut(|l| l.wins.push(Rc::downgrade(&c)));
        no_transitions(h); if o.drop { DragAcceptFiles(h, true); }
        if o.frameless { let _ = DwmExtendFrameIntoClientArea(h, &MARGINS { cyBottomHeight: 1, ..Default::default() }); let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); let _ = GetClientRect(h, &mut cr); c.size.set((cr.right, cr.bottom)); }
        c.redraw(); w
    } }
    fn render(self: &Rc<Self>, dc: Option<HDC>) {
        let c = &self.c; c.posted.set(false); let (w, h) = c.size.get(); if w < 1 || h < 1 || c.dead.get() { return; } let Ok(mut b) = self.b.try_borrow_mut() else { let c = c.clone(); defer(move || c.redraw()); return };
        if let Some(dc) = dc { if b.paint_raw(c, dc) { return; } }
        let mut s = c.surf.borrow_mut(); if s.as_ref().is_none_or(|s| s.w != w || s.h != h) { *s = None; *s = Some(Surface::new(w, h, !c.layered)); } let s = s.as_mut().unwrap();
        if c.layered { let mut m = c.sh.borrow_mut(); if m.0 != w || m.1 != h || m.2.is_empty() { *m = (w, h, vec![0; (w * h * 4) as usize]); if let Some(q) = b.shadow(c) { gfx::shadow(&mut m.2, w, h, q.q, q.rad, q.blur, q.dx, q.dy, q.op); } } s.px().copy_from_slice(&m.2); }
        s.draw(|p| b.paint(c, p)); unsafe { let _ = GdiFlush(); }
        unsafe { match dc {
            Some(dc) => { let _ = BitBlt(dc, 0, 0, w, h, Some(s.dc), 0, 0, SRCCOPY); }
            None => { let bf = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: c.alpha.get(), AlphaFormat: 1 }; let _ = UpdateLayeredWindow(c.hwnd, None, None, Some(&SIZE { cx: w, cy: h }), Some(s.dc), Some(&POINT::default()), COLORREF(0), Some(&bf), ULW_ALPHA); }
        } }
    }
    /// Şimdi boyar (ilk kare gösterilmeden hazır olsun).
    pub fn draw_now(self: &Rc<Self>) { if self.c.layered { self.render(None) } else { unsafe { let _ = UpdateWindow(self.c.hwnd); } } }
    pub fn send(self: &Rc<Self>, e: Ev) -> bool { match self.b.try_borrow_mut() { Ok(mut b) => b.ev(&self.c, &e), Err(_) => { let w = self.clone(); defer(move || { if w.c.alive() { w.send(e); } }); false } } }
}
unsafe extern "system" fn first(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { unsafe { DefWindowProcW(h, m, w, l) } }
fn lp(l: LPARAM) -> Pt { pt((l.0 & 0xFFFF) as i16 as f64, ((l.0 >> 16) & 0xFFFF) as i16 as f64) }

unsafe extern "system" fn proc<T: Win>(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT { unsafe {
    let raw = GetWindowLongPtrW(h, GWLP_USERDATA) as *const Wnd<T>; if raw.is_null() { return DefWindowProcW(h, m, wp, l); }
    Rc::increment_strong_count(raw); let w = Rc::from_raw(raw); let c = &w.c; let def = || DefWindowProcW(h, m, wp, l); let z = LRESULT(0); let vis = || defer(crate::app::check_exit);
    match m {
        WM_PAINT => { let mut ps = PAINTSTRUCT::default(); let dc = BeginPaint(h, &mut ps); if !c.layered { w.render(Some(dc)); } let _ = EndPaint(h, &ps); z }
        WM_REDRAW => { if c.posted.get() { w.render(None); } z } WM_ERASEBKGND => LRESULT(1),
        WM_SIZE => { let s = ((l.0 & 0xFFFF) as i32, ((l.0 >> 16) & 0xFFFF) as i32); if wp.0 != 1 && s != c.size.get() { c.size.set(s); w.send(Ev::Resize); c.redraw(); } z }
        WM_MOVE => { w.send(Ev::Moved); z }
        WM_DPICHANGED => { c.k.set((wp.0 & 0xFFFF) as f64 / 96.); if !c.placing.get() && !c.layered { let q = &*(l.0 as *const RECT); let _ = SetWindowPos(h, None, q.left, q.top, q.right - q.left, q.bottom - q.top, SWP_NOZORDER | SWP_NOACTIVATE); } c.sh.borrow_mut().2.clear(); w.send(Ev::Dpi); c.redraw(); z }
        WM_MOUSEMOVE => { if !c.inside.replace(true) { let _ = TrackMouseEvent(&mut TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 }); } w.send(Ev::Move(lp(l))); z }
        WM_MOUSELEAVE => { c.inside.set(false); w.send(Ev::Leave); z }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN | WM_RBUTTONDBLCLK | WM_MBUTTONDOWN | WM_MBUTTONDBLCLK => { let b = match m { WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => 0, WM_RBUTTONDOWN | WM_RBUTTONDBLCLK => 1, _ => 2 }; w.send(Ev::Down { b, p: lp(l), n: if matches!(m, WM_LBUTTONDBLCLK | WM_RBUTTONDBLCLK | WM_MBUTTONDBLCLK) { 2 } else { 1 } }); z }
        WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP => { w.send(Ev::Up { b: match m { WM_LBUTTONUP => 0, WM_RBUTTONUP => 1, _ => 2 }, p: lp(l) }); z }
        WM_MOUSEWHEEL => { let s = lp(l); let mut q = POINT { x: s.x as i32, y: s.y as i32 }; let _ = ScreenToClient(h, &mut q); w.send(Ev::Wheel { d: ((wp.0 >> 16) & 0xFFFF) as i16 as f64, p: pt(q.x as f64, q.y as f64) }); z }
        WM_KEYDOWN | WM_SYSKEYDOWN | WM_KEYUP | WM_SYSKEYUP => { let down = matches!(m, WM_KEYDOWN | WM_SYSKEYDOWN); if w.send(Ev::Key { vk: wp.0 as u16, down, rep: down && l.0 & (1 << 30) != 0 }) { z } else { def() } }
        WM_CHAR => { w.send(Ev::Char(wp.0 as u16)); z } WM_SYSCHAR => z,
        WM_SETFOCUS | WM_KILLFOCUS => { w.send(Ev::Focus(m == WM_SETFOCUS)); z } WM_ACTIVATE => { w.send(Ev::Active(wp.0 & 0xFFFF != 0)); def() }
        WM_TIMER => { w.send(Ev::Timer(wp.0)); z } WM_CLOSE => { if !w.send(Ev::Close) { let _ = DestroyWindow(h); } z }
        WM_SHOWWINDOW => { if wp.0 == 0 { vis(); } def() } WM_MOUSEACTIVATE if c.noact => LRESULT(3),
        WM_SETCURSOR if l.0 & 0xFFFF == HTCLIENT as isize => { let k = c.cur.get(); let _ = SetCursor(if k.is_null() { None } else { LoadCursorW(None, k).ok() }); LRESULT(1) }
        WM_DROPFILES => { let d = HDROP(wp.0 as _); for i in 0..DragQueryFileW(d, 0xFFFF_FFFF, None) { let mut b = [0u16; 2048]; let n = DragQueryFileW(d, i, Some(&mut b)); w.send(Ev::Drop(String::from_utf16_lossy(&b[..n as usize]).into())); } DragFinish(d); z }
        WM_SETTINGCHANGE => { let k = if l.0 == 0 { String::new() } else { PCWSTR(l.0 as _).to_string().unwrap_or_default() }; if k == "ImmersiveColorSet" { defer(crate::theme::apply); } def() }
        WM_GETMINMAXINFO => { let q = w.b.try_borrow().map(|b| b.min()).unwrap_or((0., 0.)); let r = def(); if q.0 > 0. { let i = &mut *(l.0 as *mut MINMAXINFO); let k = c.k.get(); i.ptMinTrackSize = POINT { x: (q.0 * k) as i32, y: (q.1 * k) as i32 }; } r }
        WM_NCCALCSIZE if c.frameless && wp.0 != 0 => { let q = &mut *(l.0 as *mut RECT); if IsZoomed(h).as_bool() { let d = GetDpiForWindow(h); let i = GetSystemMetricsForDpi(SM_CXFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d); q.left += i; q.top += i; q.right -= i; q.bottom -= i; } z }
        WM_NCHITTEST if c.frameless => {
            let s = lp(l); let mut q = POINT { x: s.x as i32, y: s.y as i32 }; let _ = ScreenToClient(h, &mut q); let (cw, ch) = c.size.get(); let e = (6. * c.k.get()) as i32;
            if !IsZoomed(h).as_bool() { let (l0, r0, t, b) = (q.x < e, q.x >= cw - e, q.y < e, q.y >= ch - e); let v = match (l0, r0, t, b) { (true, _, true, _) => HTTOPLEFT, (_, true, true, _) => HTTOPRIGHT, (true, _, _, true) => HTBOTTOMLEFT, (_, true, _, true) => HTBOTTOMRIGHT, (true, ..) => HTLEFT, (_, true, ..) => HTRIGHT, (_, _, true, _) => HTTOP, (.., true) => HTBOTTOM, _ => 0 }; if v != 0 { return LRESULT(v as isize); } }
            LRESULT(if w.b.try_borrow().is_ok_and(|b| b.caption(c, pt(q.x as f64, q.y as f64))) { HTCAPTION } else { HTCLIENT } as isize)
        }
        WM_DESTROY => { w.send(Ev::Destroyed); c.dead.set(true); vis(); z }
        WM_NCDESTROY => { SetWindowLongPtrW(h, GWLP_USERDATA, 0); drop(Rc::from_raw(raw)); def() }
        _ => def(),
    }
} }

// ---- Klavye, imleç ----
pub fn key_down(vk: u16) -> bool { unsafe { GetKeyState(vk as i32) < 0 } }
pub fn key_async(vk: i32) -> bool { unsafe { GetAsyncKeyState(vk) as u16 & 0x8000 != 0 } }
pub fn ctrl() -> bool { key_down(0x11) } pub fn shift() -> bool { key_down(0x10) } pub fn alt() -> bool { key_down(0x12) }
pub fn cursor() -> (i32, i32) { let mut p = POINT::default(); unsafe { let _ = GetCursorPos(&mut p); } (p.x, p.y) }
pub fn set_cursor(x: i32, y: i32) { unsafe { let _ = SetCursorPos(x, y); } }
pub fn wheel(d: i32) { let i = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { mouseData: d as u32, dwFlags: MOUSEEVENTF_WHEEL, ..Default::default() } } }; unsafe { SendInput(&[i], size_of::<INPUT>() as i32); } }

// ---- DWM ----
fn attr(h: HWND, a: DWMWINDOWATTRIBUTE, v: i32) { unsafe { let _ = DwmSetWindowAttribute(h, a, &v as *const _ as _, 4); } }
pub fn no_transitions(h: HWND) { attr(h, DWMWA_TRANSITIONS_FORCEDISABLED, 1) }
pub fn cloak(h: HWND, on: bool) { attr(h, DWMWA_CLOAK, on as i32) }
pub fn dark_title(h: HWND, on: bool) { attr(h, DWMWA_USE_IMMERSIVE_DARK_MODE, on as i32) }
pub fn no_round(h: HWND) { attr(h, DWMWA_WINDOW_CORNER_PREFERENCE, 1) }
pub fn flush() { unsafe { let _ = DwmFlush(); } }

// ---- Monitör ve ekran ----
#[derive(Clone, Copy, Debug)] pub struct Mon { pub b: IR, pub work: IR, pub k: f64, pub primary: bool }
pub fn monitors() -> Vec<Mon> {
    unsafe extern "system" fn f(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL { unsafe { let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() }; let _ = GetMonitorInfoW(m, &mut i); let (mut x, mut y) = (96, 96); let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y); (*(l.0 as *mut Vec<Mon>)).push(Mon { b: rc(i.rcMonitor), work: rc(i.rcWork), k: x as f64 / 96., primary: i.dwFlags & 1 != 0 }); BOOL(1) } }
    let mut v: Vec<Mon> = vec![]; unsafe { let _ = EnumDisplayMonitors(None, None, Some(f), LPARAM(&mut v as *mut _ as isize)); } v
}
pub fn mon_at(x: f64, y: f64) -> Mon { let v = monitors(); v.iter().find(|m| m.b.has(x, y)).or(v.iter().find(|m| m.primary)).copied().unwrap_or(v[0]) }
pub fn mon_cursor() -> Mon { let (x, y) = cursor(); mon_at(x as f64, y as f64) }

/// Ekranın bir bölgesini BGRA olarak kopyalar (alfa 255).
pub fn grab(q: IR) -> Img { unsafe {
    let scr = GetDC(None); let dc = CreateCompatibleDC(Some(scr)); let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: q.w, biHeight: -q.h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
    let mut bits = std::ptr::null_mut(); let bmp = CreateDIBSection(Some(dc), &bi, DIB_RGB_COLORS, &mut bits, None, 0).expect("Ekran belleği ayrılamadı"); let old = SelectObject(dc, bmp.into()); let _ = BitBlt(dc, 0, 0, q.w, q.h, Some(scr), q.x, q.y, SRCCOPY | CAPTUREBLT); let _ = GdiFlush();
    let n = q.w as usize * q.h as usize; let mut v: Vec<u8> = Vec::with_capacity(n * 4); let s = std::slice::from_raw_parts(bits as *const u32, n); let d = v.as_mut_ptr() as *mut u32; for i in 0..n { d.add(i).write_unaligned(s[i] | 0xFF00_0000); } v.set_len(n * 4);
    SelectObject(dc, old); let _ = DeleteObject(bmp.into()); let _ = DeleteDC(dc); ReleaseDC(None, scr); crate::hdr::fix(q, &mut v); Raster::new(q.w, q.h, v)
} }
/// Bölgenin ortasındaki pencerenin (uygulama, başlık) adı; kendi pencerelerimiz atlanır.
pub fn label_at(q: IR) -> (String, String) {
    use windows::Win32::System::Threading::*; let (x, y) = ((q.x + q.w / 2) as f64, (q.y + q.h / 2) as f64); let mut pid = 0;
    let Some((h, _)) = windows_on_screen().into_iter().find(|(h, w)| w.has(x, y) && unsafe { GetWindowThreadProcessId(*h, Some(&mut pid)); pid != GetCurrentProcessId() }) else { return Default::default() };
    unsafe {
        let mut b = [0u16; 512]; let n = GetWindowTextW(h, &mut b); let title = String::from_utf16_lossy(&b[..n as usize]); let mut app = String::new();
        if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) { let mut b = [0u16; 1024]; let mut n = b.len() as u32; if QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok() { let f = PathBuf::from(String::from_utf16_lossy(&b[..n as usize])); if let Some(s) = f.file_stem() { let s = s.to_string_lossy(); let mut c = s.chars(); app = c.next().map(|a| a.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default(); } } let _ = CloseHandle(p); }
        (app, title)
    }
}
/// Görünen üst düzey pencereler, üstten alta.
pub fn visible_windows() -> Vec<IR> { windows_on_screen().into_iter().map(|w| w.1).collect() }
fn windows_on_screen() -> Vec<(HWND, IR)> {
    unsafe extern "system" fn f(h: HWND, l: LPARAM) -> BOOL { unsafe {
        let v = &mut *(l.0 as *mut Vec<(HWND, IR)>); if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() { return BOOL(1); } let mut cl = 0i32; if DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cl as *mut _ as _, 4).is_ok() && cl != 0 { return BOOL(1); }
        let mut b = [0u16; 128]; let n = GetClassNameW(h, &mut b); let c = String::from_utf16_lossy(&b[..n as usize]); if c == "Progman" || c == "WorkerW" || GetWindowLongW(h, GWL_EXSTYLE) & 0x20 != 0 { return BOOL(1); } let q = win_rect(h); if q.w > 8 && q.h > 8 { v.push((h, q)); } BOOL(1)
    } }
    let mut v = vec![]; unsafe { let _ = EnumWindows(Some(f), LPARAM(&mut v as *mut _ as isize)); } v
}
/// Tüm sanal masaüstünün dondurulmuş görüntüsü. x0/y0 negatif olabilir.
pub struct Shot { pub img: Img, pub x0: i32, pub y0: i32, pub mons: Vec<Mon>, pub wins: Vec<IR>, pub active: Option<IR> }
impl Shot {
    pub fn take() -> Shot {
        let mons = monitors(); let x0 = mons.iter().map(|m| m.b.x).min().unwrap(); let y0 = mons.iter().map(|m| m.b.y).min().unwrap(); let x1 = mons.iter().map(|m| m.b.right()).max().unwrap(); let y1 = mons.iter().map(|m| m.b.bottom()).max().unwrap();
        let img = grab(ir(x0, y0, x1 - x0, y1 - y0)); crate::hdr::release(); let fg = unsafe { GetForegroundWindow() }; Shot { img, x0, y0, mons, wins: visible_windows(), active: (!fg.is_invalid()).then(|| win_rect(fg)) }
    }
    pub fn crop(&self, q: IR) -> Img { self.img.crop(ir(q.x - self.x0, q.y - self.y0, q.w, q.h)) }
}
