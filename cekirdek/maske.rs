//! Kaynak kodu iki kopyaya ayırır: `kod`da yorumlar, `yapi`da yorumlarla birlikte metinlerin içi de boşlukla kapatılır.
//! Boylar değişmez, bulunan konum asıl dosyadakiyle aynıdır.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dil {
    Js,
    Cs,
    Java,
    Py,
    Php,
    Go,
    Rust,
    Ruby,
    C,
    Kabuk,
    PowerShell,
    Html,
    Sql,
    Ayar,
}

pub fn dil(goreli: &str) -> Option<Dil> {
    let ad = goreli.rsplit('/').next().unwrap_or(goreli).to_ascii_lowercase();
    if ad == "dockerfile" || ad.starts_with("dockerfile.") || ad.starts_with(".env") {
        return Some(Dil::Ayar);
    }
    Some(match ad.rsplit_once('.')?.1 {
        "js" | "jsx" | "ts" | "tsx" | "mjs" | "cjs" | "mts" | "cts" => Dil::Js,
        "cs" => Dil::Cs,
        "java" | "kt" | "kts" | "scala" | "groovy" | "dart" | "swift" => Dil::Java,
        "py" | "pyw" => Dil::Py,
        "php" => Dil::Php,
        "go" => Dil::Go,
        "rs" => Dil::Rust,
        "rb" => Dil::Ruby,
        "c" | "h" | "cc" | "cpp" | "hpp" => Dil::C,
        "sh" | "bash" | "zsh" => Dil::Kabuk,
        "ps1" | "psm1" => Dil::PowerShell,
        "html" | "htm" | "vue" | "svelte" | "cshtml" | "razor" => Dil::Html,
        "sql" => Dil::Sql,
        "json" | "jsonc" | "yml" | "yaml" | "toml" | "ini" | "cfg" | "conf" | "config" | "xml" | "csproj" | "sln" => Dil::Ayar,
        _ => return None,
    })
}

pub struct Maske {
    pub kod: String,
    pub yapi: String,
}

struct Isci<'a> {
    m: &'a [u8],
    kod: Vec<u8>,
    yapi: Vec<u8>,
    i: usize,
}

impl Isci<'_> {
    fn bak(&self, s: &[u8]) -> bool {
        self.m[self.i..].starts_with(s)
    }
    fn kapat(v: &mut [u8]) {
        v.iter_mut().filter(|b| **b != b'\n').for_each(|b| *b = b' ');
    }
    fn yorum(&mut self, son: usize) {
        let son = son.min(self.m.len());
        Self::kapat(&mut self.kod[self.i..son]);
        Self::kapat(&mut self.yapi[self.i..son]);
        self.i = son;
    }
    fn bul(&self, s: &[u8], bas: usize) -> usize {
        self.m.get(bas..).and_then(|k| k.windows(s.len()).position(|w| w == s)).map_or(self.m.len(), |n| bas + n)
    }
    fn metin(&mut self, on: usize, kapa: &[u8], kacis: Option<u8>, satirda: bool) {
        let bas = self.i + on;
        let mut j = bas;
        while j < self.m.len() {
            if self.m[j..].starts_with(kapa) {
                if kacis.is_none() && kapa.len() == 1 && self.m.get(j + 1) == Some(&kapa[0]) {
                    j += 2;
                    continue;
                }
                break;
            }
            if satirda && self.m[j] == b'\n' {
                break;
            }
            j += if kacis == Some(self.m[j]) { 2 } else { 1 };
        }
        let j = j.min(self.m.len());
        Self::kapat(&mut self.yapi[bas.min(j)..j]);
        self.i = if self.m[j..].starts_with(kapa) { j + kapa.len() } else { j };
    }
}

pub fn maskele(metin: &str, d: Dil) -> Maske {
    let mut kaynak = metin.as_bytes().to_vec();
    match d {
        Dil::Html => yalniz(&mut kaynak, metin, "<script", ">", "</script"),
        Dil::Php => yalniz(&mut kaynak, metin, "<?", "", "?>"),
        Dil::Ayar | Dil::Sql => return Maske { kod: metin.into(), yapi: metin.into() },
        _ => {}
    }
    let mut s = Isci { kod: kaynak.clone(), yapi: kaynak.clone(), m: &kaynak, i: 0 };
    tara(&mut s, if d == Dil::Html { Dil::Js } else { d }, false);
    let yaz = |v: Vec<u8>| String::from_utf8(v).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).replace('\u{FFFD}', " "));
    Maske { kod: yaz(s.kod), yapi: yaz(s.yapi) }
}

fn yalniz(v: &mut [u8], metin: &str, ac: &str, son: &str, kapa: &str) {
    let kucuk = metin.to_ascii_lowercase();
    let mut i = 0;
    while i < v.len() {
        let bas = kucuk[i..].find(ac).map_or(v.len(), |n| {
            let a = i + n + ac.len();
            kucuk[a..].find(son).map_or(v.len(), |k| a + k + son.len())
        });
        Isci::kapat(&mut v[i..bas]);
        i = kucuk[bas..].find(kapa).map_or(v.len(), |n| bas + n);
        if i < v.len() {
            Isci::kapat(&mut v[i..i + kapa.len()]);
            i += kapa.len();
        }
    }
}

fn tara(s: &mut Isci, d: Dil, sus: bool) {
    use Dil::*;
    let cizgi = matches!(d, Js | Cs | Java | C | Go | Rust | Php);
    let kare = matches!(d, Py | Ruby | Kabuk | PowerShell | Php);
    let mut derinlik = 0;
    while s.i < s.m.len() {
        let b = s.m[s.i];
        if cizgi && s.bak(b"//") || (kare && b == b'#' && (d != Kabuk || s.i == 0 || s.m[s.i - 1].is_ascii_whitespace())) {
            let son = s.bul(b"\n", s.i);
            s.yorum(son);
        } else if cizgi && s.bak(b"/*") {
            let son = s.bul(b"*/", s.i + 2) + 2;
            s.yorum(son);
        } else if d == PowerShell && s.bak(b"<#") {
            let son = s.bul(b"#>", s.i + 2) + 2;
            s.yorum(son);
        } else if d == Cs && (s.bak(b"$\"") || s.bak(b"$@\"") || s.bak(b"@$\"")) {
            match (s.bak(b"$\"\"\""), s.bak(b"$\"")) {
                (true, _) => delikli(s, d, 4, b"\"\"\"", None, false),
                (_, true) => delikli(s, d, 2, b"\"", Some(b'\\'), true),
                _ => delikli(s, d, 3, b"\"", None, false),
            }
        } else if d == Py && let Some((on, kapa)) = f_metni(s) {
            delikli(s, d, on, &kapa, Some(b'\\'), kapa.len() == 1);
        } else if matches!(d, Py | Java | Cs) && s.bak(b"\"\"\"") {
            s.metin(3, b"\"\"\"", (d != Cs).then_some(b'\\'), false);
        } else if d == Py && s.bak(b"'''") {
            s.metin(3, b"'''", Some(b'\\'), false);
        } else if d == Cs && s.bak(b"@\"") {
            s.metin(2, b"\"", None, false);
        } else if d == Rust && b == b'r' && !onceki_sozcuk(s) && s.m[s.i + 1..].iter().find(|x| **x != b'#') == Some(&b'"') {
            let n = s.m[s.i + 1..].iter().take_while(|x| **x == b'#').count();
            s.metin(n + 2, &[&[b'"'][..], &vec![b'#'; n]].concat(), Some(0), false);
        } else if b == b'`' && d == Js {
            sablon(s);
        } else if b == b'`' && d == Go {
            s.metin(1, b"`", Some(0), false);
        } else if b == b'"' {
            s.metin(1, b"\"", Some(if d == PowerShell { b'`' } else { b'\\' }), matches!(d, Js | Cs | Java | C | Go | Py));
        } else if b == b'\'' {
            match d {
                Rust if !(s.m.get(s.i + 1) == Some(&b'\\') || s.m.get(s.i + 2) == Some(&b'\'')) => s.i += 1,
                Kabuk | PowerShell => s.metin(1, b"'", None, false),
                _ => s.metin(1, b"'", Some(b'\\'), matches!(d, Js | Cs | Java | C | Go | Rust | Py)),
            }
        } else if d == Js && b == b'/' && duzenli_mi(s) {
            duzenli(s);
        } else {
            if sus {
                derinlik += (b == b'{') as i32 - (b == b'}') as i32;
                if derinlik < 0 {
                    return;
                }
            }
            s.i += 1;
        }
    }
}

fn onceki_sozcuk(s: &Isci) -> bool {
    s.i > 0 && (s.m[s.i - 1].is_ascii_alphanumeric() || s.m[s.i - 1] == b'_')
}

fn sablon(s: &mut Isci) {
    s.i += 1;
    while s.i < s.m.len() && s.m[s.i] != b'`' {
        if s.bak(b"${") {
            s.i += 2;
            tara(s, Dil::Js, true);
            s.i += 1;
            continue;
        }
        let n = if s.m[s.i] == b'\\' { 2 } else { 1 };
        let son = (s.i + n).min(s.m.len());
        Isci::kapat(&mut s.yapi[s.i..son]);
        s.i = son;
    }
    s.i = (s.i + 1).min(s.m.len());
}

fn delikli(s: &mut Isci, d: Dil, on: usize, kapa: &[u8], kacis: Option<u8>, satirda: bool) {
    s.i += on;
    while s.i < s.m.len() {
        let cift = kacis.is_none() && kapa.len() == 1 && s.bak(&[kapa[0], kapa[0]]);
        if !cift && s.bak(kapa) {
            s.i += kapa.len();
            return;
        }
        if satirda && s.m[s.i] == b'\n' {
            return;
        }
        if s.m[s.i] == b'{' && !s.bak(b"{{") {
            s.i += 1;
            tara(s, d, true);
            s.i += 1;
            continue;
        }
        let n = if cift || kacis == Some(s.m[s.i]) || s.bak(b"{{") || s.bak(b"}}") { 2 } else { 1 };
        let son = (s.i + n).min(s.m.len());
        Isci::kapat(&mut s.yapi[s.i..son]);
        s.i = son;
    }
    s.i = s.m.len();
}

fn f_metni(s: &Isci) -> Option<(usize, Vec<u8>)> {
    let k = &s.m[s.i..];
    let n = k.iter().take_while(|b| b"fFrR".contains(b)).count();
    let t = *k.get(n)?;
    if onceki_sozcuk(s) || !(1..=2).contains(&n) || !k[..n].iter().any(|b| b"fF".contains(b)) || !matches!(t, b'"' | b'\'') {
        return None;
    }
    let uc = if k[n..].starts_with(&[t, t, t]) { 3 } else { 1 };
    Some((n + uc, vec![t; uc]))
}

fn duzenli_mi(s: &Isci) -> bool {
    let once = s.m[..s.i].trim_ascii_end();
    let Some(son) = once.last() else { return true };
    if son.is_ascii_alphanumeric() || *son == b'_' || *son == b'$' {
        let bas = once.iter().rposition(|b| !(b.is_ascii_alphanumeric() || *b == b'_' || *b == b'$')).map_or(0, |n| n + 1);
        return [&b"return"[..], b"typeof", b"case", b"in", b"of", b"delete", b"void", b"throw", b"else", b"do", b"yield", b"await"].contains(&&once[bas..]);
    }
    !matches!(son, b')' | b']' | b'}' | b'"' | b'\'' | b'`')
}

fn duzenli(s: &mut Isci) {
    let (mut j, mut sinif) = (s.i + 1, false);
    while j < s.m.len() && s.m[j] != b'\n' {
        match s.m[j] {
            b'\\' => j += 1,
            b'[' => sinif = true,
            b']' => sinif = false,
            b'/' if !sinif => {
                let (a, j) = (s.i + 1, j.min(s.m.len()));
                Isci::kapat(&mut s.yapi[a..j]);
                Isci::kapat(&mut s.kod[a..j]);
                s.i = j + 1;
                return;
            }
            _ => {}
        }
        j += 1;
    }
    s.i += 1;
}

/// Eşleşen süslü ayraçlar: açılış konumu -> kapanış konumu
pub fn ayraclar(yapi: &str) -> std::collections::HashMap<usize, usize> {
    let (mut yigin, mut m) = (vec![], std::collections::HashMap::new());
    for (n, b) in yapi.bytes().enumerate() {
        match b {
            b'{' => yigin.push(n),
            b'}' => {
                if let Some(a) = yigin.pop() {
                    m.insert(a, n);
                }
            }
            _ => {}
        }
    }
    m
}

/// Bir döngü bloğunun bayt aralığı (`bas..son`), toplam derinliği, dinamik (sınırsız) derinliği
/// ve protokol gereği zorunlu sıralı olup olmadığı.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DonguBlok {
    pub baslik: usize,
    pub bas: usize,
    pub son: usize,
    pub derinlik: usize,
    /// İçinde bulunan (kendisi dahil) dinamik / sınırsız döngü sayısı.
    /// Örn: 16x16x16 sabit voxel döngüsünde derinlik=3 ama dinamik_derinlik=0 olur.
    pub dinamik_derinlik: usize,
    /// Döngü başlığı sabit küçük bir sınırla (<= 64, .slice(-1), küçük sabit dizi) mı dönüyor?
    pub sabit_kucuk: bool,
    /// Döngü protokol/veri bağımlılığı gereği zorunlu sıralı mı (WebSocket/stream/retry/cursor)?
    pub sirali_zorunlu: bool,
}

/// Döngü başlığında sabit ve küçük bir sınır (<= 64, küçük dizi literali, .slice(-1) vb.) olup olmadığını tespit eder.
fn sabit_kucuk_mu(baslik_metni: &str) -> bool {
    let b = baslik_metni.trim();
    // 1. Küçük sayısal üst sınır: `< 32`, `<= 16`, `0..16`, `0..=32`, `range(16)`, `range(0, 16)`
    static R_LIM: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?:<=?\s*(\d+)\b|\.\.=?(\d+)\b|\brange\s*\(\s*(?:\d+\s*,\s*)?(\d+)\s*\)|\.take\s*\(\s*(\d+)\s*\)|\.slice\s*\(\s*(?:-\s*(\d+)|0\s*,\s*(\d+))\s*\))").unwrap()
    });
    for cap in R_LIM.captures_iter(b) {
        for g in 1..=6 {
            if let Some(m) = cap.get(g) {
                if let Ok(n) = m.as_str().parse::<u64>() {
                    if n <= 64 {
                        return true;
                    }
                }
            }
        }
    }
    // 2. Küçük literal liste üzerinde dönme: `for x of [a, b, c]` veya `in (a, b, c)` (<= 8 öğe)
    static R_ARR: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"\b(?:of|in)\s*[\[\(]([^\]\)\n]{1,120})[\]\)]").unwrap()
    });
    if let Some(cap) = R_ARR.captures(b) {
        let ic = cap[1].trim();
        if !ic.is_empty() && ic.split(',').count() <= 8 {
            return true;
        }
    }
    // 3. Küçük sabit tanımlı boyut sabitleri (RGB/RGBA kanalları, 3x3 / 4x4 matris, chunk/tile boyutu)
    static R_CONST: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?i)(?:<=?\s*(?:CHUNK_SIZE|TILE_SIZE|KERNEL_SIZE|CHANNELS|RGB|RGBA|DIM|AXES|SIDES|DIRS|DIRECTIONS)\b)").unwrap()
    });
    R_CONST.is_match(b)
}

/// Döngünün stream/socket okuma, retry/failover veya sayfalama cursor'ı nedeniyle doğası gereği sıralı olup olmadığını tespit eder.
fn sirali_zorunlu_mu(baslik_metni: &str, govde: &str) -> bool {
    let b = baslik_metni.to_ascii_lowercase();
    let g = govde.to_ascii_lowercase();
    // 1. while / loop akış / soket / kanal okuma pompaları
    if b.starts_with("while") || b.starts_with("loop") {
        let akis_iz = [
            "receiveasync", "readasync", "read(", ".read(", "recv(", "recv_from",
            "readline", "oku(", "accept(", "next(", "next_message", "poll(",
            "cursor", "nextpage", "next_page", "nexttoken", "next_token", "hasmore", "has_more",
            "offset +=", "page +=", "sayfa +=",
        ];
        if akis_iz.iter().any(|k| g.contains(k) || b.contains(k)) {
            return true;
        }
    }
    // 2. Retry / Failover / Backoff döngüleri (erken return veya break + sleep/delay/attempt)
    let retry_iz = [
        "retry", "attempt", "deneme", "backoff", "sleep(", "task.delay",
        "settimeout", "tokio::time::sleep", "time.sleep", "fallback", "mirror", "yedek",
    ];
    if retry_iz.iter().any(|k| g.contains(k) || b.contains(k)) {
        return true;
    }
    // 3. Başarılı olunca ilk adımda döngüden çıkan failover (`try { ... return ... } catch` veya `if (...) return/break`)
    if (g.contains("try") && g.contains("return ")) || (g.contains("if ") && (g.contains("break;") || g.contains("break\n"))) {
        if g.contains("catch") || g.contains("ok(") || g.contains("is_ok") || g.contains("res.ok") || g.contains("status == 200") {
            return true;
        }
    }
    // 4. Stream / AsyncIterator (`for await`)
    if b.starts_with("for await") || b.starts_with("async for") {
        return true;
    }
    false
}

/// Maskelenmiş `yapi` metnindeki döngü gövdelerini bulur (süslü ayraçlı diller ve Python girintisi).
pub fn dongu_bloklari(yapi: &str, d: Dil) -> Vec<DonguBlok> {
    let mut bloklar = Vec::new();
    if d == Dil::Py {
        let mut ofset = 0usize;
        let mut satirlar: Vec<(usize, usize, usize, &str)> = Vec::new();
        for s in yapi.split_inclusive('\n') {
            let ic = s.trim_end_matches(['\r', '\n']);
            let girinti = ic.bytes().take_while(|b| *b == b' ' || *b == b'\t').count();
            satirlar.push((ofset, ofset + s.len(), girinti, ic.trim()));
            ofset += s.len();
        }
        for i in 0..satirlar.len() {
            let (baslik, _, girinti, trim) = satirlar[i];
            let baslar = trim.starts_with("for ")
                || trim.starts_with("while ")
                || trim.starts_with("async for ");
            if !baslar || !trim.ends_with(':') {
                continue;
            }
            let mut son = satirlar[i].1;
            for j in (i + 1)..satirlar.len() {
                if satirlar[j].3.is_empty() {
                    continue;
                }
                if satirlar[j].2 <= girinti {
                    break;
                }
                son = satirlar[j].1;
            }
            if son > satirlar[i].1 {
                let bas = satirlar[i].1;
                let sabit_kucuk = sabit_kucuk_mu(trim);
                let sirali_zorunlu = sirali_zorunlu_mu(trim, &yapi[bas..son.min(yapi.len())]);
                bloklar.push(DonguBlok {
                    baslik,
                    bas,
                    son,
                    derinlik: 1,
                    dinamik_derinlik: usize::from(!sabit_kucuk),
                    sabit_kucuk,
                    sirali_zorunlu,
                });
            }
        }
    } else if matches!(d, Dil::Js | Dil::Cs | Dil::Java | Dil::Rust | Dil::Go | Dil::C | Dil::Php) {
        let es = ayraclar(yapi);
        let b = yapi.as_bytes();
        let mut gorulen_bas = std::collections::HashSet::new();
        static R: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new(r"\b(?:for\s+await|for|foreach|while|loop)\b|\.forEach\s*\(").unwrap());
        for m in R.find_iter(yapi) {
            let for_each = m.as_str().starts_with('.');
            let mut i = m.end();
            let mut par = if for_each { 1i32 } else { 0 };
            let sinir = (i + 260).min(b.len());
            while i < sinir {
                match b[i] {
                    b'(' => par += 1,
                    b')' => {
                        par -= 1;
                        if par < 0 || (for_each && par == 0) {
                            break;
                        }
                    }
                    b';' if par == 0 => break,
                    b'{' if (!for_each && par == 0) || (for_each && par == 1) => {
                        if let Some(&kapa) = es.get(&i) {
                            if kapa > i + 1 && gorulen_bas.insert(i) {
                                let baslik_metni = &yapi[m.start()..i];
                                let govde = &yapi[i..kapa.min(yapi.len())];
                                let sabit_kucuk = sabit_kucuk_mu(baslik_metni);
                                let sirali_zorunlu = sirali_zorunlu_mu(baslik_metni, govde);
                                bloklar.push(DonguBlok {
                                    baslik: m.start(),
                                    bas: i,
                                    son: kapa,
                                    derinlik: 1,
                                    dinamik_derinlik: usize::from(!sabit_kucuk),
                                    sabit_kucuk,
                                    sirali_zorunlu,
                                });
                            }
                        }
                        break;
                    }
                    _ => {}
                }
                i += 1;
            }
        }
    }
    // İç içelik derinliğini ve dinamik derinliği hesapla
    for i in 0..bloklar.len() {
        let (a, c) = (bloklar[i].bas, bloklar[i].son);
        let mut d_say = 1;
        let mut din_say = usize::from(!bloklar[i].sabit_kucuk);
        for j in 0..bloklar.len() {
            if i != j && bloklar[j].bas < a && bloklar[j].son >= c {
                d_say += 1;
                if !bloklar[j].sabit_kucuk {
                    din_say += 1;
                }
            }
        }
        bloklar[i].derinlik = d_say;
        bloklar[i].dinamik_derinlik = din_say;
    }
    bloklar
}

/// Verilen bayt konumunun herhangi bir döngü içinde olup olmadığını döndürür.
/// Q2 Kuralı: Sabit küçük döngüler de DAHİLDİR — çünkü 16x16x16 içine DB sorgusu/LOH koymak hâlâ tehlikelidir!
pub fn dongu_icinde_mi(bloklar: &[DonguBlok], konum: usize) -> bool {
    bloklar.iter().any(|b| konum > b.bas && konum < b.son)
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn donguler_ve_dinamik_derinlik_ayrilir() {
        let js = "for (let i=0;i<n;i++) {\n  for (let j=0;j<m;j++) {\n    arr.includes(j);\n  }\n}";
        let m = maskele(js, Dil::Js);
        let b = dongu_bloklari(&m.yapi, Dil::Js);
        assert_eq!(b.len(), 2);
        assert_eq!(b[1].derinlik, 2);
        assert_eq!(b[1].dinamik_derinlik, 2);
        let pos = m.yapi.find("includes").unwrap();
        assert!(dongu_icinde_mi(&b, pos));

        // Minecraft 16x16x16 sabit chunk döngüsü: derinlik=3 ama dinamik_derinlik=0!
        let mc = "for (int x=0;x<16;x++) { for (int y=0;y<16;y++) { for (int z=0;z<16;z++) { db.query(z); } } }";
        let mm = maskele(mc, Dil::Cs);
        let bm = dongu_bloklari(&mm.yapi, Dil::Cs);
        assert_eq!(bm.len(), 3);
        assert_eq!(bm[2].derinlik, 3);
        assert_eq!(bm[2].dinamik_derinlik, 0);
        // Q2 Kuralı: Sabit 3D döngünün içindeki db.query yine de döngü içinde sayılır!
        assert!(dongu_icinde_mi(&bm, mm.yapi.find("query").unwrap()));

        // WebSocket ReceiveAsync döngüsü zorunlu sıralı algılanır
        let ws = "while (ws.State == Open) { var r = await ws.ReceiveAsync(buf, ct); }";
        let mw = maskele(ws, Dil::Cs);
        let bw = dongu_bloklari(&mw.yapi, Dil::Cs);
        assert_eq!(bw.len(), 1);
        assert!(bw[0].sirali_zorunlu);

        let py = "for a in xs:\n    for b in ys:\n        hit(b)\nprint(1)\n";
        let mp = maskele(py, Dil::Py);
        let bp = dongu_bloklari(&mp.yapi, Dil::Py);
        assert_eq!(bp.len(), 2);
        assert_eq!(bp[1].derinlik, 2);
        assert!(!dongu_icinde_mi(&bp, mp.yapi.find("print").unwrap()));
    }
}
