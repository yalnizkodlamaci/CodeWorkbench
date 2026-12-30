//! Hızlı ve güvenli HTTP/1.1 istemcisi (Çoklu API Yük & Stres Testi ve Sağlık İzleyici için).

use crate::{ag, hata::{Hata, Sonuc}, modul::Baglam};
use bytes::BytesMut;
use serde::Serialize;
use std::{io::{self, Read}, time::Duration};
use tokio::{io::{AsyncReadExt, AsyncWriteExt}, time::{Instant, timeout_at}};
use url::Url;

const BASLIK_SINIRI: usize = 256 * 1024;
const KIMLIK: &str = concat!("CodeWorkbench/", env!("CARGO_PKG_VERSION"));

#[derive(Clone)]
pub struct Istek {
    pub yontem: String,
    pub adres: Url,
    pub basliklar: Vec<(String, String)>,
    pub govde: Vec<u8>,
    pub sure: Duration,
    pub yonlendirme: usize,
    pub sertifika_sart: bool,
    pub sinir: usize,
}

impl Istek {
    pub fn al(adres: Url) -> Self {
        Self {
            yontem: "GET".into(),
            adres,
            basliklar: vec![],
            govde: vec![],
            sure: Duration::from_secs(10),
            yonlendirme: 3,
            sertifika_sart: false,
            sinir: 2 << 20,
        }
    }
    pub fn yontemle(mut self, y: &str) -> Self {
        self.yontem = y.into();
        self
    }
    pub fn surede_ms(mut self, ms: u64) -> Self {
        self.sure = Duration::from_millis(ms.max(200));
        self
    }
    pub fn yonlendirmesiz(mut self) -> Self {
        self.yonlendirme = 0;
        self
    }
    fn var(&self, ad: &str) -> bool {
        self.basliklar.iter().any(|(a, _)| a.eq_ignore_ascii_case(ad))
    }
}

#[derive(Serialize, Clone, Default, Debug)]
pub struct Sureler {
    pub dns: f64,
    pub baglanti: f64,
    pub tls: f64,
    pub bekleme: f64,
    pub indirme: f64,
    pub toplam: f64,
}

#[derive(Serialize, Clone, Debug)]
pub struct Yanit {
    pub durum: u16,
    pub basliklar: Vec<(String, String)>,
    #[serde(skip)]
    #[allow(dead_code)]
    pub govde: Vec<u8>,
    pub ham_boyut: usize,
    pub kesildi: bool,
    pub sureler: Sureler,
}

impl Yanit {
    pub fn baslik<'a>(&'a self, ad: &'a str) -> Option<&'a str> {
        self.basliklar.iter().find(|(a, _)| a.eq_ignore_ascii_case(ad)).map(|(_, d)| d.as_str())
    }
}

enum Kesinti {
    Sure,
    Ag(io::Error),
    Bozuk(&'static str),
}

impl Kesinti {
    fn hata(self, u: &Url) -> Hata {
        match self {
            Self::Sure => ag::zaman_asimi(u),
            Self::Ag(e) => Hata::yeni("koptu", format!("{} bağlantıyı kesti ({e}).", ag::kisa(u))),
            Self::Bozuk(m) => Hata::yeni("bicim", m),
        }
    }
}

pub async fn gonder(b: &Baglam, ilk: &Istek) -> Sonuc<Yanit> {
    let bitis = Instant::now() + ilk.sure;
    let mut i = ilk.clone();
    let mut adim = 0usize;
    loop {
        let y = b.durdurulabilir(tek(b, &i, bitis)).await?;
        let konum = if (300..400).contains(&y.durum) { y.baslik("location").map(str::to_string) } else { None };
        let (Some(konum), true) = (konum, ilk.yonlendirme > 0 && adim < ilk.yonlendirme) else { return Ok(y) };
        let Ok(yeni) = i.adres.join(&konum) else { return Ok(y) };
        if !matches!(yeni.scheme(), "http" | "https") {
            return Ok(y);
        }
        adim += 1;
        if (y.durum == 303 && i.yontem != "HEAD") || (matches!(y.durum, 301 | 302) && i.yontem == "POST") {
            i.yontem = "GET".into();
            i.govde.clear();
        }
        i.adres = yeni;
    }
}

async fn tek(b: &Baglam, i: &Istek, bitis: Instant) -> Sonuc<Yanit> {
    let ham = istek_yaz(i)?;
    let bas = Instant::now();
    let bag = timeout_at(bitis, ag::ac(b, &i.adres, i.sertifika_sart)).await.map_err(|_| ag::zaman_asimi(&i.adres))??;
    let mut akis = bag.akis;
    let yazildi = timeout_at(bitis, async {
        akis.write_all(&ham).await?;
        akis.flush().await
    })
    .await
    .map_err(|_| ag::zaman_asimi(&i.adres))?;
    let beklenen = Instant::now();
    let mut o = Okuyucu { akis, tampon: BytesMut::with_capacity(8 * 1024), bitis };
    let (kafa, ilk_bayt) = match o.kafa(beklenen).await {
        Ok(k) => k,
        Err(e) => return Err(match yazildi { Err(y) => Kesinti::Ag(y), Ok(()) => e }.hata(&i.adres)),
    };
    let indirme = Instant::now();
    let g = o.govde(govde_turu(&i.yontem, &kafa), i.sinir).await;
    let indirme = indirme.elapsed();
    let kodlama = kafa.basliklar.iter().filter(|(a, _)| a == "content-encoding").map(|(_, d)| d.to_ascii_lowercase()).collect::<Vec<_>>().join(",");
    let ham_boyut = g.veri.len();
    let (govde, acarken_kesildi) = kodu_ac(&kodlama, g.veri, i.sinir);
    let ms = |d: Duration| (d.as_secs_f64() * 100_000.0).round() / 100.0;
    Ok(Yanit {
        durum: kafa.durum,
        basliklar: kafa.basliklar,
        govde,
        ham_boyut,
        kesildi: g.kesildi || acarken_kesildi,
        sureler: Sureler {
            dns: ms(bag.dns),
            baglanti: ms(bag.tcp),
            tls: ms(bag.tls),
            bekleme: ms(ilk_bayt),
            indirme: ms(indirme),
            toplam: ms(bas.elapsed()),
        },
    })
}

fn istek_yaz(i: &Istek) -> Sonuc<Vec<u8>> {
    let simge = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b));
    if !simge(&i.yontem) {
        return Err(Hata::yeni("istek", "HTTP yöntemi geçersiz."));
    }
    let mut yol = i.adres.path().to_string();
    if let Some(s) = i.adres.query() {
        yol = format!("{yol}?{s}");
    }
    let mut m = format!("{} {yol} HTTP/1.1\r\n", i.yontem);
    if !i.var("host") {
        m += &format!("Host: {}\r\n", ag::kisa(&i.adres));
    }
    for (ad, deger) in &i.basliklar {
        if !simge(ad) || deger.contains(['\r', '\n', '\0']) {
            return Err(Hata::yeni("istek", format!("Header geçersiz: {ad}")));
        }
        if !matches!(ad.to_ascii_lowercase().as_str(), "content-length" | "connection" | "transfer-encoding") {
            m += &format!("{ad}: {}\r\n", deger.trim());
        }
    }
    if !i.var("user-agent") {
        m += &format!("User-Agent: {KIMLIK}\r\n");
    }
    if !i.var("accept") {
        m += "Accept: */*\r\n";
    }
    if !i.govde.is_empty() || matches!(i.yontem.as_str(), "POST" | "PUT" | "PATCH") {
        m += &format!("Content-Length: {}\r\n", i.govde.len());
    }
    m += "Connection: close\r\n\r\n";
    let mut ham = m.into_bytes();
    ham.extend_from_slice(&i.govde);
    Ok(ham)
}

struct Kafa {
    durum: u16,
    basliklar: Vec<(String, String)>,
}

enum GovdeTuru {
    Yok,
    Uzunluk(usize),
    Parcali,
    KapanisaKadar,
}

fn govde_turu(yontem: &str, k: &Kafa) -> GovdeTuru {
    if yontem == "HEAD" || matches!(k.durum, 101 | 204 | 304) {
        return GovdeTuru::Yok;
    }
    let bul = |ad: &str| k.basliklar.iter().find(|(a, _)| a == ad).map(|(_, d)| d.trim());
    if bul("transfer-encoding").is_some_and(|d| d.to_ascii_lowercase().contains("chunked")) {
        return GovdeTuru::Parcali;
    }
    bul("content-length").and_then(|d| d.parse().ok()).map_or(GovdeTuru::KapanisaKadar, GovdeTuru::Uzunluk)
}

struct Govde {
    veri: Vec<u8>,
    kesildi: bool,
}

struct Okuyucu {
    akis: Box<dyn ag::Akis>,
    tampon: BytesMut,
    bitis: Instant,
}

impl Okuyucu {
    async fn oku(&mut self) -> Result<usize, Kesinti> {
        self.tampon.reserve(16 * 1024);
        match timeout_at(self.bitis, self.akis.read_buf(&mut self.tampon)).await {
            Err(_) => Err(Kesinti::Sure),
            Ok(Err(e)) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(0),
            Ok(Err(e)) => Err(Kesinti::Ag(e)),
            Ok(Ok(n)) => Ok(n),
        }
    }

    async fn kafa(&mut self, beklenen: Instant) -> Result<(Kafa, Duration), Kesinti> {
        let mut ilk_bayt = None;
        loop {
            if !self.tampon.is_empty() {
                let sure = *ilk_bayt.get_or_insert_with(|| beklenen.elapsed());
                if let Some((k, boy)) = kafa_ayir(&self.tampon)? {
                    let _ = self.tampon.split_to(boy);
                    if (100..200).contains(&k.durum) && k.durum != 101 {
                        continue;
                    }
                    return Ok((k, sure));
                }
                if self.tampon.len() > BASLIK_SINIRI {
                    return Err(Kesinti::Bozuk("Yanıt başlıkları 256 KB sınırını aştı."));
                }
            }
            if self.oku().await? == 0 {
                return Err(if self.tampon.is_empty() {
                    Kesinti::Ag(io::ErrorKind::UnexpectedEof.into())
                } else {
                    Kesinti::Bozuk("Sunucu geçerli bir HTTP yanıtı vermedi.")
                });
            }
        }
    }

    async fn govde(&mut self, tur: GovdeTuru, sinir: usize) -> Govde {
        let mut g = Govde { veri: vec![], kesildi: false };
        let _ = match tur {
            GovdeTuru::Yok => Ok(()),
            GovdeTuru::Uzunluk(n) => self.aktar(&mut g, n, sinir).await,
            GovdeTuru::KapanisaKadar => self.aktar(&mut g, usize::MAX, sinir).await,
            GovdeTuru::Parcali => self.parcalar(&mut g, sinir).await,
        };
        g
    }

    async fn aktar(&mut self, g: &mut Govde, mut kalan: usize, sinir: usize) -> Result<(), Kesinti> {
        while kalan > 0 {
            if self.tampon.is_empty() && self.oku().await? == 0 {
                return Ok(());
            }
            let n = kalan.min(self.tampon.len()).min(sinir.saturating_sub(g.veri.len()));
            if n == 0 {
                g.kesildi = true;
                return Ok(());
            }
            g.veri.extend_from_slice(&self.tampon.split_to(n));
            kalan -= n;
        }
        Ok(())
    }

    async fn parcalar(&mut self, g: &mut Govde, sinir: usize) -> Result<(), Kesinti> {
        loop {
            let satir = self.satir().await?;
            let uzunluk = usize::from_str_radix(satir.split(';').next().unwrap_or("").trim(), 16)
                .map_err(|_| Kesinti::Bozuk("Parçalı yanıt bozuk."))?;
            if uzunluk == 0 {
                while !self.satir().await?.is_empty() {}
                return Ok(());
            }
            self.aktar(g, uzunluk, sinir).await?;
            if g.kesildi {
                return Ok(());
            }
            self.satir().await?;
        }
    }

    async fn satir(&mut self) -> Result<String, Kesinti> {
        loop {
            if let Some(n) = self.tampon.iter().position(|b| *b == b'\n') {
                let s = self.tampon.split_to(n + 1);
                return Ok(String::from_utf8_lossy(&s).trim_end().to_string());
            }
            if self.tampon.len() > 64 * 1024 || self.oku().await? == 0 {
                return Err(Kesinti::Bozuk("Parçalı yanıt eksik."));
            }
        }
    }
}

fn kafa_ayir(veri: &[u8]) -> Result<Option<(Kafa, usize)>, Kesinti> {
    let mut yer = [httparse::EMPTY_HEADER; 256];
    let mut y = httparse::Response::new(&mut yer);
    let mut ayar = httparse::ParserConfig::default();
    ayar.allow_spaces_after_header_name_in_responses(true)
        .allow_multiple_spaces_in_response_status_delimiters(true)
        .ignore_invalid_headers_in_responses(true);
    let boy = match ayar.parse_response(&mut y, veri) {
        Ok(httparse::Status::Complete(n)) => n,
        Ok(httparse::Status::Partial) => return Ok(None),
        Err(_) => return Err(Kesinti::Bozuk("Sunucu HTTP yanıtı vermedi.")),
    };
    let yazi = |b: &[u8]| String::from_utf8(b.to_vec()).unwrap_or_else(|_| b.iter().map(|b| *b as char).collect());
    Ok(Some((
        Kafa {
            durum: y.code.unwrap_or(0),
            basliklar: y.headers.iter().map(|h| (h.name.to_ascii_lowercase(), yazi(h.value))).collect(),
        },
        boy,
    )))
}

fn kodu_ac(kodlama: &str, mut veri: Vec<u8>, sinir: usize) -> (Vec<u8>, bool) {
    let mut kesildi = false;
    for k in kodlama.split(',').map(str::trim).filter(|k| !k.is_empty() && *k != "identity").rev() {
        let mut acik = vec![];
        let ust = sinir as u64 + 1;
        let ok = match k {
            "gzip" | "x-gzip" => flate2::read::MultiGzDecoder::new(&veri[..]).take(ust).read_to_end(&mut acik).is_ok(),
            "deflate" if veri.first().is_some_and(|b| b & 0x0F == 8) => flate2::read::ZlibDecoder::new(&veri[..]).take(ust).read_to_end(&mut acik).is_ok(),
            "deflate" => flate2::read::DeflateDecoder::new(&veri[..]).take(ust).read_to_end(&mut acik).is_ok(),
            "br" => brotli::Decompressor::new(&veri[..], 8 * 1024).take(ust).read_to_end(&mut acik).is_ok(),
            _ => return (veri, kesildi),
        };
        if acik.len() > sinir {
            acik.truncate(sinir);
            kesildi = true;
        }
        if ok || !acik.is_empty() {
            veri = acik;
        }
    }
    (veri, kesildi)
}
