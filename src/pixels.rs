//! Piksel algoritmaları: gizleme, silme, akıllı seçim, ölçüm, karşıtlık, ölçekleme. (Pixels.cs)
use crate::geom::*;
use std::collections::HashMap;

/// `data`yı `row_len` elemanlık satırların bantlarına bölüp iş parçacıklarında işler; f(ilk_satır, bant).
pub fn par_bands<T: Send>(data: &mut [T], row_len: usize, parallel: bool, f: impl Fn(usize, &mut [T]) + Sync) {
    if data.is_empty() || row_len == 0 { return; }
    let rows = data.len().div_ceil(row_len);
    let n = if parallel { std::thread::available_parallelism().map_or(1, |n| n.get()).min(8).min(rows) } else { 1 };
    if n <= 1 { return f(0, data); }
    let per = rows.div_ceil(n);
    std::thread::scope(|s| {
        for (i, band) in data.chunks_mut(per * row_len).enumerate() { let f = &f; s.spawn(move || f(i * per, band)); }
    });
}

/// f(y, satır): her satır için bir kez. 256 KB'tan küçük tamponlar tek iş parçacığında işlenir.
pub fn par_rows(px: &mut [u8], row_bytes: usize, f: impl Fn(usize, &mut [u8]) + Sync) {
    let parallel = px.len() >= 256 * 1024;
    par_bands(px, row_bytes, parallel, |y0, band| for (i, row) in band.chunks_mut(row_bytes).enumerate() { f(y0 + i, row) });
}

fn diff(a: &[u8], b: &[u8]) -> i32 { (0..3).map(|i| (a[i] as i32 - b[i] as i32).abs()).max().unwrap() }
fn key(p: [u8; 4]) -> u32 { (p[0] >> 3) as u32 | ((p[1] >> 3) as u32) << 5 | ((p[2] >> 3) as u32) << 10 }
fn off(s: &Raster, x: i32, y: i32) -> usize { (y as usize * s.w as usize + x as usize) * 4 }

/// En sık renk (5 bit kovalar) ve oranı. Dönen değer kovadaki en sık KESİN renktir (dolgu iz bırakmasın).
pub fn dominant(pts: impl IntoIterator<Item = (i32, i32)>, s: &Raster) -> (Col, f64) {
    // Değer: (adet, ilk görülme sırası); eşitlikte ilk görülen kazanır.
    let mut exact: HashMap<[u8; 4], (u32, u32)> = HashMap::new();
    let mut total = 0u32;
    for (x, y) in pts {
        if x < 0 || y < 0 || x >= s.w || y >= s.h { continue; }
        let i = off(s, x, y);
        exact.entry(s.px[i..i + 4].try_into().unwrap()).or_insert((0, total)).0 += 1;
        total += 1;
    }
    if total == 0 { return (WHITE, 0.); }
    let mut buckets: HashMap<u32, (u32, u32)> = HashMap::new();
    for (&c, &(n, first)) in &exact { let b = buckets.entry(key(c)).or_insert((0, first)); b.0 += n; b.1 = b.1.min(first); }
    let rank = |v: &(u32, u32)| (v.0, std::cmp::Reverse(v.1));
    let (&best, &(count, _)) = buckets.iter().max_by_key(|(_, v)| rank(v)).unwrap();
    let (c, _) = exact.iter().filter(|(c, _)| key(**c) == best).max_by_key(|(_, v)| rank(v)).unwrap();
    (rgb(c[2], c[1], c[0]), count as f64 / total as f64)
}

fn ring(q: IR) -> impl Iterator<Item = (i32, i32)> {
    (q.x..q.right()).flat_map(move |x| [(x, q.y), (x, q.bottom() - 1)])
        .chain((q.y..q.bottom()).flat_map(move |y| [(q.x, y), (q.right() - 1, y)]))
}
fn grid(q: IR, max: i32) -> impl Iterator<Item = (i32, i32)> {
    let st = ((q.w as f64 * q.h as f64 / max as f64).sqrt() as usize).max(1);
    (q.y..q.bottom()).step_by(st).flat_map(move |y| (q.x..q.right()).step_by(st).map(move |x| (x, y)))
}

pub fn clip(q: IR, s: &Raster) -> IR {
    let (x0, y0) = (q.x.clamp(0, s.w), q.y.clamp(0, s.h));
    let (x1, y1) = (q.x.saturating_add(q.w).clamp(x0, s.w), q.y.saturating_add(q.h).clamp(y0, s.h));
    ir(x0, y0, x1 - x0, y1 - y0)
}

pub fn pixelate(s: &Raster, cell: i32) -> Img {
    let cell = cell.max(2);
    let mut o = vec![0u8; s.px.len()];
    // Küçük rastgele sapma: ortalamalardan geri çözmeyi zorlaştırır.
    let mut seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) | 1;
    for y in (0..s.h).step_by(cell as usize) {
        for x in (0..s.w).step_by(cell as usize) {
            let (ex, ey) = (s.w.min(x + cell), s.h.min(y + cell));
            let (mut sum, mut n) = ([0i64; 3], 0i64);
            for j in y..ey { for i in x..ex { let p = off(s, i, j); for c in 0..3 { sum[c] += s.px[p + c] as i64; } n += 1; } }
            seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17;
            let e = (seed % 15) as i64 - 7;
            let v = sum.map(|t| (t / n + e).clamp(0, 255) as u8);
            for j in y..ey { for i in x..ex { let p = off(s, i, j); o[p..p + 4].copy_from_slice(&[v[0], v[1], v[2], 255]); } }
        }
    }
    Raster::new(s.w, s.h, o)
}

/// Üç geçişli kutu bulanıklığı (Gauss yaklaşımı).
pub fn blur(s: &Raster, radius: i32) -> Img {
    let mut a = s.px.clone();
    let mut b = vec![0u8; a.len()];
    // Görüntüden büyük yarıçapta toplam taşmasın.
    let r = (radius.max(1) as usize).min(1 << 22);
    let (w, h) = (s.w as usize, s.h as usize);
    for _ in 0..3 { pass_h(&a, &mut b, w, r); pass_v(&b, &mut a, w, h, r); }
    Raster::new(s.w, s.h, a)
}
fn pass_h(src: &[u8], dst: &mut [u8], w: usize, r: usize) {
    let n = (2 * r + 1) as u64;
    par_rows(dst, w * 4, |y, d| {
        let s = &src[y * w * 4..][..w * 4];
        for c in 0..4 {
            let mut sum: u64 = (0..=2 * r).map(|i| s[i.saturating_sub(r).min(w - 1) * 4 + c] as u64).sum();
            for i in 0..w {
                d[i * 4 + c] = (sum / n) as u8;
                sum += s[(i + r + 1).min(w - 1) * 4 + c] as u64;
                sum -= s[i.saturating_sub(r) * 4 + c] as u64;
            }
        }
    });
}
fn pass_v(src: &[u8], dst: &mut [u8], w: usize, h: usize, r: usize) {
    let (n, rb) = ((2 * r + 1) as u64, w * 4);
    let parallel = dst.len() >= 256 * 1024;
    // Her bant kendi sütun toplamlarını kurar, sonra satır satır kaydırır.
    par_bands(dst, rb, parallel, |y0, band| {
        let row = |y: usize| &src[y.min(h - 1) * rb..][..rb];
        let mut sum = vec![0u64; rb];
        for i in 0..=2 * r { for (t, &v) in sum.iter_mut().zip(row((y0 + i).saturating_sub(r))) { *t += v as u64; } }
        for (k, d) in band.chunks_mut(rb).enumerate() {
            let y = y0 + k;
            let (add, sub) = (row(y + r + 1), row(y.saturating_sub(r)));
            for x in 0..rb { d[x] = (sum[x] / n) as u8; sum[x] += add[x] as u64; sum[x] -= sub[x] as u64; }
        }
    });
}

/// Alanı çevresindeki renkle doldurur: tek renkse düz, değilse kenarlardan yumuşak geçiş.
pub fn erase(full: &Raster, q: IR) -> Img {
    let q = clip(q, full);
    if q.w < 1 || q.h < 1 { return full.crop(q); }
    let (c, share) = dominant(ring(ir(q.x - 1, q.y - 1, q.w + 2, q.h + 2)), full);
    // Kenarın bir dışı görüntüde yoksa alanın içindeki kenar pikseli.
    let edge_x = |x: i32, y: i32, alt: i32| full.at(if x >= 0 && x < full.w { x } else { alt }, y);
    let edge_y = |x: i32, y: i32, alt: i32| full.at(x, if y >= 0 && y < full.h { y } else { alt });
    let mut o = vec![0u8; q.w as usize * q.h as usize * 4];
    par_rows(&mut o, q.w as usize * 4, |y, row| {
        let y = y as i32;
        let (l, rr) = (edge_x(q.x - 1, q.y + y, q.x), edge_x(q.right(), q.y + y, q.right() - 1));
        for (x, d) in row.chunks_exact_mut(4).enumerate() {
            d[3] = 255;
            if share > 0.6 { d[..3].copy_from_slice(&[c.b, c.g, c.r]); continue; }
            let x = x as i32;
            let (t, b) = (edge_y(q.x + x, q.y - 1, q.y), edge_y(q.x + x, q.bottom(), q.bottom() - 1));
            let (fx, fy) = ((x as f64 + 1.) / (q.w as f64 + 1.), (y as f64 + 1.) / (q.h as f64 + 1.));
            let (wl, wr, wt, wb) = (1. / fx, 1. / (1. - fx), 1. / fy, 1. / (1. - fy));
            let sum = wl + wr + wt + wb;
            let mix = |l: u8, r: u8, t: u8, b: u8| ((l as f64 * wl + r as f64 * wr + t as f64 * wt + b as f64 * wb) / sum) as u8;
            d[0] = mix(l.b, rr.b, t.b, b.b); d[1] = mix(l.g, rr.g, t.g, b.g); d[2] = mix(l.r, rr.r, t.r, b.r);
        }
    });
    Raster::new(q.w, q.h, o)
}

/// Yalnızca metni (zeminden farklı pikselleri) kaldırır; zemine dokunmaz.
pub fn erase_text(s: &Raster) -> Img {
    let (bg, share) = dominant(grid(s.rect(), 40000), s);
    let tol = if share > 0.5 { 0 } else { 3 };
    let c = [bg.b, bg.g, bg.r];
    let (w, h) = (s.w as usize, s.h as usize);
    let mark: Vec<bool> = s.px.chunks_exact(4).map(|p| diff(p, &c) > tol).collect();
    // 2 piksellik genişletme: önce yatay, sonra dikey.
    let wide: Vec<bool> = (0..w * h).map(|i| { let (x, row) = (i % w, i - i % w); mark[row + x.saturating_sub(2)..=row + (x + 2).min(w - 1)].contains(&true) }).collect();
    let mut o = s.px.clone();
    for (i, d) in o.chunks_exact_mut(4).enumerate() {
        d[3] = 255;
        let (x, y) = (i % w, i / w);
        if (y.saturating_sub(2)..=(y + 2).min(h - 1)).any(|j| wide[j * w + x]) { d[..3].copy_from_slice(&c); }
    }
    Raster::new(s.w, s.h, o)
}

pub fn multiply(s: &Raster, c: Col) -> Img {
    let mut o = vec![0u8; s.px.len()];
    let rb = s.w as usize * 4;
    let m = [c.b as u32, c.g as u32, c.r as u32];
    par_rows(&mut o, rb, |y, row| {
        for (d, a) in row.chunks_exact_mut(4).zip(s.px[y * rb..].chunks_exact(4)) {
            for i in 0..3 { d[i] = (a[i] as u32 * m[i] / 255) as u8; }
            d[3] = 255;
        }
    });
    Raster::new(s.w, s.h, o)
}

/// Seçimi içeriğe oturtur; içerik kenara değiyorsa önce dışa büyütür.
pub fn auto_adjust(s: &Raster, q: IR) -> IR {
    const TOL: i32 = 14;
    const LIM: i32 = 300;
    let q = clip(q, s);
    if q.w < 3 || q.h < 3 { return q; }
    let (bg, _) = dominant(ring(q), s);
    let c = [bg.b, bg.g, bg.r];
    let same = |x: i32, y: i32| diff(&s.px[off(s, x, y)..], &c) <= TOL;
    let (mut x0, mut y0, mut x1, mut y1) = (q.x, q.y, q.right(), q.bottom());
    macro_rules! row { ($y:expr) => { (x0..x1).all(|x| same(x, $y)) } }
    macro_rules! col { ($x:expr) => { (y0..y1).all(|y| same($x, y)) } }
    for _ in 0..LIM { if x0 > 0 && !col!(x0) { x0 -= 1 } else { break } }
    for _ in 0..LIM { if x1 < s.w && !col!(x1 - 1) { x1 += 1 } else { break } }
    for _ in 0..LIM { if y0 > 0 && !row!(y0) { y0 -= 1 } else { break } }
    for _ in 0..LIM { if y1 < s.h && !row!(y1 - 1) { y1 += 1 } else { break } }
    while y0 < y1 - 1 && row!(y0) { y0 += 1 }
    while y1 > y0 + 1 && row!(y1 - 1) { y1 -= 1 }
    while x0 < x1 - 1 && col!(x0) { x0 += 1 }
    while x1 > x0 + 1 && col!(x1 - 1) { x1 -= 1 }
    if x1 - x0 < 2 || y1 - y0 < 2 { q } else { ir(x0, y0, x1 - x0, y1 - y0) }
}

/// Tıklanan düz renkli bölgenin sınır kutusu.
pub fn flood(s: &Raster, sx: i32, sy: i32) -> IR {
    const TOL: i32 = 10;
    if sx < 0 || sy < 0 || sx >= s.w || sy >= s.h { return IR::default(); }
    let (w, h) = (s.w as usize, s.h as usize);
    let st = sy as usize * w + sx as usize;
    let c = &s.px[st * 4..st * 4 + 4];
    let mut seen = vec![0u64; (w * h).div_ceil(64)];
    seen[st / 64] |= 1 << (st % 64);
    let mut q = vec![st];
    let (mut x0, mut x1, mut y0, mut y1) = (sx as usize, sx as usize, sy as usize, sy as usize);
    while let Some(i) = q.pop() {
        let (x, y) = (i % w, i / w);
        x0 = x0.min(x); x1 = x1.max(x); y0 = y0.min(y); y1 = y1.max(y);
        for (ok, n) in [(x > 0, i.wrapping_sub(1)), (x + 1 < w, i + 1), (y > 0, i.wrapping_sub(w)), (y + 1 < h, i + w)] {
            if ok && seen[n / 64] & (1 << (n % 64)) == 0 && diff(&s.px[n * 4..], c) <= TOL { seen[n / 64] |= 1 << (n % 64); q.push(n); }
        }
    }
    ir(x0 as i32, y0 as i32, (x1 - x0 + 1) as i32, (y1 - y0 + 1) as i32)
}

/// İmleçten iki yöne, renk değişene kadar ölçer. Dönüş: [a, b) piksel aralığı.
pub fn measure(s: &Raster, x: i32, y: i32, horizontal: bool, tol: i32) -> (i32, i32) {
    let (x, y) = (x.clamp(0, s.w - 1), y.clamp(0, s.h - 1));
    let c = &s.px[off(s, x, y)..][..4];
    let (pos, len) = if horizontal { (x, s.w) } else { (y, s.h) };
    let near = |i: i32| { let p = if horizontal { off(s, i, y) } else { off(s, x, i) }; diff(&s.px[p..], c) <= tol };
    let (mut a, mut b) = (pos, pos);
    while a > 0 && near(a - 1) { a -= 1 }
    while b < len - 1 && near(b + 1) { b += 1 }
    (a, b + 1)
}

/// İmlecin pikselinden dört yöne ölçer: yatay ve dikey aralığın kesiştiği kutu.
pub fn gauge(s: &Raster, x: i32, y: i32, tol: i32) -> IR {
    let ((a, b), (c, d)) = (measure(s, x, y, true, tol), measure(s, x, y, false, tol));
    ir(a, c, b - a, d - c)
}

pub fn average(s: &Raster, q: IR) -> Col {
    let q = clip(q, s);
    let (mut sum, mut n) = ([0u64; 3], 0u64);
    for y in q.y..q.bottom() { for x in q.x..q.right() { let i = off(s, x, y); for c in 0..3 { sum[c] += s.px[i + c] as u64; } n += 1; } }
    if n == 0 { return CLEAR; }
    rgb((sum[2] / n) as u8, (sum[1] / n) as u8, (sum[0] / n) as u8)
}

pub fn darkest(s: &Raster, cx: i32, cy: i32) -> Col {
    let (mut best, mut bl) = (WHITE, 9.0);
    for y in cy - 10..cy + 10 {
        for x in cx - 10..cx + 10 {
            if x < 0 || y < 0 || x >= s.w || y >= s.h { continue; }
            let c = s.at(x, y);
            let l = lum(c);
            if l < bl { bl = l; best = c; }
        }
    }
    best
}

/// Zemin ile ondan en farklı anlamlı renk arasındaki WCAG karşıtlığı.
pub fn contrast(s: &Raster, q: IR) -> f64 {
    let q = clip(q, s);
    if q.w < 2 || q.h < 2 { return 1.; }
    let pts: Vec<(i32, i32)> = grid(q, 60000).collect();
    let mut lums: Vec<f64> = pts.iter().map(|&(x, y)| lum(s.at(x, y))).collect();
    lums.sort_by(f64::total_cmp);
    let bg = lum(dominant(pts.iter().copied(), s).0);
    let k = (lums.len() / 300).max(1);
    let ratio = |a: f64, b: f64| (a.max(b) + 0.05) / (a.min(b) + 0.05);
    ratio(bg, lums[k - 1]).max(ratio(bg, lums[lums.len() - k]))
}

// ---- Renk metni (ColorText) ----

fn lin(v: f64) -> f64 { if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) } }
pub fn lum(c: Col) -> f64 { 0.2126 * lin(c.r as f64 / 255.) + 0.7152 * lin(c.g as f64 / 255.) + 0.0722 * lin(c.b as f64 / 255.) }
pub fn hex(c: Col) -> String { format!("#{:02X}{:02X}{:02X}", c.r, c.g, c.b) }

/// .NET "0.000" biçimi: 15 anlamlı basamak, yarımlar sıfırdan uzağa. Yalnız negatif olmayan değerler.
fn fixed(v: f64, dec: i32) -> String {
    let s = format!("{v:.14e}");
    let (m, e) = s.split_once('e').unwrap();
    let digits: u128 = m.replace('.', "").parse().unwrap();
    let shift = 14 - e.parse::<i32>().unwrap() - dec;
    let n = if shift <= 0 { digits * 10u128.pow(-shift as u32) } else if shift > 30 { 0 } else { let p = 10u128.pow(shift as u32); (digits + p / 2) / p };
    if dec == 0 { return n.to_string(); }
    let p = 10u128.pow(dec as u32);
    format!("{}.{:0width$}", n / p, n % p, width = dec as usize)
}

/// fmt: hex | hexplain | rgb | hsl | oklch (bilinmeyen → hex).
pub fn format_color(c: Col, fmt: &str) -> String {
    let (r, g, b) = (c.r as f64 / 255., c.g as f64 / 255., c.b as f64 / 255.);
    match fmt {
        "hexplain" => hex(c)[1..].to_string(),
        "rgb" => format!("rgb({}, {}, {})", c.r, c.g, c.b),
        "hsl" => {
            let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
            let (d, l) = (mx - mn, (mx + mn) / 2.);
            let s = if d == 0. { 0. } else { d / (1. - (2. * l - 1.).abs()) };
            let h = if d == 0. { 0. } else if mx == r { ((g - b) / d + 6.) % 6. } else if mx == g { (b - r) / d + 2. } else { (r - g) / d + 4. };
            format!("hsl({}, {}%, {}%)", fixed(h * 60., 0), fixed(s * 100., 0), fixed(l * 100., 0))
        }
        "oklch" => {
            let (r, g, b) = (lin(r), lin(g), lin(b));
            let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
            let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
            let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
            let ok = 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s;
            let aa = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
            let bb = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
            let ch = (aa * aa + bb * bb).sqrt();
            let h = if ch < 0.0005 { 0. } else { (bb.atan2(aa) * 180. / std::f64::consts::PI + 360.) % 360. };
            format!("oklch({}% {} {})", fixed(ok * 100., 1), fixed(ch, 3), fixed(h, 1))
        }
        _ => hex(c),
    }
}

// ---- Görünüm ölçekleme ----

/// Düz BGRA → çarpılmış BGRA.
fn premul(p: &[u8]) -> [u32; 4] {
    let a = p[3] as u32;
    if a == 255 { return [p[0] as u32, p[1] as u32, p[2] as u32, 255]; }
    [(p[0] as u32 * a + 127) / 255, (p[1] as u32 * a + 127) / 255, (p[2] as u32 * a + 127) / 255, a]
}

/// Çarpılmış pikselin kanalları 16 bitlik dört şeritte (B, G, R, A): tek çarpma dört kanalı birden işler.
fn spread(p: &[u8]) -> u64 {
    let mut v = u32::from_le_bytes([p[0], p[1], p[2], p[3]]);
    if p[3] != 255 { let q = premul(p); v = q[0] | q[1] << 8 | q[2] << 16 | q[3] << 24; }
    let v = v as u64;
    let v = (v | v << 16) & 0x0000_FFFF_0000_FFFF;
    (v | v << 8) & 0x00FF_00FF_00FF_00FF
}
fn lerp(a: u64, b: u64, f: u64) -> u64 { ((a * (256 - f) + b * f + 0x0080_0080_0080_0080) >> 8) & 0x00FF_00FF_00FF_00FF }

/// Alan ortalamasında bir eksen: her çıktı pikseli için ilk kaynak indisi ve ağırlıkları (tam kapsama = 1<<14).
struct Axis { span: Vec<(usize, usize, usize)>, w: Vec<u32> }
impl Axis {
    fn new(n: i32, start: i32, o: f64, zoom: f64, len: i32) -> Axis {
        let (mut span, mut w) = (Vec::with_capacity(n as usize), Vec::new());
        for i in 0..n {
            let at = |k: i32| ((start as f64 + k as f64 - o) / zoom).clamp(0., len as f64);
            let (a, b) = (at(i), at(i + 1));
            let (first, begin) = (a as usize, w.len());
            let mut prev = 0;
            let mut s = first;
            while (s as f64) < b {
                let cum = (((s as f64 + 1.).min(b) - a) * zoom * 16384.).round() as u32;
                w.push(cum - prev);
                prev = cum;
                s += 1;
            }
            span.push((first, begin, w.len() - begin));
        }
        Axis { span, w }
    }
}

/// Kaynağın `view` (cihaz koordinatı) içinde görünen kısmı: view.w*view.h*4 bayt çarpılmış BGRA.
/// Kaynak = (cihaz - (ox,oy)) / zoom. Kaynağın dışı saydam.
pub fn scale_view(src: &Raster, zoom: f64, ox: f64, oy: f64, view: IR) -> Vec<u8> {
    if view.w <= 0 || view.h <= 0 { return Vec::new(); }
    let (vw, rb) = (view.w as usize, view.w as usize * 4);
    let mut out = vec![0u8; rb * view.h as usize];
    if !(zoom > 0.) { return out; }
    let (sw, sh) = (src.w as usize, src.h as usize);
    let parallel = out.len() >= 256 * 1024;
    // Çıktı pikseli merkezinin kaynak koordinatı; dışarıdaysa None.
    let at = |start: i32, i: usize, o: f64, len: usize| { let s = (start as f64 + i as f64 + 0.5 - o) / zoom; (s >= 0. && s < len as f64).then_some(s) };
    let row = |y: usize| &src.px[y * sw * 4..][..sw * 4];
    let put = |d: &mut [u8], v: [u32; 4]| for c in 0..4 { d[c] = v[c] as u8 };

    if zoom == 1. && ox.fract() == 0. && oy.fract() == 0. {
        let (dx, dy) = (view.x as i64 - ox as i64, view.y as i64 - oy as i64);
        let i0 = (-dx).clamp(0, vw as i64) as usize;
        let i1 = (sw as i64 - dx).clamp(i0 as i64, vw as i64) as usize;
        if i0 == i1 { return out; }
        let x0 = (i0 as i64 + dx) as usize;
        par_rows(&mut out, rb, |j, d| {
            let y = j as i64 + dy;
            if y < 0 || y >= sh as i64 { return; }
            let d = &mut d[i0 * 4..i1 * 4];
            d.copy_from_slice(&row(y as usize)[x0 * 4..][..d.len()]);
            for p in d.chunks_exact_mut(4) { if p[3] != 255 { let v = premul(p); put(p, v); } }
        });
    } else if zoom >= 2. {
        let xs: Vec<Option<usize>> = (0..vw).map(|i| at(view.x, i, ox, sw).map(|s| s as usize * 4)).collect();
        par_bands(&mut out, rb, parallel, |y0, band| {
            let mut last = usize::MAX;
            for k in 0..band.len() / rb {
                let Some(y) = at(view.y, y0 + k, oy, sh).map(|s| s as usize) else { continue };
                // Aynı kaynak satırı: üstteki çıktı satırını kopyala.
                if y == last { band.copy_within((k - 1) * rb..k * rb, k * rb); continue; }
                last = y;
                let s = row(y);
                for (d, x) in band[k * rb..][..rb].chunks_exact_mut(4).zip(&xs) { if let Some(x) = *x { put(d, premul(&s[x..])); } }
            }
        });
    } else if zoom >= 1. {
        // (bayt indisi 0, bayt indisi 1, 0..256 ağırlık)
        let tap = |s: f64, len: usize| { let u = s - 0.5; let f = u.floor(); let c = |v: f64| v.clamp(0., (len - 1) as f64) as usize; (c(f), c(f + 1.), ((u - f) * 256.).round() as u32) };
        let xs: Vec<Option<(usize, usize, u32)>> = (0..vw).map(|i| at(view.x, i, ox, sw).map(|s| { let (a, b, f) = tap(s, sw); (a * 4, b * 4, f) })).collect();
        par_rows(&mut out, rb, |j, d| {
            let Some(sy) = at(view.y, j, oy, sh) else { return };
            let (y0, y1, fy) = tap(sy, sh);
            let (r0, r1) = (row(y0), row(y1));
            for (d, x) in d.chunks_exact_mut(4).zip(&xs) {
                let Some((a, b, fx)) = *x else { continue };
                let (fx, fy) = (fx as u64, fy as u64);
                let v = lerp(lerp(spread(&r0[a..]), spread(&r0[b..]), fx), lerp(spread(&r1[a..]), spread(&r1[b..]), fx), fy);
                for c in 0..4 { d[c] = (v >> (16 * c)) as u8; }
            }
        });
    } else {
        let (ax, ay) = (Axis::new(view.w, view.x, ox, zoom, src.w), Axis::new(view.h, view.y, oy, zoom, src.h));
        par_bands(&mut out, rb, parallel, |j0, band| {
            // Komşu çıktı satırları sınırdaki kaynak satırını paylaşır; sonuncusu saklanır.
            let (mut line, mut have) = (vec![0u32; rb], usize::MAX);
            let mut acc = vec![0u32; rb];
            for (k, d) in band.chunks_mut(rb).enumerate() {
                let (first, begin, n) = ay.span[j0 + k];
                if n == 0 { continue; }
                acc.fill(0);
                for (t, &wy) in ay.w[begin..begin + n].iter().enumerate() {
                    let y = first + t;
                    if y != have {
                        have = y;
                        let s = row(y);
                        for (l, &(x, xb, xn)) in line.chunks_exact_mut(4).zip(&ax.span) {
                            // 32 bitlik şeritler: br = (B, R), ga = (G, A).
                            let (mut br, mut ga) = (0u64, 0u64);
                            if xn > 0 {
                                for (p, &wx) in s[x * 4..(x + xn) * 4].chunks_exact(4).zip(&ax.w[xb..xb + xn]) {
                                    let v = spread(p);
                                    br += (v & 0x0000_FFFF_0000_FFFF) * wx as u64;
                                    ga += (v >> 16 & 0x0000_FFFF_0000_FFFF) * wx as u64;
                                }
                            }
                            for (l, v) in l.iter_mut().zip([br, ga, br >> 32, ga >> 32]) { *l = (v as u32 + 128) >> 8; }
                        }
                    }
                    for (a, &l) in acc.iter_mut().zip(&line) { *a += l * wy; }
                }
                for (d, &a) in d.iter_mut().zip(&acc) { *d = ((a + (1 << 19)) >> 20).min(255) as u8; }
            }
        });
    }
    out
}
