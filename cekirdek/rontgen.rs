//! Mimari Röntgen (Architectural X-Ray) ve KLOC-Normalizeli İki Katmanlı Sağlık Puanlama Motoru.
//! Amaç: Sadece tekil uyarı listesi değil, AI'nın ve geliştiricinin hiçbir örüntünün bilmediği
//! büyük mimari sorunları da görebilmesi için projenin 1 sayfalık yapısal haritasını çıkarmak.

use crate::{
    baglam::{self, ProjeBellek},
    bulgu::ALANLAR,
    dosya,
    hata::Sonuc,
    maske::{self, Dil},
    modul::Baglam,
};
use serde::Serialize;
use serde_json::Value;
use std::{collections::BTreeMap, path::Path};

#[derive(Debug, Clone, Serialize)]
pub struct SicakNokta {
    pub dosya: String,
    pub satir: usize,
    pub rol: &'static str,
    pub sinirlar: Vec<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MimariRontgen {
    pub taranan_dosya: usize,
    pub toplam_satir: usize,
    pub atlanan_vendor: usize,
    pub atlanan_test: usize,
    pub diller: BTreeMap<String, usize>,
    pub roller: BTreeMap<String, usize>,
    pub sicak_noktalar: Vec<SicakNokta>,
    pub db_dosyalari: Vec<String>,
    pub disk_yazma_dosyalari: Vec<String>,
    pub ag_dosyalari: Vec<String>,
    pub arka_plan_dosyalari: Vec<String>,
    pub kayitli_karar_sayisi: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct SaglikOzet {
    pub puan: u32,
    pub kesin_sayisi: usize,
    pub inceleme_sayisi: usize,
    pub kloc: f64,
    pub alan_puanlari: BTreeMap<String, u32>,
}

fn dil_etiketi(d: Dil) -> &'static str {
    match d {
        Dil::Js => "JS/TS",
        Dil::Cs => "C#/.NET",
        Dil::Rust => "Rust",
        Dil::Py => "Python",
        Dil::Go => "Go",
        Dil::Java => "Java/JVM",
        Dil::C => "C/C++",
        Dil::Php => "PHP",
        Dil::Ruby => "Ruby",
        Dil::Html => "HTML/Template",
        Dil::Sql => "SQL",
        Dil::Kabuk | Dil::PowerShell => "Shell",
        Dil::Ayar => "Config",
    }
}

/// Projenin 1 sayfalık Mimari Röntgenini çıkarır: sıcak dosyalar, rol dağılımı, I/O ve durum sınırları.
pub fn rontgen_cikar(b: &Baglam, kok: &Path, gitignore: bool) -> Sonuc<MimariRontgen> {
    let bellek = ProjeBellek::yukle(kok);
    let (dosyalar, _) = dosya::gez(b, kok, gitignore, 15_000)?;
    let mut r = MimariRontgen {
        taranan_dosya: 0,
        toplam_satir: 0,
        atlanan_vendor: 0,
        atlanan_test: 0,
        diller: BTreeMap::new(),
        roller: BTreeMap::new(),
        sicak_noktalar: Vec::new(),
        db_dosyalari: Vec::new(),
        disk_yazma_dosyalari: Vec::new(),
        ag_dosyalari: Vec::new(),
        arka_plan_dosyalari: Vec::new(),
        kayitli_karar_sayisi: bellek.kararlar.len(),
    };

    let mut adaylar: Vec<(usize, SicakNokta)> = Vec::new();

    for d in &dosyalar {
        if b.durdu() {
            return Err(crate::hata::Hata::iptal());
        }
        if bellek.dosya_atlandi_mi(&d.goreli) {
            continue;
        }
        if dosya::test_mi(&d.goreli) {
            r.atlanan_test += 1;
            continue;
        }
        let Some(dil) = maske::dil(&d.goreli) else { continue };
        if matches!(dil, Dil::Ayar | Dil::Sql) || d.boy > 1_500_000 {
            continue;
        }
        let Some(ham) = dosya::metin_oku(&d.yol) else { continue };
        if baglam::vendor_veya_uretilmis_mi(&d.goreli, &ham) {
            r.atlanan_vendor += 1;
            continue;
        }

        let rol = baglam::dosya_rolu(&d.goreli, dil, &ham);
        let satir = ham.lines().filter(|s| !s.trim().is_empty()).count();
        r.taranan_dosya += 1;
        r.toplam_satir += satir;
        *r.diller.entry(dil_etiketi(dil).into()).or_insert(0) += 1;
        *r.roller.entry(rol.kod().into()).or_insert(0) += 1;

        let mut sinirlar = Vec::new();
        let k = ham.to_ascii_lowercase();
        let db_var = k.contains("sqlite") || k.contains("select ") || k.contains("insert into") || k.contains("dbcontext") || k.contains("prisma") || k.contains("mongoose") || k.contains("npgsql");
        let disk_var = ham.contains("writeFile") || ham.contains("File.Write") || ham.contains("fs::write") || ham.contains("FileStream") || ham.contains("json.dump");
        let ag_var = ham.contains("fetch(") || ham.contains("HttpClient") || ham.contains("WebSocket") || ham.contains("reqwest") || ham.contains("axios.") || ham.contains("requests.");
        let arka_var = ham.contains("setInterval(") || ham.contains("tokio::spawn") || ham.contains("thread::spawn") || ham.contains("Task.Run") || ham.contains("BackgroundService") || ham.contains("new Worker");

        if db_var {
            sinirlar.push("DB");
            if r.db_dosyalari.len() < 16 {
                r.db_dosyalari.push(d.goreli.clone());
            }
        }
        if disk_var {
            sinirlar.push("DISK");
            if r.disk_yazma_dosyalari.len() < 16 {
                r.disk_yazma_dosyalari.push(d.goreli.clone());
            }
        }
        if ag_var {
            sinirlar.push("NET");
            if r.ag_dosyalari.len() < 16 {
                r.ag_dosyalari.push(d.goreli.clone());
            }
        }
        if arka_var {
            sinirlar.push("BG/TIMER");
            if r.arka_plan_dosyalari.len() < 16 {
                r.arka_plan_dosyalari.push(d.goreli.clone());
            }
        }

        // Karmaşıklık + I/O yoğunluk ağırlığı (sıcak dosya sıralaması)
        let agirlik = satir + sinirlar.len() * 80;
        adaylar.push((
            agirlik,
            SicakNokta {
                dosya: d.goreli.clone(),
                satir,
                rol: rol.kod(),
                sinirlar,
            },
        ));
    }

    adaylar.sort_by(|a, b| b.0.cmp(&a.0));
    r.sicak_noktalar = adaylar.into_iter().take(8).map(|(_, s)| s).collect();
    Ok(r)
}

/// KLOC-normalizeli, iki katmanlı (Kesin Hata 1.0x vs İnceleme Radarı 0.22x) gerçekçi Sağlık Puanı.
/// 20.000 satırlık gerçek bir projeyi 18 bulguda anında 0/100'e düşüren doğrusal cezayı çözer.
pub fn saglik_hesapla(bulgular: &[Value], toplam_satir: usize) -> SaglikOzet {
    let kloc = ((toplam_satir.max(250) as f64) / 1000.0 * 10.0).round() / 10.0;
    let olcek = kloc.max(1.0).sqrt();

    let agirlik = |b: &Value| -> f64 {
        let taban = match b["onem"].as_str() {
            Some("kritik") => 14.0,
            Some("yuksek") => 6.0,
            Some("orta") => 2.2,
            Some("dusuk") => 0.7,
            _ => 0.0,
        };
        let guven_carpani = match b["guven"].as_str() {
            Some("inceleme") => 0.22,
            _ => 1.0,
        };
        taban * guven_carpani
    };

    let mut toplam_ceza = 0.0f64;
    let mut kesin_sayisi = 0usize;
    let mut inceleme_sayisi = 0usize;
    let mut alan_ceza: BTreeMap<&str, f64> = ALANLAR.iter().map(|a| (*a, 0.0)).collect();

    for b in bulgular {
        if b["guven"].as_str() == Some("inceleme") {
            inceleme_sayisi += 1;
        } else {
            kesin_sayisi += 1;
        }
        let c = agirlik(b);
        toplam_ceza += c;
        if let Some(alan) = b["alan"].as_str() {
            if let Some(slot) = alan_ceza.get_mut(alan) {
                *slot += c;
            }
        }
    }

    // Düzgün asimptotik eğri: 100 * exp(-yogunluk / 42) — asla yapay 0'a kilitlenmez, iyileştirmeler hemen yansır!
    let yogunluk = toplam_ceza / olcek;
    let puan = if toplam_ceza == 0.0 {
        100
    } else {
        (100.0 * (-yogunluk / 42.0).exp()).round().clamp(5.0, 99.0) as u32
    };

    let mut alan_puanlari = BTreeMap::new();
    for (alan, c) in alan_ceza {
        let ap = if c == 0.0 {
            100
        } else {
            (100.0 * (-(c / olcek) / 18.0).exp()).round().clamp(10.0, 99.0) as u32
        };
        alan_puanlari.insert(alan.to_string(), ap);
    }

    SaglikOzet {
        puan,
        kesin_sayisi,
        inceleme_sayisi,
        kloc,
        alan_puanlari,
    }
}

/// Mimari Röntgen'i AI'ya verilecek kompakt Teknik İngilizce Markdown bloğuna çevirir.
pub fn rontgen_md_en(r: &MimariRontgen) -> String {
    let diller = r.diller.iter().map(|(k, v)| format!("{k}({v})")).collect::<Vec<_>>().join(", ");
    let roller = r.roller.iter().map(|(k, v)| format!("{k}:{v}")).collect::<Vec<_>>().join(", ");
    let mut s = format!(
        "## Architectural X-Ray (Structural Map)\n\
         - **Scope:** {} first-party source files (~{:.1} KLOC) | Skipped: {} vendor/minified, {} test files | Project memory decisions: {}\n\
         - **Languages:** {}\n\
         - **File Roles:** {}\n",
        r.taranan_dosya,
        r.toplam_satir as f64 / 1000.0,
        r.atlanan_vendor,
        r.atlanan_test,
        r.kayitli_karar_sayisi,
        if diller.is_empty() { "-" } else { &diller },
        if roller.is_empty() { "-" } else { &roller },
    );
    if !r.sicak_noktalar.is_empty() {
        s.push_str("- **Top Complexity / I/O Hotspots (inspect for architectural flaws beyond static rules):**\n");
        for h in &r.sicak_noktalar {
            let sinir = if h.sinirlar.is_empty() { String::new() } else { format!(" [{}]", h.sinirlar.join(", ")) };
            s.push_str(&format!("  - `{}` ({} LOC, role=`{}`){sinir}\n", h.dosya, h.satir, h.rol));
        }
    }
    let ekle_liste = |out: &mut String, ad: &str, l: &[String]| {
        if !l.is_empty() {
            let kisa = l.iter().take(10).map(|x| format!("`{x}`")).collect::<Vec<_>>().join(", ");
            out.push_str(&format!("- **{ad} ({}):** {kisa}\n", l.len()));
        }
    };
    ekle_liste(&mut s, "Database / SQL Boundaries", &r.db_dosyalari);
    ekle_liste(&mut s, "Disk Write Boundaries", &r.disk_yazma_dosyalari);
    ekle_liste(&mut s, "External Network / WS Boundaries", &r.ag_dosyalari);
    ekle_liste(&mut s, "Background Timers / Threads", &r.arka_plan_dosyalari);
    s.push('\n');
    s
}

#[cfg(test)]
mod testler {
    use super::*;
    use serde_json::json;

    #[test]
    fn kloc_normalizeli_saglik_puani_gercekcidir() {
        // Büyük projede 20 inceleme uyarısı projeyi 0/100'e düşürmemeli!
        let incelemeler: Vec<Value> = (0..20)
            .map(|_| json!({ "onem": "orta", "guven": "inceleme", "alan": "ALG" }))
            .collect();
        let o = saglik_hesapla(&incelemeler, 15_000);
        assert!(o.puan >= 75, "20 inceleme büyük projede >=75 olmalı, çıktı={}", o.puan);
        assert_eq!(o.kesin_sayisi, 0);
        assert_eq!(o.inceleme_sayisi, 20);

        // Küçük sunucuda 4 kesin kritik deadlock gerçekten düşük puan almalı
        let kritikler: Vec<Value> = (0..4)
            .map(|_| json!({ "onem": "kritik", "guven": "kesin", "alan": "ASY" }))
            .collect();
        let o2 = saglik_hesapla(&kritikler, 500);
        assert!(o2.puan <= 35, "4 kritik küçük projede <=35 olmalı, çıktı={}", o2.puan);
    }
}
