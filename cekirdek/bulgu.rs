//! Bütün modüllerin aynı biçimde verdiği sonuç: yazılım mühendisliği bulgusu.
//! v2: İki katmanlı güven (Kesin Hata vs İnceleme Radarı), dosya rolü ve Bağlamsal/Donanım bilgi bankası.

use crate::{baglam::DosyaRolu, bilgi_bankasi};
use serde::Serialize;

/// 10 yazılım mühendisliği denetim alanı
#[allow(dead_code)]
pub const ALANLAR: [&str; 10] = ["MEM", "ASY", "ALG", "STR", "CLD", "API", "ARC", "OBS", "PKG", "TST"];

/// Mühendislik etki puanından önem düzeyini üretir.
pub fn onem(puan: f64) -> &'static str {
    if puan >= 9.0 {
        "kritik"
    } else if puan >= 7.0 {
        "yuksek"
    } else if puan >= 4.0 {
        "orta"
    } else if puan > 0.0 {
        "dusuk"
    } else {
        "bilgi"
    }
}

/// Bir denetimin değişmeyen tanımı. Modüller kurallarını kendi klasörlerinde bu biçimde tanımlar.
pub struct Kural {
    pub ad: &'static str,
    pub baslik: &'static str,
    /// Mühendislik alanı: MEM, ASY, ALG, STR, CLD, API, ARC, OBS, PKG, TST
    pub alan: &'static str,
    /// Kaynak standart ya da rehber: MS-WAF, DOTNET-GC, NODE-BP, ALGO, SQLITE, 12-FACTOR, SRE, ARCH, BUILD
    pub standart: &'static str,
    /// Etki puanı (0.0 - 10.0)
    pub puan: f64,
    pub anlam: &'static str,
    pub cozum: &'static str,
}

/// Kısa yazım: `kural!(SABIT, "ad", "MEM", "DOTNET-GC", 7.8, "Başlık", "Ne anlama geliyor", "Nasıl düzelir");`
macro_rules! kural {
    ($id:ident, $ad:literal, $alan:literal, $standart:literal, $puan:expr, $baslik:literal, $anlam:literal, $cozum:literal) => {
        pub const $id: $crate::bulgu::Kural = $crate::bulgu::Kural {
            ad: $ad,
            baslik: $baslik,
            alan: $alan,
            standart: $standart,
            puan: $puan,
            anlam: $anlam,
            cozum: $cozum,
        };
    };
}

#[derive(Debug, Clone, Serialize)]
pub struct Bulgu {
    pub kural: String,
    pub baslik: String,
    pub onem: &'static str,
    pub puan: f64,
    /// "kesin" (deterministik hata) veya "inceleme" (bağlama bağlı inceleme radarı)
    pub guven: &'static str,
    /// Dosyanın mühendislik rolü: sunucu, onyuz, arac-betik, grafik-oyun, cekirdek, test, canli
    pub rol: &'static str,
    pub alan: String,
    pub standart: String,
    /// Dosya yolu, süreç adı ya da API adresi
    pub yer: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub satir: Option<usize>,
    pub kanit: String,
    pub anlam: String,
    pub cozum: String,
    /// Teknik İngilizce başlık (AI akıl yürütmesi için)
    pub en_baslik: &'static str,
    /// CPU / RAM / GC / OS altında ne oluyor?
    pub donanim: &'static str,
    /// Kısa kötü kod örneği
    pub ornek_kotu: &'static str,
    /// Kısa iyi kod örneği
    pub ornek_iyi: &'static str,
    /// Türkçe istisna notu: ne zaman gerçek bomba, ne zaman istisna?
    pub istisna_notu: &'static str,
    /// Teknik İngilizce AI Çürütme Kriteri (Anti-Sycophancy + Anti-Laziness)
    pub disprove_en: &'static str,
}

impl Kural {
    /// Kural kataloğundaki satırı
    pub fn tanim(&self, modul: &str) -> serde_json::Value {
        let kb = bilgi_bankasi::bilgi(self.ad);
        serde_json::json!({
            "ad": self.ad,
            "baslik": self.baslik,
            "en_baslik": kb.en_baslik,
            "alan": self.alan,
            "standart": self.standart,
            "onem": onem(self.puan),
            "puan": self.puan,
            "guven": kb.guven,
            "anlam": self.anlam,
            "cozum": self.cozum,
            "donanim": kb.donanim,
            "istisna_notu": kb.istisna_notu,
            "modul": modul,
        })
    }

    pub fn bulgu(&self, yer: impl Into<String>, kanit: impl Into<String>) -> Bulgu {
        let kb = bilgi_bankasi::bilgi(self.ad);
        Bulgu {
            kural: self.ad.into(),
            baslik: self.baslik.into(),
            onem: onem(self.puan),
            puan: self.puan,
            guven: kb.guven,
            rol: "cekirdek",
            alan: self.alan.into(),
            standart: self.standart.into(),
            yer: yer.into(),
            satir: None,
            kanit: kanit.into(),
            anlam: self.anlam.into(),
            cozum: self.cozum.into(),
            en_baslik: kb.en_baslik,
            donanim: kb.donanim,
            ornek_kotu: kb.ornek_kotu,
            ornek_iyi: kb.ornek_iyi,
            istisna_notu: kb.istisna_notu,
            disprove_en: kb.disprove_en,
        }
    }
}

impl Bulgu {
    pub fn satirda(mut self, n: usize) -> Self {
        self.satir = Some(n);
        self
    }

    pub fn rol_ile(mut self, r: DosyaRolu) -> Self {
        self.rol = r.kod();
        self
    }

    pub fn canli_rol(mut self) -> Self {
        self.rol = "canli";
        self
    }

    pub fn guvenle(mut self, g: &'static str) -> Self {
        self.guven = g;
        self
    }

    pub fn puanla(mut self, yeni_puan: f64) -> Self {
        self.puan = (yeni_puan * 10.0).round() / 10.0;
        self.onem = onem(self.puan);
        self
    }
}

/// Satırda ya da bir üst satırda `kalite:yoksay` / `code-workbench:yoksay` yorumu varsa kural bastırılır.
pub fn yoksayildi_mi(satirlar: &[&str], satir_1taban: usize, kural_adi: &str) -> bool {
    let bak = |s: &str| {
        let k = s.to_ascii_lowercase();
        if let Some(p) = k.find("kalite:yoksay").or_else(|| k.find("code-workbench:yoksay")) {
            let kalan = &k[p..];
            let ozet = kalan.split_once(':').map(|x| x.1).unwrap_or("");
            let parca: Vec<&str> = ozet.split(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_').filter(|x| !x.is_empty()).collect();
            if parca.len() <= 1 {
                return true;
            }
            return parca[1..].iter().any(|x| *x == kural_adi.to_ascii_lowercase());
        }
        false
    };
    if satir_1taban >= 1 && satirlar.get(satir_1taban - 1).is_some_and(|s| bak(s)) {
        return true;
    }
    if satir_1taban >= 2 && satirlar.get(satir_1taban - 2).is_some_and(|s| bak(s)) {
        return true;
    }
    false
}

/// Bayt konumundan 1-tabanlı satır numarasını döndürür.
pub fn satir_no(metin: &str, bayt: usize) -> usize {
    memchr::memchr_iter(b'\n', &metin.as_bytes()[..bayt.min(metin.len())]).count() + 1
}

/// Verilen satır numarasının kırpılmış metnini döndürür (kanıt gösterimi için).
pub fn satir_kaniti(satirlar: &[&str], satir_1taban: usize) -> String {
    satirlar
        .get(satir_1taban.saturating_sub(1))
        .map(|s| s.trim().chars().take(180).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn butun_moduller_ve_bilgi_bankasi_yuzde_yuz_tutarli() {
        let l: Vec<&Kural> = crate::moduller::kurallar().into_iter().flat_map(|(_, l)| l).collect();
        let mut adlar = std::collections::HashSet::new();
        for k in &l {
            assert!(adlar.insert(k.ad), "aynı kural adı iki kez: {}", k.ad);
            assert!(ALANLAR.contains(&k.alan), "geçersiz mühendislik alanı: {} ({})", k.alan, k.ad);
            assert!((0.0..=10.0).contains(&k.puan), "geçersiz etki puanı: {} ({})", k.puan, k.ad);
            assert!(!k.standart.is_empty(), "standart boş: {}", k.ad);
            assert!(bilgi_bankasi::tanimli_mi(k.ad), "bilgi_bankasi eksik kural: {}", k.ad);
            let kb = bilgi_bankasi::bilgi(k.ad);
            assert!(matches!(kb.guven, "kesin" | "inceleme"), "geçersiz güven: {}", k.ad);
            assert!(kb.en_baslik.len() > 10, "en_baslik eksik: {}", k.ad);
            assert!(kb.donanim.len() > 20, "donanim açıklaması eksik: {}", k.ad);
            assert!(kb.istisna_notu.len() > 15, "istisna_notu eksik: {}", k.ad);
            assert!(kb.disprove_en.len() > 20, "disprove_en eksik: {}", k.ad);
        }
        assert!(l.len() >= 66, "en az 66 mühendislik kuralı olmalı, şu an {}", l.len());
    }

    #[test]
    fn yoksay_yorumu_calisir() {
        let s = vec!["// kalite:yoksay", "let x = list.clone();", "var a = 1; // code-workbench:yoksay diger-kural"];
        assert!(yoksayildi_mi(&s, 2, "rust-dongu-klon"));
        assert!(yoksayildi_mi(&s, 3, "diger-kural"));
        assert!(!yoksayildi_mi(&s, 3, "baska-kural"));
    }
}
