//! Belgeyi çizer; ekran ve dışa aktarma aynı kodu kullanır.
use crate::{doc::*, geom::*, gfx::*, pixels};
use std::f64::consts::PI;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN};

pub fn stroke(a: &Ann) -> f64 { 1. + a.size }
pub fn font_px(a: &Ann) -> f64 { 10. + a.size * 5. }
fn counter_r(a: &Ann) -> f64 { 9. + a.size * 3.5 }
pub fn lens_r(a: &Ann) -> f64 { 30. + a.size * 14. }
fn hi_w(a: &Ann) -> f64 { 8. + a.size * 5. }
fn ink(c: Col) -> Col { if pixels::lum(c) > 0.42 { rgb(20, 26, 28) } else { WHITE } }
pub fn face(a: &Ann) -> (Font, i32) { if a.style == 2 { (Font::Hand, 700) } else { (Font::Ui, 600) } }
pub fn ann_text(a: &Ann) -> Text { let (f, w) = face(a); text(if a.text.is_empty() { " " } else { &a.text }, f, font_px(a), w) }
pub fn text_pad(a: &Ann) -> Pt { let p = if a.style == 1 { font_px(a) * 0.45 } else { 2. }; pt(p, if a.style == 1 { p * 0.6 } else { 2. }) }
pub fn text_box(a: &Ann) -> R { let f = ann_text(a); let p = text_pad(a); r(a.p[0].x, a.p[0].y, f.wt.max(4.) + 2. * p.x, f.h + 2. * p.y) }

pub fn bounds(a: &Ann) -> R {
    let mut s = stroke(a); let sq = |o: Pt, q: f64| r(o.x - q, o.y - q, 2. * q, 2. * q);
    match a.kind {
        Kind::Text => { let q = text_box(a); return if a.style == 1 && a.p.len() > 1 { q.union_pt(a.p[1]) } else { q }; }
        Kind::Counter => return sq(a.p[0], counter_r(a) + 2.), Kind::Magnifier => return sq(a.p[1], lens_r(a) + 5.).union_pt(a.p[0]), Kind::Image | Kind::Blur | Kind::Spotlight => return a.rect(),
        Kind::Arrow | Kind::Line => { let c = curve(a, 16); let b = c.iter().fold(R::pts(c[0], c[0]), |b, p| b.union_pt(*p)); let m = if a.kind == Kind::Arrow { 2.2 * s } else { s / 2. }; return b.inflate(m, m); }
        Kind::Highlight => s = hi_w(a), Kind::Ruler => s = 28., _ => {}
    }
    a.p.iter().fold(R::pts(a.p[0], a.p[0]), |b, p| b.union_pt(*p)).inflate(s / 2. + 1., s / 2. + 1.)
}
/// P0→P1 eğrisi; P[2] varsa eğrinin üzerinden geçtiği orta noktadır.
pub fn curve(a: &Ann, n: usize) -> Vec<Pt> {
    let (p0, p1) = (a.p[0], a.p[1]); let m = if a.p.len() > 2 { a.p[2] } else if a.style == 0 && a.kind == Kind::Arrow { let d = p1 - p0; p0 + d / 2. + d.perp() * 0.07 } else { return vec![p0, p1] };
    let c = m * 2. - (p0 + p1) / 2.; (0..=n).map(|i| { let t = i as f64 / n as f64; let u = 1. - t; p0 * (u * u) + c * (2. * u * t) + p1 * (t * t) }).collect()
}

fn arrow(p: &P, a: &Ann) {
    let s = stroke(a); let mut c = curve(a, 40); let len: f64 = c.windows(2).map(|w| (w[1] - w[0]).len()).sum(); if len < 1. { return; }
    if a.style == 1 { // Dolu: kuyruktan başa kalınlaşan gövde
        let head = (len * 0.5).min(s * 4.2); let (hw, w1, w0) = (head * 0.52, s * 0.62, s * 0.22); if c.len() == 2 { c = vec![c[0], (c[0] + c[1]) / 2., c[1]]; }
        let (mut l, mut rr, mut run, mut neck) = (vec![], vec![], 0., c[0]); let tip = *c.last().unwrap();
        for i in 0..c.len() - 1 {
            let seg = c[i + 1] - c[i]; let sl = seg.len(); let end = run + sl >= len - head * 0.82; let t = if end && sl > 0. { ((len - head * 0.82 - run) / sl).clamp(0., 1.) } else { 0. };
            let w = w0 + (w1 - w0) * run / len; let n = seg.norm().perp(); l.push(c[i] + n * w); rr.push(c[i] - n * w); if end { neck = c[i] + seg * t; break; } run += sl;
        }
        let dir = (tip - neck).norm(); let pn = dir.perp(); let bas = tip - dir * head; l.push(neck + pn * w1); rr.push(neck - pn * w1); rr.reverse(); l.extend([bas + pn * hw, tip, bas - pn * hw]); l.extend(rr); let g = poly(&l, true); p.geo(&g, a.color); p.s_geo(&g, a.color, (s * 0.4).min(3.), Pen::Round); return;
    }
    let pw = if a.style == 0 { s } else { s * 0.8 }; p.s_geo(&poly(&c, false), a.color, pw, Pen::Round); let n = c.len();
    let head = |tip: Pt, d: Pt, k1: f64, k2: f64| { let h = (len * 0.45).min(8. + s * 2.6); let d = d.norm(); let n = d.perp(); p.s_geo(&poly(&[tip - d * (h * k1) + n * (h * 0.62), tip, tip - d * (h * k2) - n * (h * 0.62)], false), a.color, pw, Pen::Round); };
    let q = (n / 6).max(1); let hand = a.style == 0; head(c[n - 1], c[n - 1] - c[(n - 1).saturating_sub(q)], if hand { 1.05 } else { 0.8 }, if hand { 0.78 } else { 0.8 }); if a.style == 3 { head(c[0], c[0] - c[q.min(n - 1)], 0.8, 0.8); }
}
fn hand_box(a: &Ann) -> Geo {
    let q = a.rect(); let mut z = a.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1; let mut rnd = || { z ^= z << 13; z ^= z >> 7; z ^= z << 17; (z >> 11) as f64 / (1u64 << 53) as f64 }; let j = (q.w.min(q.h) * 0.05).min(8.);
    if a.kind == Kind::Oval { // Başı ile sonu üst üste binen, hafif dengesiz elips
        let (st, sw, c, d) = (-2.2 + rnd() * 0.5, PI * 2. + 0.35, q.center(), j * 1.4); return smooth(&(0..=60).map(|i| { let t = i as f64 / 60.; let an = st + sw * t; let k = (t - 0.5) * 2. * d; pt(c.x + (q.w / 2. + k) * an.cos(), c.y + (q.h / 2. + k) * an.sin()) }).collect::<Vec<_>>());
    }
    let mut jj = || (rnd() - 0.5) * 2. * j; let mut c = |x: f64, y: f64| pt(x + jj() * 0.6, y + jj() * 0.6); let (s, p1, p2, p3) = (c(q.x, q.y), c(q.right(), q.y), c(q.right(), q.bottom()), c(q.x, q.bottom())); let e = pt(q.x + jj(), q.y - j * 0.8);
    path(|k| unsafe { k.BeginFigure(v2(s), D2D1_FIGURE_BEGIN_HOLLOW); let mut prev = s; for p in [p1, p2, p3, e] { let m = (prev + p) / 2. + (p - prev).norm().perp() * jj(); quad(k, m, p); prev = p; } k.EndFigure(D2D1_FIGURE_END_OPEN); })
}
fn int_rect(q: R) -> IR { let (x, y) = (q.x.floor() as i32, q.y.floor() as i32); ir(x, y, (q.right().ceil() as i32 - x).max(0), (q.bottom().ceil() as i32 - y).max(0)) }
fn cached(a: &Ann, key: CacheKey, f: impl FnOnce() -> Img) -> Img { let mut c = a.cache.borrow_mut(); if c.as_ref().is_none_or(|c| c.0 != key) { *c = Some((key, f())); } c.as_ref().unwrap().1.clone() }
fn mid(p: &P, t: &Text, c: Pt, col: Col) { p.text(t, pt(c.x - t.w / 2., c.y - t.h / 2.), col); }

fn item(p: &P, a: &Ann, d: &Doc) {
    let c = a.color; let s = stroke(a);
    match a.kind {
        Kind::Arrow => arrow(p, a), Kind::Line => p.s_geo(&poly(&curve(a, 40), false), c, s, match a.style { 1 => Pen::DashLine, 2 => Pen::DotLine, _ => Pen::Round }),
        Kind::Rect | Kind::Oval => {
            if a.style == 0 { p.s_geo(&hand_box(a), c, s, Pen::Round); return; } let q = a.rect(); let fill = match a.style { 3 => c, 2 => c.alpha(70), _ => CLEAR };
            if a.kind == Kind::Rect { if fill.a > 0 { p.rr(q, s * 0.9, fill); } p.s_rr(q, s * 0.9, c, s); } else { if fill.a > 0 { p.el(q.center(), q.w / 2., q.h / 2., fill); } p.s_el(q.center(), q.w / 2., q.h / 2., c, s); }
        }
        Kind::Pen => p.s_geo(&smooth(&a.p), c, s, Pen::Round),
        Kind::Highlight => {
            let g = g_widen(&smooth(&a.p), hi_w(a), a.style == 1); let q = pixels::clip(int_rect(bounds(a)), &d.raster); if q.w < 1 || q.h < 1 { p.geo(&g, c.alpha(110)); return; }
            // Gerçek çarpma karışımı: metin okunur kalır
            let i = cached(a, (d.raster.id, q, u32::from_be_bytes([c.a, c.r, c.g, c.b]) as u64, 0), || pixels::multiply(&d.raster.crop(q), c)); p.clip_geo(&g, 1.); p.img(&i, q.rf(), 1., None); p.pop();
        }
        Kind::Blur => {
            let q = pixels::clip(int_rect(a.rect()), &d.raster); if q.w < 1 || q.h < 1 { return; }
            let i = cached(a, (d.raster.id, q, a.size.to_bits(), a.style), || { let c = d.raster.crop(q); match a.style { 1 => pixels::blur(&c, (3. + a.size * 2.) as i32), 2 => pixels::erase_text(&c), 3 => pixels::erase(&d.raster, q), _ => pixels::pixelate(&c, (4. + a.size * 2.) as i32) } }); p.img(&i, q.rf(), 1., None);
        }
        Kind::Image => if let Some(i) = &a.image { p.img(i, a.rect(), a.opacity, None); },
        Kind::Counter => {
            let q = counter_r(a); let o = a.p[0]; let full = a.style == 0; p.el(o, q, q, if full { c } else { WHITE }); p.s_el(o, q, q, if full { WHITE } else { c }, if full { (q * 0.1).max(1.5) } else { (q * 0.16).max(2.) }); mid(p, &text(&a.number.to_string(), Font::Ui, q * 1.15, 600), o, if full { ink(c) } else { c });
        }
        Kind::Text => {
            let q = text_box(a); let at = q.tl() + text_pad(a); let t = ann_text(a);
            if a.style == 1 {
                let mut g = g_rr(q, q.h * 0.22); if a.p.len() > 1 && !q.has(a.p[1]) { let c = q.center(); let n = (a.p[1] - c).norm().perp() * (q.h * 0.3).min(q.w * 0.3); g = g_union(&g, &poly(&[c + n, a.p[1], c - n], true)); } p.geo(&g, c); p.text(&t, at, ink(c)); return;
            }
            let g = t.outline(at); p.s_geo(&g, ink(c).alpha(210), (font_px(a) * 0.13).max(2.5), Pen::Round); p.geo(&g, c);
        }
        Kind::Ruler => {
            let d = a.p[1] - a.p[0]; let n = d.norm().perp() * (5. + a.size); let w = 1. + a.size * 0.25; for (x, y) in [(a.p[0], a.p[1]), (a.p[0] - n, a.p[0] + n), (a.p[1] - n, a.p[1] + n)] { p.line(x, y, c, w, Pen::Flat); }
            let f = text(&d.len().round_ties_even().to_string(), Font::Ui, 10. + a.size * 1.2, 600); let mut m = a.p[0] + d / 2.; let (w, h) = (f.w + 10., f.h + 3.); let hz = d.x.abs() > d.y.abs(); if d.len() < if hz { w + 12. } else { h + 10. } { m += d.norm().perp() * if hz { -h } else { -w * 0.8 }; }
            p.rr(r(m.x - w / 2., m.y - h / 2., w, h), 4., c); mid(p, &f, m, ink(c));
        }
        Kind::Magnifier => {
            let q = lens_r(a); let z = if a.style == 1 { 4. } else { 2. }; let (s, o) = (a.p[0], a.p[1]); let sr = q / z; let v = o - s; if v.len() > sr + 1. { p.line(s + v.norm() * sr, o, c, 2., Pen::Flat); }
            let bx = |o: Pt, q: f64| r(o.x - q, o.y - q, 2. * q, 2. * q); let shape = |o: Pt, q: f64, rad: f64| if a.style == 2 { g_rr(bx(o, q), rad) } else { g_el(o, q, q) }; p.s_geo(&shape(s, sr, 5.), c, 2., Pen::Flat); let g = shape(o, q, 10.);
            p.clip_geo(&g, 1.); p.geo(&g, WHITE); let i = &d.raster; let vz = p.view().0;
            if p.soft.get() || vz < 2. && vz != 1. { // C#'taki gibi: çıktıda yumuşak, düzenleyicide yakınlaştırınca keskin
                let (x0, y0) = (((s.x - sr).floor() as i32 - 1).clamp(0, i.w), ((s.y - sr).floor() as i32 - 1).clamp(0, i.h)); let e = ir(x0, y0, ((s.x + sr).ceil() as i32 + 1).clamp(x0, i.w) - x0, ((s.y + sr).ceil() as i32 + 1).clamp(y0, i.h) - y0); if e.w > 0 && e.h > 0 { p.img_soft(i, e, r(o.x + (e.x as f64 - s.x) * z, o.y + (e.y as f64 - s.y) * z, e.w as f64 * z, e.h as f64 * z)); }
            } else { p.img(i, r(o.x - s.x * z, o.y - s.y * z, i.w as f64 * z, i.h as f64 * z), 1., Some(bx(o, q))); } p.pop(); p.s_geo(&g, WHITE, 6., Pen::Flat); p.s_geo(&g, c, 2.5, Pen::Flat);
        }
        _ => {}
    }
}
pub fn grad_pts(angle: f64) -> (Pt, Pt) { let a = angle * PI / 180.; let v = pt(a.cos() / 2., a.sin() / 2.); (pt(0.5, 0.5) - v, pt(0.5, 0.5) + v) }

/// Tüm belgeyi görüntü koordinatlarında çizer.
pub fn composite(p: &P, d: &Doc, skip: Option<u64>) {
    let cv = d.canvas(); let on = |a: &&Ann| Some(a.id) != skip;
    if let Some(b) = &d.back {
        let card = cv.inflate(b.inset, b.inset); let o = d.outer(); let (g0, g1) = grad_pts(b.angle); p.grad(o, b.outer, b.a, b.b, g0, g1);
        if b.shadow > 0. {
            let sp = b.shadow * 5.; let c = argb((2. + b.shadow * 1.1).min(20.) as u8, 0, 0, 0); if b.outer > 0. { p.clip_geo(&g_rr(o, b.outer), 1.) } else { p.clip(o) }
            for i in 0..18 { let e = sp * (1. - 2. * i as f64 / 18.) * 0.6; let mut q = card.offset(0., b.shadow * 1.6); if q.w + 2. * e > 0. && q.h + 2. * e > 0. { q = q.inflate(e, e); } p.rr(q, (b.inner + e).max(0.), c); } p.pop();
        }
        if b.inner > 0. { p.clip_geo(&g_rr(card, b.inner), 1.) } else { p.clip(card) } if b.inset > 0. { p.rect(card, d.raster.at(d.crop.x.max(0.) as i32, d.crop.y.max(0.) as i32)); }
    }
    p.clip(cv); p.clip(d.crop); p.img(&d.raster, d.full(), 1., Some(d.crop)); p.pop();
    // Sıra: gizleme → resim katmanları → sahne ışığı → diğer çizimler
    for k in [Kind::Blur, Kind::Image] { for a in d.items.iter().filter(|a| a.kind == k).filter(on) { item(p, a, d); } }
    let spots: Vec<_> = d.items.iter().filter(|a| a.kind == Kind::Spotlight).collect();
    if let Some(l) = spots.last() { let g = spots.iter().fold(g_rect(cv), |g, a| { let q = a.rect(); g_minus(&g, &if a.style == 1 { g_el(q.center(), q.w / 2., q.h / 2.) } else { g_rr(q, 8.) }) }); p.geo(&g, l.color.alpha((60. + l.size * 16.).clamp(0., 235.) as u8)); }
    for a in d.items.iter().filter(|a| !matches!(a.kind, Kind::Blur | Kind::Image | Kind::Spotlight)).filter(on) { item(p, a, d); }
    p.pop(); if d.back.is_some() { p.pop(); }
}
pub fn export(d: &Doc, part: Option<R>) -> Img {
    let o = part.unwrap_or_else(|| d.outer()); let q = o.ir(); let (w, h) = (q.w.max(1), q.h.max(1));
    if d.items.is_empty() && (d.back.is_none() || part.is_some()) && d.full().contains_rect(o) { let c = d.raster.crop(ir(o.x as i32, o.y as i32, w, h)); return c; } // kayıpsız yol
    let mut s = Surface::new(w, h, false); s.draw(|p| { p.soft.set(true); p.set(1., -q.x as f64, -q.y as f64); composite(p, d, None); }); s.to_img()
}

pub fn hit(a: &Ann, p: Pt, tol: f64) -> bool {
    match a.kind {
        Kind::Text => text_box(a).inflate(tol, tol).has(p), Kind::Counter => (p - a.p[0]).len() <= counter_r(a) + tol, Kind::Magnifier => (p - a.p[1]).len() <= lens_r(a) + tol || (p - a.p[0]).len() <= lens_r(a) / 2., Kind::Image | Kind::Blur => a.rect().inflate(tol, tol).has(p),
        Kind::Rect | Kind::Oval | Kind::Spotlight => { let q = a.rect(); let g = if a.kind == Kind::Oval { g_el(q.center(), q.w / 2., q.h / 2.) } else { g_rect(q) }; a.style >= 2 && a.kind != Kind::Spotlight && fill_has(&g, p) || stroke_has(&g, stroke(a) + 2. * tol, p) }
        Kind::Pen | Kind::Highlight => stroke_has(&smooth(&a.p), if a.kind == Kind::Pen { stroke(a) } else { hi_w(a) } + 2. * tol, p),
        _ => stroke_has(&poly(&curve(a, 24), false), stroke(a) * 1.6 + 2. * tol, p),
    }
}
pub fn box_pts(q: R) -> Vec<Pt> { let c = q.center(); vec![q.tl(), pt(c.x, q.y), pt(q.right(), q.y), pt(q.right(), c.y), q.br(), pt(c.x, q.bottom()), pt(q.x, q.bottom()), pt(q.x, c.y)] }
/// Tutamaç noktaları. Kutu: 8 nokta; ok/çizgi: iki uç + bükme; etiket: uç.
pub fn handles(a: &Ann) -> Vec<Pt> {
    if a.is_box() { return box_pts(a.rect()); }
    match a.kind {
        Kind::Arrow | Kind::Line => { let c = curve(a, 2); vec![a.p[0], a.p[1], if c.len() == 3 { c[1] } else { (a.p[0] + a.p[1]) / 2. }] } Kind::Ruler | Kind::Magnifier => vec![a.p[0], a.p[1]],
        Kind::Text if a.style == 1 => if a.p.len() > 1 { vec![a.p[1]] } else { let q = text_box(a); vec![pt(q.x + q.w / 2., q.bottom() + 14.)] }, _ => vec![],
    }
}
pub fn drag_handle(a: &mut Ann, i: usize, p: Pt, constrain: bool) {
    if a.is_box() {
        let q = a.rect(); let (mut x0, mut y0, mut x1, mut y1) = (q.x, q.y, q.right(), q.bottom()); edges(i, p, &mut x0, &mut y0, &mut x1, &mut y1);
        if i % 2 == 0 && (constrain || a.kind == Kind::Image) && q.w > 0. && q.h > 0. { let asp = a.image.as_ref().map_or(1., |i| i.w as f64 / i.h as f64); let w = (x1 - x0).abs().max(4.); let h = w / asp; if matches!(i, 0 | 6) { x0 = x1 - w } else { x1 = x0 + w } if matches!(i, 0 | 2) { y0 = y1 - h } else { y1 = y0 + h } }
        a.p = vec![pt(x0.min(x1), y0.min(y1)), pt(x0.max(x1), y0.max(y1))]; return;
    }
    match a.kind {
        Kind::Arrow | Kind::Line if i < 2 => { let old = a.p[i]; a.p[i] = if constrain { snap(a.p[1 - i], p) } else { p }; if a.p.len() > 2 { let d = (a.p[i] - old) / 2.; a.p[2] += d; } }
        Kind::Arrow | Kind::Line => { let d = a.p[1] - a.p[0]; let m = a.p[0] + d / 2.; let (n, v) = (d.norm(), p - m); let flat = d.len() > 0. && (n.x * v.y - n.y * v.x).abs() < 4.; if a.p.len() > 2 { a.p[2] = p } else { a.p.push(p) } if flat { if a.style == 0 && a.kind == Kind::Arrow { a.p[2] = m } else { a.p.remove(2); } } }
        Kind::Ruler => a.p[i] = straight(a.p[1 - i], p), Kind::Text => if a.p.len() > 1 { a.p[1] = p } else { a.p.push(p) }, _ => a.p[i] = p,
    }
}
/// 8 tutamaçtan `i`'ninci kutunun hangi kenarlarını taşıyorsa onları `p`'ye getirir.
pub fn edges(i: usize, p: Pt, x0: &mut f64, y0: &mut f64, x1: &mut f64, y1: &mut f64) { if matches!(i, 0 | 6 | 7) { *x0 = p.x } if matches!(i, 2..=4) { *x1 = p.x } if matches!(i, 0..=2) { *y0 = p.y } if matches!(i, 4..=6) { *y1 = p.y } }
pub fn snap(o: Pt, p: Pt) -> Pt { let d = p - o; let an = (d.y.atan2(d.x) / (PI / 4.)).round_ties_even() * PI / 4.; o + pt(an.cos(), an.sin()) * d.len() }
pub fn straight(o: Pt, p: Pt) -> Pt { if (p.x - o.x).abs() > (p.y - o.y).abs() { pt(p.x, o.y) } else { pt(o.x, p.y) } }
