//! JSON, YAML ve TOML dosyasını satır numaralarıyla tek bir ağaca çevirir.

use std::collections::HashMap;
use yaml_rust2::{Event, parser::Parser, scanner::{Marker, TScalarStyle}};

#[derive(Clone, Debug)]
pub struct Dugum {
    pub satir: usize,
    pub ic: Ic,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ic {
    Bos,
    Metin(String),
    Liste(Vec<Dugum>),
    Nesne(Vec<(String, Dugum)>),
}

impl PartialEq for Dugum {
    fn eq(&self, o: &Self) -> bool {
        self.ic == o.ic
    }
}

const EN_DERIN: usize = 120;
const EN_COK: usize = 400_000;

#[allow(dead_code)]
impl Dugum {
    pub fn al(&self, ad: &str) -> Option<&Dugum> {
        self.nesne().iter().find(|(k, _)| k == ad).map(|(_, d)| d)
    }
    pub fn yol(&self, yol: &[&str]) -> Option<&Dugum> {
        yol.iter().try_fold(self, |d, ad| d.al(ad))
    }
    pub fn metin(&self) -> &str {
        if let Ic::Metin(m) = &self.ic { m } else { "" }
    }
    pub fn yazi(&self, yol: &[&str]) -> &str {
        self.yol(yol).map_or("", Dugum::metin)
    }
    pub fn liste(&self) -> &[Dugum] {
        if let Ic::Liste(l) = &self.ic { l } else { &[] }
    }
    pub fn nesne(&self) -> &[(String, Dugum)] {
        if let Ic::Nesne(l) = &self.ic { l } else { &[] }
    }
    pub fn cok(&self) -> Vec<&Dugum> {
        match &self.ic {
            Ic::Liste(l) => l.iter().collect(),
            Ic::Bos => vec![],
            _ => vec![self],
        }
    }
    fn say(&self) -> usize {
        1 + self.liste().iter().map(Dugum::say).sum::<usize>() + self.nesne().iter().map(|(_, d)| d.say()).sum::<usize>()
    }
}

pub fn json(m: &str) -> Option<Dugum> {
    let mut o = Okur { m: m.trim_start_matches('\u{feff}').as_bytes(), i: 0, satir: 1 };
    let d = o.deger(0)?;
    o.bosluk();
    (o.i == o.m.len()).then_some(d)
}

struct Okur<'a> {
    m: &'a [u8],
    i: usize,
    satir: usize,
}

impl Okur<'_> {
    fn b(&self) -> u8 {
        self.m.get(self.i).copied().unwrap_or(0)
    }
    fn ilerle(&mut self) {
        self.satir += (self.b() == b'\n') as usize;
        self.i += 1;
    }
    fn bosluk(&mut self) {
        loop {
            while self.b().is_ascii_whitespace() {
                self.ilerle();
            }
            if self.m[self.i.min(self.m.len())..].starts_with(b"//") {
                while self.i < self.m.len() && self.b() != b'\n' {
                    self.i += 1;
                }
            } else if self.m[self.i.min(self.m.len())..].starts_with(b"/*") {
                self.i += 2;
                while self.i < self.m.len() && !self.m[self.i..].starts_with(b"*/") {
                    self.ilerle();
                }
                self.i += 2;
            } else {
                return;
            }
        }
    }
    fn tirnakli(&mut self) -> Option<String> {
        let (bas, t) = (self.i, self.b());
        self.i += 1;
        while self.b() != t {
            if self.i >= self.m.len() || self.b() == b'\n' {
                return None;
            }
            self.i += if self.b() == b'\\' { 2 } else { 1 };
        }
        self.i += 1;
        let ham = std::str::from_utf8(self.m.get(bas..self.i)?).ok()?;
        Some(serde_json::from_str(ham).unwrap_or_else(|_| ham[1..ham.len() - 1].to_string()))
    }
    fn deger(&mut self, derin: usize) -> Option<Dugum> {
        self.bosluk();
        let satir = self.satir;
        let ic = match self.b() {
            _ if derin > EN_DERIN => return None,
            b'{' => {
                self.i += 1;
                let mut l = vec![];
                loop {
                    self.bosluk();
                    if self.b() == b'}' {
                        break;
                    }
                    let ad = if matches!(self.b(), b'"' | b'\'') { self.tirnakli()? } else { self.yalin()? };
                    self.bosluk();
                    if self.b() != b':' {
                        return None;
                    }
                    self.i += 1;
                    l.push((ad, self.deger(derin + 1)?));
                    self.bosluk();
                    match self.b() {
                        b',' => self.i += 1,
                        b'}' => break,
                        _ => return None,
                    }
                }
                self.i += 1;
                Ic::Nesne(l)
            }
            b'[' => {
                self.i += 1;
                let mut l = vec![];
                loop {
                    self.bosluk();
                    if self.b() == b']' {
                        break;
                    }
                    l.push(self.deger(derin + 1)?);
                    self.bosluk();
                    match self.b() {
                        b',' => self.i += 1,
                        b']' => break,
                        _ => return None,
                    }
                }
                self.i += 1;
                Ic::Liste(l)
            }
            b'"' | b'\'' => Ic::Metin(self.tirnakli()?),
            _ => match self.yalin()?.as_str() {
                "null" => Ic::Bos,
                m => Ic::Metin(m.into()),
            },
        };
        Some(Dugum { satir, ic })
    }
    fn yalin(&mut self) -> Option<String> {
        let bas = self.i;
        while self.b().is_ascii_alphanumeric() || b"+-._$".contains(&self.b()) && self.i < self.m.len() {
            self.i += 1;
        }
        (self.i > bas).then(|| String::from_utf8_lossy(&self.m[bas..self.i]).into_owned())
    }
}

#[allow(dead_code)]
pub fn yaml(m: &str) -> Vec<Dugum> {
    let (mut k, mut p) = (Kur::default(), Parser::new_from_str(m));
    while let Ok((e, y)) = p.next_token() {
        if e == Event::StreamEnd || !k.olay(e, y) {
            break;
        }
    }
    k.belgeler
}

struct Acik {
    dugum: Dugum,
    anahtar: Option<String>,
    capa: usize,
    derin: usize,
}

#[derive(Default)]
struct Kur {
    belgeler: Vec<Dugum>,
    yigin: Vec<Acik>,
    capa: HashMap<usize, (Dugum, usize)>,
    toplam: usize,
}

impl Kur {
    fn ekle(&mut self, d: Dugum, capa: usize, derin: usize) {
        if capa > 0 {
            self.capa.insert(capa, (d.clone(), derin));
        }
        let Some(ust) = self.yigin.last_mut() else { return self.belgeler.push(d) };
        ust.derin = ust.derin.max(derin + 1);
        match &mut ust.dugum.ic {
            Ic::Liste(l) => l.push(d),
            Ic::Nesne(l) => match ust.anahtar.take() {
                None => ust.anahtar = Some(if let Ic::Metin(m) = d.ic { m } else { String::new() }),
                Some(k) if k == "<<" => {
                    let yeni: Vec<_> = d.cok().iter().flat_map(|x| x.nesne()).filter(|(k, _)| !l.iter().any(|(v, _)| v == k)).cloned().collect();
                    l.extend(yeni);
                }
                Some(k) => l.push((k, d)),
            },
            _ => {}
        }
    }
    fn olay(&mut self, e: Event, y: Marker) -> bool {
        self.toplam += 1;
        let satir = y.line().max(1);
        let ac = |ic, capa| Acik { dugum: Dugum { satir, ic }, anahtar: None, capa, derin: 0 };
        match e {
            Event::Scalar(m, bicim, capa, _) => {
                let bos = bicim == TScalarStyle::Plain && matches!(m.as_str(), "" | "~" | "null" | "Null" | "NULL");
                self.ekle(Dugum { satir, ic: if bos { Ic::Bos } else { Ic::Metin(m) } }, capa, 0);
            }
            Event::SequenceStart(capa, _) => self.yigin.push(ac(Ic::Liste(vec![]), capa)),
            Event::MappingStart(capa, _) => self.yigin.push(ac(Ic::Nesne(vec![]), capa)),
            Event::SequenceEnd | Event::MappingEnd => {
                if let Some(a) = self.yigin.pop() {
                    self.ekle(a.dugum, a.capa, a.derin);
                }
            }
            Event::Alias(n) => {
                let (d, derin) = self.capa.get(&n).cloned().unwrap_or((Dugum { satir, ic: Ic::Bos }, 0));
                self.toplam += d.say();
                if self.toplam > EN_COK || derin + self.yigin.len() > EN_DERIN {
                    return false;
                }
                self.ekle(Dugum { satir, ic: d.ic }, 0, derin);
            }
            _ => {}
        }
        self.toplam <= EN_COK && self.yigin.len() <= EN_DERIN
    }
}

pub fn toml(m: &str) -> Option<Dugum> {
    use toml::de::{DeTable, DeValue};
    let satir = |k: usize| m.as_bytes()[..k.min(m.len())].iter().filter(|b| **b == b'\n').count() + 1;
    fn deger(v: &toml::Spanned<DeValue>, satir: &dyn Fn(usize) -> usize) -> Dugum {
        let ic = match v.get_ref() {
            DeValue::String(s) => Ic::Metin(s.to_string()),
            DeValue::Integer(n) => Ic::Metin(n.to_string()),
            DeValue::Float(n) => Ic::Metin(n.to_string()),
            DeValue::Boolean(b) => Ic::Metin(b.to_string()),
            DeValue::Datetime(t) => Ic::Metin(t.to_string()),
            DeValue::Array(l) => Ic::Liste(l.iter().map(|x| deger(x, satir)).collect()),
            DeValue::Table(t) => Ic::Nesne(tablo(t, satir)),
        };
        Dugum { satir: satir(v.span().start), ic }
    }
    fn tablo(t: &DeTable, satir: &dyn Fn(usize) -> usize) -> Vec<(String, Dugum)> {
        t.iter().map(|(k, v)| (k.get_ref().to_string(), Dugum { satir: satir(k.span().start), ..deger(v, satir) })).collect()
    }
    DeTable::parse(m).ok().map(|t| Dugum { satir: 1, ic: Ic::Nesne(tablo(t.get_ref(), &satir)) })
}
