//! Tek bir OCR satırında gizlenmesi gereken verileri bulur (yalnız std).
//! Kesinlik önce gelir: emin olunmayan şey örtülmez.

use std::ops::Range;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort {
    Mail,
    Phone,
    Ip,
    Card,
    Iban,
    Id,
    Key,
}

impl Sort {
    pub fn name(self) -> &'static str {
        match self {
            Sort::Mail => "e-posta",
            Sort::Phone => "telefon",
            Sort::Ip => "IP adresi",
            Sort::Card => "kart numarası",
            Sort::Iban => "IBAN",
            Sort::Id => "kimlik numarası",
            Sort::Key => "anahtar/parola",
        }
    }
}

/// Aday: sözcük aralığı, tür, karakter uzunluğu.
struct Hit {
    r: Range<usize>,
    s: Sort,
    len: usize,
}

fn push(v: &mut Vec<Hit>, words: &[&str], r: Range<usize>, s: Sort) {
    let len = words[r.clone()].iter().map(|w| w.len()).sum();
    v.push(Hit { r, s, len });
}

/// Bir satırın sözcükleri (soldan sağa) → örtülecek sözcük aralıkları; sıralı, çakışmasız.
pub fn find(words: &[&str]) -> Vec<(Range<usize>, Sort)> {
    let mut hits = Vec::new();
    mails(words, &mut hits);
    numbers(words, &mut hits);
    ips(words, &mut hits);
    keys(words, &mut hits);
    if hits.is_empty() {
        return Vec::new();
    }
    // Çakışmada uzun olan; eşitlikte Iban > Kart > Kimlik > Telefon
    let rank = |s: Sort| match s {
        Sort::Iban => 0,
        Sort::Card => 1,
        Sort::Id => 2,
        Sort::Phone => 3,
        _ => 4,
    };
    hits.sort_by(|a, b| b.len.cmp(&a.len).then(rank(a.s).cmp(&rank(b.s))).then(a.r.start.cmp(&b.r.start)));
    let mut used = vec![false; words.len()];
    let mut out = Vec::new();
    for h in hits {
        if !used[h.r.clone()].iter().any(|&u| u) {
            used[h.r.clone()].iter_mut().for_each(|u| *u = true);
            out.push((h.r, h.s));
        }
    }
    out.sort_by_key(|(r, _)| r.start);
    out
}

// ---------------- e-posta ----------------

fn has_mail(s: &str) -> bool {
    let local = |c: char| c.is_alphanumeric() || "._%+-".contains(c);
    let dom = |c: char| c.is_alphanumeric() || c == '.' || c == '-';
    for (i, _) in s.match_indices('@') {
        if !s[..i].chars().next_back().is_some_and(local) {
            continue;
        }
        let rest = &s[i + 1..];
        let end = rest.find(|c| !dom(c)).unwrap_or(rest.len());
        let d = rest[..end].trim_end_matches(['.', '-']);
        let Some((host, tld)) = d.rsplit_once('.') else { continue };
        // "ikon@2x.png" gibi dosya adları posta değil
        let file = ["png", "jpg", "jpeg", "gif", "svg", "webp"].iter().any(|e| tld.eq_ignore_ascii_case(e));
        if !file && host.split('.').all(|p| !p.is_empty()) && tld.chars().count() >= 2 && tld.chars().all(char::is_alphabetic) {
            return true;
        }
    }
    false
}

fn mails(words: &[&str], out: &mut Vec<Hit>) {
    if !words.iter().any(|w| w.contains('@')) {
        return;
    }
    let single: Vec<bool> = words.iter().map(|w| has_mail(w)).collect();
    for i in 0..words.len() {
        if single[i] {
            push(out, words, i..i + 1, Sort::Mail);
            continue;
        }
        // OCR bölmesi: en çok 4 sözcük, her ek yeri '@' ya da '.' olmalı
        let mut s = words[i].to_string();
        for j in i + 1..words.len().min(i + 4) {
            let (a, b) = (words[j - 1], words[j]);
            let joint = a.ends_with('@') || b.starts_with('@') || b.starts_with('.') || (a.ends_with('.') && s.contains('@'));
            if single[j] && !b.starts_with('@') || !joint {
                break;
            }
            s.push_str(b);
            if has_mail(&s) {
                push(out, words, i..j + 1, Sort::Mail);
                break;
            }
        }
    }
}

// ---------------- sayılar: telefon, kart, IBAN, kimlik ----------------

/// Sözcük parçası; `glued`: öncekiyle yalnız boşlukla ayrılmış.
struct Chunk<'a> {
    t: &'a str,
    w: usize,
    glued: bool,
}

fn is_break(c: char) -> bool {
    c.is_whitespace() || ":=,;\"'<>[]{}|*#?!".contains(c)
}

fn chunks<'a>(words: &[&'a str]) -> Vec<Chunk<'a>> {
    let mut v = Vec::new();
    let mut open = false; // önceki parça sözcüğün sonuna dayanıyor mu
    for (w, word) in words.iter().enumerate() {
        let mut first = true;
        for p in word.split(is_break) {
            if p.is_empty() {
                open = false;
            } else {
                v.push(Chunk { t: p, w, glued: open && first });
                open = true;
            }
            first = false;
        }
    }
    v
}

/// OCR karışıklığı: O/o→0, l/I→1
fn digit(c: char) -> Option<u8> {
    match c {
        '0'..='9' => Some(c as u8 - b'0'),
        'O' | 'o' => Some(0),
        'l' | 'I' => Some(1),
        _ => None,
    }
}

fn numeric(t: &str) -> bool {
    t == "+" || t == "-" || (t.chars().all(|c| digit(c).is_some() || "+-().".contains(c)) && t.chars().any(|c| c.is_ascii_digit()))
}

/// Gerçek rakam oranı en az %80 mi
fn mostly_real(s: &str) -> bool {
    let all = s.chars().filter(|&c| digit(c).is_some()).count();
    let real = s.chars().filter(char::is_ascii_digit).count();
    all > 0 && real * 5 >= all * 4
}

fn numbers(words: &[&str], out: &mut Vec<Hit>) {
    if !words.iter().any(|w| w.bytes().any(|b| b.is_ascii_digit())) {
        return;
    }
    let ch = chunks(words);
    let mut s = String::new();
    for i in 0..ch.len() {
        iban_at(words, &ch, i, out);
        let t = ch[i].t.trim_matches('.');
        if !numeric(t) {
            continue;
        }
        if is_id(t) {
            push(out, words, ch[i].w..ch[i].w + 1, Sort::Id);
        }
        s.clear();
        for j in i..ch.len().min(i + 8) {
            let t = ch[j].t.trim_matches('.');
            if (j > i && !ch[j].glued) || !numeric(t) {
                break;
            }
            if j > i {
                s.push(' ');
            }
            s.push_str(t);
            let n = s.chars().filter(|&c| digit(c).is_some()).count();
            if n > 19 {
                break;
            }
            if n < 8 || t == "-" || !mostly_real(&s) {
                continue;
            }
            let r = ch[i].w..ch[j].w + 1;
            if is_card(&s) {
                push(out, words, r, Sort::Card);
            } else if is_phone(&s) {
                push(out, words, r, Sort::Phone);
            }
        }
    }
}

fn is_id(t: &str) -> bool {
    if t.len() != 11 || !mostly_real(t) {
        return false;
    }
    let d: Vec<u32> = t.chars().filter_map(digit).map(u32::from).collect();
    if d.len() != 11 || d[0] == 0 {
        return false;
    }
    let odd: u32 = (0..9).step_by(2).map(|i| d[i]).sum();
    let even: u32 = (1..8).step_by(2).map(|i| d[i]).sum();
    (odd * 7 + 100 - even) % 10 == d[9] && d[..10].iter().sum::<u32>() % 10 == d[10]
}

/// Rakam öbeklerinin uzunlukları
fn groups(s: &str) -> Vec<usize> {
    s.split(|c| digit(c).is_none()).filter(|g| !g.is_empty()).map(str::len).collect()
}

fn is_card(s: &str) -> bool {
    if !s.chars().all(|c| digit(c).is_some() || c == ' ' || c == '-') {
        return false;
    }
    let d: Vec<u8> = s.chars().filter_map(digit).collect();
    let g = groups(s);
    let shape = g.len() == 1 || (g[0] == 4 && matches!(g[1..], [4, 4, 4] | [6, 5] | [6, 4] | [4, 4, 4, 3] | [4, 5]));
    // İlk hane 2–6: kart ağları (zaman damgası vb. elenir)
    if !(13..=19).contains(&d.len()) || !shape || !(2..=6).contains(&d[0]) {
        return false;
    }
    let sum: u32 = d
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &x)| {
            let y = u32::from(x) * if i % 2 == 1 { 2 } else { 1 };
            if y > 9 { y - 9 } else { y }
        })
        .sum();
    sum % 10 == 0
}

fn is_phone(s: &str) -> bool {
    let body = s.trim_start_matches('(');
    let intl = body.starts_with('+');
    let rest = if intl { &body[1..] } else { s };
    if !rest.chars().all(|c| digit(c).is_some() || " ()-.".contains(c)) {
        return false;
    }
    let d: Vec<u8> = s.chars().filter_map(digit).collect();
    let g = groups(s);
    if intl {
        // "+40.712776" ondalık sayıdır
        if g.len() == 2 && s.contains('.') && !s.contains(' ') {
            return false;
        }
        if d.starts_with(&[9, 0]) {
            return d.len() == 12;
        }
        return (8..=15).contains(&d.len());
    }
    let area = |x: u8| matches!(x, 2..=5 | 8);
    match d.len() {
        11 => {
            d[0] == 0
                && area(d[1])
                && matches!(g[..], [11] | [4, 3, 2, 2] | [4, 3, 4] | [4, 7] | [1, 3, 3, 2, 2] | [1, 3, 7] | [1, 3, 3, 4] | [1, 10])
        }
        10 => {
            let shaped = matches!(g[..], [3, 3, 2, 2] | [3, 3, 4]);
            shaped && (d[0] == 5 || (s.starts_with('(') && area(d[0])))
        }
        12 => d.starts_with(&[9, 0]) && area(d[2]) && matches!(g[..], [2, 3, 3, 2, 2] | [12]) && g.len() > 1,
        _ => false,
    }
}

fn iban_at(words: &[&str], ch: &[Chunk], i: usize, out: &mut Vec<Hit>) {
    let mut head = ch[i].t.bytes();
    if !(head.next().is_some_and(|b| b.is_ascii_uppercase()) && head.next().is_some_and(|b| b.is_ascii_uppercase())) {
        return;
    }
    let tr = ch[i].t.starts_with("TR");
    let mut s: Vec<char> = Vec::with_capacity(40);
    for j in i..ch.len().min(i + 12) {
        let t = ch[j].t.trim_matches(['.', '-', '(', ')']);
        let ok = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-' || (tr && digit(c).is_some());
        if (j > i && !ch[j].glued) || !t.chars().all(ok) {
            break;
        }
        s.extend(t.chars().filter(|&c| c != '-'));
        if s.len() > 34 {
            break;
        }
        if s.len() >= 15 && iban_ok(&s, tr) {
            push(out, words, ch[i].w..ch[j].w + 1, Sort::Iban);
        }
    }
}

fn iban_ok(s: &[char], tr: bool) -> bool {
    if tr && s.len() != 26 {
        return false;
    }
    let mut v = s.to_vec();
    let mut real = 0;
    let mut like = 0;
    for (k, c) in v.iter_mut().enumerate().skip(2) {
        if tr || k < 4 {
            let Some(d) = digit(*c) else { return false };
            like += 1;
            real += usize::from(c.is_ascii_digit());
            *c = char::from(b'0' + d);
        }
    }
    if real * 5 < like * 4 {
        return false;
    }
    let mut m = 0u32;
    for &c in v[4..].iter().chain(&v[..4]) {
        let Some(x) = c.to_digit(36) else { return false };
        m = (m * if x > 9 { 100 } else { 10 } + x) % 97;
    }
    m == 1
}

// ---------------- IP ----------------

fn num(s: &str, max: u32) -> bool {
    !s.is_empty() && s.len() <= 5 && s.bytes().all(|b| b.is_ascii_digit()) && s.parse::<u32>().is_ok_and(|n| n <= max)
}

fn ipv4(s: &str) -> bool {
    let s = match (s.split_once(':'), s.split_once('/')) {
        (Some((a, p)), _) if num(p, 65535) => a,
        (_, Some((a, p))) if num(p, 32) => a,
        _ => s,
    };
    let mut n = 0;
    s.split('.').all(|o| {
        n += 1;
        o.len() <= 3 && num(o, 255)
    }) && n == 4
}

fn ipv6(s: &str) -> bool {
    let s = match s.split_once('/') {
        Some((a, p)) if num(p, 128) => a,
        Some(_) => return false,
        None => s,
    };
    let s = s.split_once('%').map_or(s, |x| x.0);
    // "[adres]:port"
    let s = s.strip_prefix('[').and_then(|r| r.split_once(']')).map_or(s, |x| x.0);
    let double = s.matches("::").count();
    if double > 1 || s.contains(":::") || !s.bytes().any(|b| b.is_ascii_digit()) {
        return false;
    }
    if (s.starts_with(':') && !s.starts_with("::")) || (s.ends_with(':') && !s.ends_with("::")) {
        return false;
    }
    let mut n = 0;
    for g in s.split(':').filter(|g| !g.is_empty()) {
        if g.len() > 4 || !g.bytes().all(|b| b.is_ascii_hexdigit()) {
            return false;
        }
        n += 1;
    }
    if double == 1 { (3..=7).contains(&n) } else { n == 8 && s.matches(':').count() == 7 }
}

fn lower(s: &str) -> String {
    s.chars().map(|c| if c == 'İ' { 'i' } else { c.to_lowercase().next().unwrap_or(c) }).collect()
}

fn version_word(w: &str) -> bool {
    let w = lower(w.trim_matches(|c: char| !c.is_alphanumeric()));
    matches!(w.as_str(), "sürüm" | "version" | "v" | "build" | "sürümü")
}

fn ips(words: &[&str], out: &mut Vec<Hit>) {
    for (i, w) in words.iter().enumerate() {
        if !w.contains(['.', ':']) {
            continue;
        }
        let mut t = w.trim_matches(|c: char| ",;\"'()<>{}=!?".contains(c)).trim_end_matches('.');
        if t.ends_with(':') && !t.ends_with("::") {
            t = &t[..t.len() - 1];
        }
        // "IP:1.2.3.4", "host=1.2.3.4"
        let mut label = "";
        if let Some((a, b)) = t.split_once('=').or_else(|| t.split_once(':')) {
            if !a.is_empty() && a.chars().all(char::is_alphabetic) && (ipv4(b) || (ipv6(b) && !ipv6(t))) {
                label = a;
                t = b;
            }
        }
        if ipv4(t) {
            let versioned = version_word(label) || (i > 0 && version_word(words[i - 1]));
            if !versioned {
                push(out, words, i..i + 1, Sort::Ip);
            }
        } else if ipv6(t) {
            push(out, words, i..i + 1, Sort::Ip);
        }
    }
}

// ---------------- anahtar / parola ----------------

const LABELS: [&str; 10] = ["şifre", "sifre", "parola", "password", "passwd", "pwd", "secret", "token", "apikey", "api_key"];

/// Metin bir etiketle mi bitiyor (önünde harf olmadan)
fn is_label(head: &str, prev: Option<&str>) -> bool {
    let h = lower(head.trim_end_matches(['"', '\'']));
    let ends = |l: &str| h.strip_suffix(l).is_some_and(|r| !r.chars().next_back().is_some_and(char::is_alphabetic));
    LABELS.iter().any(|l| ends(l))
        || ends("api key")
        || ends("api-key")
        || (ends("key") && h.len() == 3 && prev.is_some_and(|p| lower(p).ends_with("api")))
}

fn value_ok(v: &str) -> bool {
    let v = v.trim_matches(['"', '\'', ',', ';']);
    !v.starts_with([':', '=']) && v.chars().count() >= 4 && v.chars().any(char::is_alphanumeric)
}

fn entropy(t: &str) -> f64 {
    let mut f = [0u32; 256];
    t.bytes().for_each(|b| f[b as usize] += 1);
    let n = t.len() as f64;
    f.iter().filter(|&&c| c > 0).map(|&c| f64::from(c) / n).map(|p| -p * p.log2()).sum()
}

fn random_like(t: &str) -> bool {
    if t.len() < 24 || !t.bytes().all(|b| b.is_ascii_alphanumeric() || b"_-+/=".contains(&b)) || t.starts_with('/') {
        return false;
    }
    // Yol biçimi: '/' arasında düz sözcük
    if t.contains('/') && t.split('/').any(|p| p.len() >= 4 && p.bytes().all(|b| b.is_ascii_alphabetic())) {
        return false;
    }
    let class = |b: u8| if b.is_ascii_uppercase() { 0 } else if b.is_ascii_lowercase() { 1 } else if b.is_ascii_digit() { 2 } else { 3 };
    let b = t.as_bytes();
    // Sözcüklerden kurulu adlar (dosya, sınıf) seyrek sınıf değiştirir
    let switches = b.windows(2).filter(|p| class(p[0]) != class(p[1]) && class(p[0]) < 3 && class(p[1]) < 3).count();
    b.iter().any(u8::is_ascii_uppercase)
        && b.iter().any(u8::is_ascii_lowercase)
        && b.iter().filter(|c| c.is_ascii_digit()).count() >= 3
        && switches * 100 >= b.len() * 35
        && entropy(t) > 3.8
}

fn known_key(t: &str) -> bool {
    // (önek, önekten sonra en az uzunluk)
    const P: [(&str, usize); 15] = [
        ("sk_live_", 10), ("pk_live_", 10), ("rk_live_", 10), ("sk-", 17), ("ghp_", 20), ("gho_", 20), ("ghs_", 20),
        ("github_pat_", 20), ("glpat-", 16), ("xoxb-", 10), ("xoxp-", 10), ("AIza", 30), ("ya29.", 20), ("hf_", 20), ("npm_", 30),
    ];
    if let Some(r) = t.strip_prefix("AKIA") {
        return r.len() == 16 && r.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
    }
    if t.starts_with("eyJ") {
        return t.len() >= 30 && t.split('.').count() == 3 && t.split('.').all(|p| !p.is_empty());
    }
    P.iter().any(|&(p, min)| {
        t.strip_prefix(p).is_some_and(|r| {
            r.len() >= min
                && (p != "sk-" || r.bytes().any(|b| b.is_ascii_digit()))
                && (!(p == "hf_" || p == "npm_") || r.bytes().all(|b| b.is_ascii_alphanumeric()))
        })
    })
}

fn keys(words: &[&str], out: &mut Vec<Hit>) {
    let n = words.len();
    for (i, w) in words.iter().enumerate() {
        let token = |c: char| c.is_ascii_alphanumeric() || "_-.".contains(c);
        let known = w.split(|c| !token(c)).any(|t| known_key(t.trim_end_matches('.')));
        let bare = w.trim_matches(|c: char| ",;:\"'()[]{}<>.!?".contains(c));
        if known || random_like(bare) {
            push(out, words, i..i + 1, Sort::Key);
        }
        if bare == "Bearer" && i + 1 < n {
            let v = words[i + 1].trim_matches(['"', '\'', ',', ';']);
            if v.len() >= 16 && v.bytes().all(|b| b.is_ascii_graphic()) && v.bytes().any(|b| b.is_ascii_digit()) {
                push(out, words, i + 1..i + 2, Sort::Key);
            }
        }
        let prev = i.checked_sub(1).map(|p| words[p]);
        // a) "etiket=değer"  b) "etiket:" değer
        let mut seen = false;
        for (p, _) in w.match_indices([':', '=']).take(8) {
            if is_label(&w[..p], prev) {
                seen = true;
                let v = &w[p + 1..];
                if v.is_empty() {
                    if i + 1 < n && value_ok(words[i + 1]) {
                        push(out, words, i + 1..i + 2, Sort::Key);
                    }
                } else if value_ok(v) {
                    push(out, words, i..i + 1, Sort::Key);
                }
                break;
            }
        }
        // c) "etiket" ":" değer  ya da  "etiket" "=değer"
        if !seen && i + 1 < n && words[i + 1].starts_with([':', '=']) && is_label(w, prev) {
            if let Some(v) = words[i + 1].strip_prefix([':', '=']) {
                let at = if v.is_empty() { i + 2 } else { i + 1 };
                if at < n && value_ok(if v.is_empty() { words[at] } else { v }) {
                    push(out, words, at..at + 1, Sort::Key);
                }
            }
        }
    }
}

/// OCR satırlarındaki hassas bilgilerin kutuları. Harf uçları dışarıda kalmasın diye biraz taşar.
pub fn boxes(lines: &[Vec<crate::ocr::Word>]) -> Vec<(crate::geom::R, Sort)> {
    lines.iter().flat_map(|l| {
        let w: Vec<&str> = l.iter().map(|w| w.1.as_str()).collect();
        find(&w).into_iter().filter_map(|(g, s)| { let q = l[g].iter().map(|w| w.0).reduce(|a, b| crate::geom::R::pts(crate::geom::pt(a.x.min(b.x), a.y.min(b.y)), crate::geom::pt(a.right().max(b.right()), a.bottom().max(b.bottom()))))?; let e = (q.h * 0.2).clamp(2., 8.); Some((q.inflate(e, e), s)) })
    }).collect()
}
/// Görüntüyü iki ölçekte okuyup bulguları birleştirir: motorun birinde atladığı satır ötekinde çıkar. Engelleyen çağrı.
pub fn search(img: &crate::geom::Raster, lang: &str) -> Result<Vec<(crate::geom::R, Sort)>, String> {
    let mut v = boxes(&crate::ocr::words(img, lang, 1.)?);
    for b in boxes(&crate::ocr::words(img, lang, 0.6).unwrap_or_default()) {
        match v.iter_mut().find(|a| a.0.intersect(b.0).is_some_and(|z| z.w * z.h > 0.3 * (a.0.w * a.0.h).min(b.0.w * b.0.h))) { Some(a) => { let q = a.0; a.0 = crate::geom::R::pts(crate::geom::pt(q.x.min(b.0.x), q.y.min(b.0.y)), crate::geom::pt(q.right().max(b.0.right()), q.bottom().max(b.0.bottom()))); } None => v.push(b) }
    } Ok(v)
}
/// "2 e-posta, 1 telefon"
pub fn summary(v: &[(crate::geom::R, Sort)]) -> String {
    [Sort::Mail, Sort::Phone, Sort::Ip, Sort::Card, Sort::Iban, Sort::Id, Sort::Key].iter().filter_map(|k| { let n = v.iter().filter(|x| x.1 == *k).count(); (n > 0).then(|| format!("{n} {}", k.name())) }).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(line: &str) -> Vec<(Range<usize>, Sort)> {
        find(&line.split_whitespace().collect::<Vec<_>>())
    }

    #[track_caller]
    fn yes(line: &str, r: Range<usize>, s: Sort) {
        assert_eq!(f(line), vec![(r, s)], "{line}");
    }

    #[track_caller]
    fn no(line: &str) {
        assert_eq!(f(line), vec![], "{line}");
    }

    #[test]
    fn mail() {
        use Sort::Mail;
        yes("ali@ornek.com", 0..1, Mail);
        yes("E-posta: <ali.veli@ornek.com.tr>, yaz", 1..2, Mail);
        yes("mailto:deneme+1@ornek.org.", 0..1, Mail);
        yes("ali @ornek.com adresi", 0..2, Mail);
        yes("ali@ornek .com", 0..2, Mail);
        yes("Adres: ali@ ornek.com", 1..3, Mail);
        yes("ali @ ornek .com", 0..4, Mail);
        yes("ali@ornek.com .NET", 0..1, Mail);
        no("@kullanici");
        no("merhaba @kullanici nasılsın");
        no("ali@ornek");
        no("ikon@2x.png");
        no("5 adet @ 10 TL");
    }

    #[test]
    fn phone() {
        use Sort::Phone;
        yes("0532 123 45 67", 0..4, Phone);
        yes("Tel: +90 532 123 45 67", 1..6, Phone);
        yes("(0212) 555 12 34", 0..4, Phone);
        yes("05321234567", 0..1, Phone);
        yes("Tel:05321234567.", 0..1, Phone);
        yes("532-123-45-67", 0..1, Phone);
        yes("+44 20 7946 0958", 0..4, Phone);
        yes("+12025550143", 0..1, Phone);
        yes("O532 l23 45 67", 0..4, Phone);
        no("OSB2 lOl");
        no("Sipariş no 5321234567");
        no("Sipariş 1234567890");
        no("27.12.2026");
        no("2026-12-27 14:30:05");
        no("27.12.2026 - 31.12.2026");
        no("1920x1080");
        no("1920 x 1080");
        no("1.234,56 TL");
        no("12.345.678 bayt");
        no("+40.712776, -74.005974");
        no("41.40338, 2.17403");
        no("+5 puan kazandınız");
        no("Toplam 0 532 öğe");
    }

    #[test]
    fn ip() {
        use Sort::Ip;
        yes("192.168.1.10", 0..1, Ip);
        yes("Sunucu: 10.0.0.1:8080", 1..2, Ip);
        yes("Ağ 10.1.0.0/16.", 1..2, Ip);
        yes("IP:172.16.0.5", 0..1, Ip);
        yes("2001:db8:85a3::8a2e:370:7334", 0..1, Ip);
        yes("2001:0db8:0000:0000:0000:ff00:0042:8329", 0..1, Ip);
        yes("[2001:db8:1::5]:443", 0..1, Ip);
        no("192.168.1.300");
        no("v1.2.3.4");
        no("Sürüm 1.2.3.4");
        no("version: 10.0.19041.1");
        no("Build 6.3.9600.16");
        no("SÜRÜMÜ 1.2.3.4");
        no("12:34:56");
        no("00:11:22:33:44:55");
        no("std::fmt::Display");
        no("1.2.3");
    }

    #[test]
    fn card_iban_id() {
        use Sort::*;
        yes("4111 1111 1111 1111", 0..4, Card);
        yes("Kart: 4111-1111-1111-1111", 1..2, Card);
        yes("378282246310005", 0..1, Card);
        yes("4111 ll11 1111 1111", 0..4, Card);
        no("4111 1111 1111 1112");
        no("1766830000006");
        yes("TR33 0006 1005 1978 6457 8413 26", 0..7, Iban);
        yes("IBAN: TR330006100519786457841326", 1..2, Iban);
        yes("TR 33 0006 1005 1978 6457 8413 26", 0..8, Iban);
        yes("TR33 OOO6 1005 1978 6457 8413 26 nolu", 0..7, Iban);
        yes("GB82 WEST 1234 5698 7654 32", 0..6, Iban);
        yes("DE89370400440532013000", 0..1, Iban);
        no("TR33 0006 1005 1978 6457 8413 27");
        yes("TC: 10000000146", 1..2, Id);
        yes("10000O00146 nolu", 0..1, Id);
        no("1OOOOOOO146");
        no("10000000147");
        no("Takip 12345678901");
    }

    #[test]
    fn key() {
        use Sort::Key;
        yes("sk-proj-abc123def456ghi789jkl", 0..1, Key);
        yes("sk_live_FAKEfake1234567", 0..1, Key);
        yes("ghp_FAKEfakeFAKEfake1234567890abcd", 0..1, Key);
        yes("github_pat_11AAAAAAA0fakefakefake_fake", 0..1, Key);
        yes("glpat-fakeFAKE12345678", 0..1, Key);
        yes("xoxb-1111111111-fakefake", 0..1, Key);
        yes("AKIAFAKEFAKEFAKE1234", 0..1, Key);
        yes("AIzaFAKEfakeFAKEfakeFAKEfake1234567", 0..1, Key);
        yes("ya29.FAKEfakeFAKEfake123456", 0..1, Key);
        yes("eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.c2lnbmF0dXJl", 0..1, Key);
        yes("hf_FAKEfakeFAKEfake12345678", 0..1, Key);
        yes("Authorization: Bearer abc123def456ghi789", 2..3, Key);
        yes("q7RtX2mZpL9vKd4Hs8NwB3cYfG6j", 0..1, Key);
        yes("password=abc123", 0..1, Key);
        yes("DB_PASSWORD=Gizli.1234", 0..1, Key);
        yes("Şifre: Deneme123!", 1..2, Key);
        yes("ŞİFRE : Deneme123", 2..3, Key);
        yes("Parola =abcd12", 1..2, Key);
        yes("API Key: zz99yy88", 2..3, Key);
        yes("\"token\": \"abcd1234\"", 1..2, Key);
        no("Şifre");
        no("Şifre:");
        no("Şifrenizi mi unuttunuz?");
        no("Parolanızı girin ve devam edin");
        no("password reset link");
        no("token::Kind");
        no("sk-button-primary-large-rounded");
        no("Bearer token required");
        no("npm_config_cache_directory_location_default");
        no("UserAccountManager2026ServiceFactoryImpl");
        no("Rapor_2026_Toplanti_Notlari_Son_Halidir");
        no("IMG_20261227_143005_Ekran_Goruntusu.png");
    }

    #[test]
    fn plain() {
        no("Dosya Düzenle Görünüm Yardım");
        no("Ayarlar kaydedildi. Değişiklikler yeniden başlatınca uygulanır.");
        no("Son değişiklik: 27.12.2026 14:30");
        no("Boyut: 2,4 MB (2.516.582 bayt)");
        no("Renk #D9F26B ve #1a2b3c");
        no("C:\\Users\\x\\file.txt");
        no("https://example.com/some/long/path-name-2026");
        no("src/components/Button2026/IndexPage12/View");
        no("X: 1024, Y: 768 — 320×200 piksel");
        no("%45 tamamlandı (123/456)");
        no("");
        assert_eq!(f("ali@ornek.com 0532 123 45 67"), vec![(0..1, Sort::Mail), (1..5, Sort::Phone)]);
        assert_eq!(Sort::Id.name(), "kimlik numarası");
    }

    #[test]
    fn fuzz() {
        let mut x = 0x2545_F491_4F6C_DD1Du64;
        let mut rnd = move |n: u64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x % n
        };
        let bits = [
            "@", ".", ":", "::", "=", "+", "-", "(", ")", "[", "]", "/", "%", "0", "1", "5", "9", "O", "l", "TR", "33", "a", "Z",
            " ", "İ", "ş", "é", "€", "😀", "\u{0}", "\u{301}", "Bearer", "sk-", "eyJ", "AKIA", "token", "api", "key", "\"", ".com", "4111",
        ];
        for _ in 0..30_000 {
            let words: Vec<String> = (0..rnd(9))
                .map(|_| {
                    (0..rnd(12))
                        .map(|_| {
                            if rnd(8) == 0 {
                                char::from_u32(rnd(0x11_0000) as u32).unwrap_or('x').to_string()
                            } else {
                                bits[rnd(bits.len() as u64) as usize].to_string()
                            }
                        })
                        .collect()
                })
                .collect();
            let w: Vec<&str> = words.iter().map(String::as_str).collect();
            let mut last = 0;
            for (r, _) in find(&w) {
                assert!(r.start >= last && r.start < r.end && r.end <= w.len(), "{w:?}");
                last = r.end;
            }
        }
    }
}
