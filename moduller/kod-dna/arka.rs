//! Kod DNA'm & Kişisel Stil Profili Çıkarıcı (Q2 Yankı Odası Korumalı).
//! Kullanıcının kendi referans projelerini (en çok 4) analiz eder:
//! 1) Okunabilirlik & Mimari DNA'yı çıkarır (katmanlar, isimlendirme, modern dil kalıpları, olay/servis/routing deseni, kütüphaneler)
//! 2) Referans projedeki mühendislik anti-pattern'lerini KARANTİNAYA ALIR (AI bunları ASLA klonlamaz; kullanıcıya gelişim notu olarak gösterilir)
//! 3) Token şişirmeyen (~380 token) kompakt Teknik İngilizce `STYLE-DNA.md` / `AGENTS.md` üretir.

use crate::{
    baglam,
    bulgu::Bulgu,
    dosya,
    hata::{Hata, Sonuc},
    maske::{self, Dil},
    modul::{Baglam, bilinmeyen, oku},
    moduller,
};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::LazyLock,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Deserialize)]
struct AnalizIstek {
    klasorler: Vec<String>,
}

#[derive(Deserialize)]
struct KaydetIstek {
    klasor: String,
    dosya_adi: String,
    icerik: String,
}

#[derive(Serialize, Default, Debug)]
pub struct KarantinaOge {
    pub kural: String,
    pub baslik: String,
    pub adet: usize,
    pub ornek_yer: String,
    pub neden_klonlanmaz: String,
}

#[derive(Serialize, Debug)]
pub struct StilDna {
    pub projeler: Vec<String>,
    pub taranan_dosya: usize,
    pub toplam_satir: usize,
    pub diller: BTreeMap<String, usize>,
    pub katmanlar: Vec<String>,
    pub mimari_tarz: String,
    pub dosya_son_ekleri: Vec<String>,
    pub dil_kaliplari: Vec<String>,
    pub isimlendirme: Vec<String>,
    pub kutuphaneler: Vec<String>,
    pub ort_dosya_satiri: usize,
    pub yorum_orani_yuzde: f64,
    pub tr_tanimlayici_orani_yuzde: f64,
    pub karantina: Vec<KarantinaOge>,
    pub agents_md: String,
    pub tahmini_token: usize,
}

pub async fn cagir(is: &str, veri: Value, b: Baglam) -> Sonuc {
    match is {
        "analiz" => {
            let i: AnalizIstek = oku(veri)?;
            b.arkada(move |b| Ok(json!(dna_cikar(&b, &i.klasorler)?))).await
        }
        "yaz" => {
            let i: KaydetIstek = oku(veri)?;
            b.arkada(move |_| {
                let kok = dosya::klasor_ac(&i.klasor)?;
                let ad = match i.dosya_adi.as_str() {
                    "STYLE-DNA.md" | "AGENTS.md" | "CLAUDE.md" => i.dosya_adi.as_str(),
                    _ => return Err(Hata::yeni("dosya", "Yalnızca STYLE-DNA.md, AGENTS.md veya CLAUDE.md yazılabilir.")),
                };
                let hedef = kok.join(ad);
                let gecici = kok.join(format!(".{ad}.tmp"));
                fs::write(&gecici, &i.icerik).map_err(|e| Hata::yeni("dosya", format!("Yazılamadı: {e}")))?;
                if hedef.exists() {
                    let _ = fs::remove_file(&hedef);
                }
                fs::rename(&gecici, &hedef).map_err(|e| Hata::yeni("dosya", format!("Taşınamadı: {e}")))?;
                Ok(json!({ "yol": hedef.display().to_string() }))
            })
            .await
        }
        "oneri_klasorler" => {
            b.arkada(|_| {
                let profil = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default();
                Ok(json!(onerilen_projeler(&profil)))
            })
            .await
        }
        _ => Err(bilinmeyen(is)),
    }
}

/// Projelerin sık durduğu yerlerdeki git depoları, en son değişen beşi. İki klasör derine bakar.
fn onerilen_projeler(profil: &Path) -> Vec<String> {
    let alt = |k: &Path| fs::read_dir(k).into_iter().flatten().filter_map(Result::ok).map(|x| x.path()).filter(|y| y.is_dir()).collect::<Vec<_>>();
    let mut l: Vec<(SystemTime, PathBuf)> = Vec::new();
    for yer in [r"source\repos", r"Documents\GitHub", "Projects", "Desktop", r"OneDrive\Desktop"] {
        for y in alt(&profil.join(yer)).into_iter().take(200) {
            let adaylar = if y.join(".git").is_dir() { vec![y] } else { alt(&y).into_iter().take(200).filter(|z| z.join(".git").is_dir()).collect() };
            l.extend(adaylar.into_iter().map(|z| (fs::metadata(&z).and_then(|m| m.modified()).unwrap_or(UNIX_EPOCH), z)));
        }
    }
    l.sort_by_key(|x| std::cmp::Reverse(x.0));
    l.into_iter().take(5).map(|x| x.1.display().to_string()).collect()
}

pub fn dna_cikar(b: &Baglam, klasorler: &[String]) -> Sonuc<StilDna> {
    if klasorler.is_empty() {
        return Err(Hata::yeni("klasor", "DNA çıkarmak için en az 1 referans proje klasörü seç."));
    }
    let mut projeler = Vec::new();
    let mut taranan_dosya = 0usize;
    let mut toplam_satir = 0usize;
    let mut yorum_satir = 0usize;
    let mut diller: BTreeMap<String, usize> = BTreeMap::new();
    let mut ust_klasorler: BTreeSet<String> = BTreeSet::new();
    let mut alt_klasorler: BTreeSet<String> = BTreeSet::new();
    let mut kutuphaneler: BTreeSet<String> = BTreeSet::new();
    let mut son_ek_say: BTreeMap<&'static str, usize> = BTreeMap::new();

    // Dil ve stil sayaçları
    let (mut cs_file_scoped_ns, mut cs_block_ns) = (0usize, 0usize);
    let (mut cs_primary_ctor, mut cs_private_set, mut cs_underscore_field) = (0usize, 0usize, 0usize);
    let (mut cs_event_action, mut cs_turkish_cap_iface, mut cs_i_prefix_iface) = (0usize, 0usize, 0usize);
    let (mut cs_winforms_custom_ui, mut cs_async_task) = (0usize, 0usize);
    let (mut js_esm, mut js_cjs, mut js_arrow) = (0usize, 0usize, 0usize);
    let (mut tr_ident, mut en_ident) = (0usize, 0usize);
    let (mut camel_say, mut snake_say) = (0usize, 0usize);
    let mut ornek_arayuzler: Vec<String> = Vec::new();

    // Q2 Trap 4: Anti-pattern karantina bulguları
    let mut ham_bulgular: Vec<Bulgu> = Vec::new();

    static R_CS_PRIMARY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bpublic\s+(?:sealed\s+)?(?:class|record)\s+[A-Z]\w*\s*\([^)\n]+\)").unwrap());
    static R_CS_IFACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\binterface\s+([\p{L}_][\p{L}\p{N}_]*)").unwrap());
    static R_CS_UNDERSCORE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bprivate\s+(?:readonly\s+)?[\w<>\[\]\?]+\s+_[a-z]\w*").unwrap());
    static R_CS_PKG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"PackageReference\s+Include="([^"]+)""#).unwrap());
    static R_IDENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(?:class|interface|enum|fn|function|const|let|var)\s+([\p{L}_][\p{L}\p{N}_]{2,})").unwrap());

    for ham_yol in klasorler.iter().take(4) {
        let kok = dosya::klasor_ac(ham_yol)?;
        let proje_adi = kok.file_name().and_then(|s| s.to_str()).unwrap_or(ham_yol).to_string();
        projeler.push(proje_adi);
        let (dosyalar, _) = dosya::gez(b, &kok, true, 6_000)?;

        for d in &dosyalar {
            if b.durdu() {
                return Err(Hata::iptal());
            }
            if dosya::test_mi(&d.goreli) || d.boy > 1_000_000 {
                continue;
            }
            let parcalar: Vec<&str> = d.goreli.split('/').collect();
            if parcalar.len() >= 2 {
                ust_klasorler.insert(parcalar[0].to_string());
                if parcalar.len() >= 3 {
                    alt_klasorler.insert(parcalar[1].to_string());
                }
            }

            let ad = parcalar.last().copied().unwrap_or("");
            // Paket / kütüphane tespiti
            if ad.ends_with(".csproj") {
                if let Some(m) = dosya::metin_oku(&d.yol) {
                    for cap in R_CS_PKG.captures_iter(&m) {
                        kutuphaneler.insert(cap[1].to_string());
                    }
                    if m.contains("UseWindowsForms>true") {
                        kutuphaneler.insert("WinForms (.NET)".into());
                    }
                    if m.contains("Microsoft.NET.Sdk.Web") {
                        kutuphaneler.insert("ASP.NET Core WebAPI".into());
                    }
                }
                continue;
            }
            if ad == "package.json" {
                if let Some(m) = dosya::metin_oku(&d.yol) {
                    if let Some(k) = crate::agac::json(&m) {
                        if let Some(deps) = k.al("dependencies") {
                            for (dep, _) in deps.nesne().iter().take(12) {
                                kutuphaneler.insert(dep.clone());
                            }
                        }
                    }
                }
                continue;
            }
            if ad == "Cargo.toml" {
                if let Some(m) = dosya::metin_oku(&d.yol) {
                    if let Some(k) = crate::agac::toml(&m) {
                        if let Some(deps) = k.al("dependencies") {
                            for (dep, _) in deps.nesne().iter().take(10) {
                                kutuphaneler.insert(dep.clone());
                            }
                        }
                    }
                }
                continue;
            }

            let Some(dil) = maske::dil(&d.goreli) else { continue };
            if matches!(dil, Dil::Ayar | Dil::Sql) {
                continue;
            }
            let Some(ham) = dosya::metin_oku(&d.yol) else { continue };
            if baglam::vendor_veya_uretilmis_mi(&d.goreli, &ham) {
                continue;
            }

            taranan_dosya += 1;
            let dil_adi = match dil {
                Dil::Cs => "C#/.NET",
                Dil::Js => "JS/TS",
                Dil::Rust => "Rust",
                Dil::Py => "Python",
                Dil::Html => "HTML",
                _ => "Diğer",
            };
            *diller.entry(dil_adi.into()).or_insert(0) += 1;

            // Dosya son ekleri / mimari roller
            let kok_ad = ad.rsplit_once('.').map_or(ad, |(x, _)| x);
            for (ek, etiket) in [
                ("DTO", "*DTO"),
                ("Dto", "*Dto"),
                ("Service", "*Service"),
                ("Routing", "*Routing / *Router"),
                ("Router", "*Routing / *Router"),
                ("View", "*View"),
                ("Controller", "*Controller"),
                ("Repository", "*Repository"),
                ("Helper", "*Helper"),
                ("Manager", "*Manager"),
                ("Panel", "*Panel / Custom UI"),
                ("Button", "*Panel / Custom UI"),
            ] {
                if kok_ad.ends_with(ek) {
                    *son_ek_say.entry(etiket).or_insert(0) += 1;
                }
            }

            for s in ham.lines() {
                let t = s.trim();
                if t.is_empty() {
                    continue;
                }
                toplam_satir += 1;
                if t.starts_with("//") || t.starts_with("/*") || t.starts_with('*') || t.starts_with('#') {
                    yorum_satir += 1;
                }
            }

            // Tanımlayıcı dili (Türkçe vs İngilizce) ve yazım tarzı
            for cap in R_IDENT.captures_iter(&ham) {
                let id = &cap[1];
                let tr_harf = id.chars().any(|c| "çğıöşüÇĞİÖŞÜ".contains(c));
                let tr_kok = ["Yapabilir", "Alinabilir", "Alınabilir", "Uye", "Kullanici", "Kayit", "Ayar", "Bulgu", "Tarama", "Ozet", "Kontrol", "Durum", "Veri", "Dosya", "Islem", "Hesap", "Yonetim"]
                    .iter()
                    .any(|k| id.contains(k));
                if tr_harf || tr_kok {
                    tr_ident += 1;
                } else {
                    en_ident += 1;
                }
                if id.contains('_') && id.chars().any(|c| c.is_ascii_lowercase()) {
                    snake_say += 1;
                } else if id.chars().skip(1).any(|c| c.is_ascii_uppercase()) {
                    camel_say += 1;
                }
            }

            if dil == Dil::Cs {
                if ham.lines().any(|s| {
                    let t = s.trim();
                    t.starts_with("namespace ") && t.ends_with(';')
                }) {
                    cs_file_scoped_ns += 1;
                } else if ham.contains("namespace ") {
                    cs_block_ns += 1;
                }
                if R_CS_PRIMARY.is_match(&ham) {
                    cs_primary_ctor += 1;
                }
                if ham.contains("private set;") || ham.contains("private set }") {
                    cs_private_set += 1;
                }
                if R_CS_UNDERSCORE.is_match(&ham) {
                    cs_underscore_field += 1;
                }
                if ham.contains("event Action<") || ham.contains("event Action ") {
                    cs_event_action += 1;
                }
                if ham.contains("async Task") {
                    cs_async_task += 1;
                }
                if ham.contains(": Panel") || ham.contains(": Button") || ham.contains(": Control") || ham.contains("DoubleBuffered = true") {
                    cs_winforms_custom_ui += 1;
                }
                for cap in R_CS_IFACE.captures_iter(&ham) {
                    let ad = &cap[1];
                    if ad.starts_with('I') && ad.chars().nth(1).is_some_and(|c| c.is_ascii_uppercase()) {
                        cs_i_prefix_iface += 1;
                    } else {
                        cs_turkish_cap_iface += 1;
                        if ornek_arayuzler.len() < 4 {
                            ornek_arayuzler.push(ad.to_string());
                        }
                    }
                }
            } else if dil == Dil::Js {
                if ham.contains("import ") || ham.contains("export ") {
                    js_esm += 1;
                }
                if ham.contains("require(") || ham.contains("module.exports") {
                    js_cjs += 1;
                }
                if ham.contains("=>") {
                    js_arrow += 1;
                }
            }

            // Q2 Trap 4: Referans projedeki mühendislik anti-pattern'lerini topla -> KARANTİNAYA AL!
            moduller::bellek_tarayici::dosya_tara(&d.goreli, dil, &ham, true, true, true, &mut ham_bulgular);
            moduller::async_algoritma::dosya_tara(&d.goreli, dil, &ham, true, true, &mut ham_bulgular);
            moduller::depolama_bulut::dosya_tara(&d.goreli, dil, &ham, false, false, true, true, true, &mut ham_bulgular);
        }
    }

    // Mimari tarz tespiti
    let tum_klasorler: BTreeSet<String> = ust_klasorler.union(&alt_klasorler).map(|s| s.to_ascii_lowercase()).collect();
    let onion_katman = ["core", "domain", "application", "infrastructure", "webapi", "presentation", "winform"]
        .iter()
        .filter(|k| tum_klasorler.contains(**k))
        .count();
    let mimari_tarz = if onion_katman >= 3 {
        "Clean / Onion Katmanlı Mimari (Core -> Application -> Infrastructure -> UI/WebAPI)".to_string()
    } else if tum_klasorler.contains("moduller") && tum_klasorler.contains("cekirdek") {
        "Modüler Çekirdek + Eklenti Mimarisi (cekirdek/ + moduller/)".to_string()
    } else if tum_klasorler.contains("services") && (tum_klasorler.contains("views") || tum_klasorler.contains("routing")) {
        "Router + View + Service Ayrışık Katman Mimarisi".to_string()
    } else {
        "Modüler Klasör Tabanlı Uygulama Mimarisi".to_string()
    };

    let katmanlar: Vec<String> = ust_klasorler.into_iter().take(12).collect();

    let mut dosya_son_ekleri: Vec<(usize, String)> = son_ek_say.into_iter().map(|(k, v)| (v, format!("{k} ({v})"))).collect();
    dosya_son_ekleri.sort_by(|a, b| b.0.cmp(&a.0));
    let dosya_son_ekleri: Vec<String> = dosya_son_ekleri.into_iter().take(8).map(|(_, s)| s).collect();

    // Dil kalıpları
    let mut dil_kaliplari = Vec::new();
    if cs_file_scoped_ns > 0 {
        dil_kaliplari.push(format!("C# file-scoped namespaces (`namespace X;`) — {cs_file_scoped_ns} dosya"));
    } else if cs_block_ns > 0 {
        dil_kaliplari.push(format!("C# block namespaces (`namespace X {{ ... }}`) — {cs_block_ns} dosya"));
    }
    if cs_primary_ctor > 0 {
        dil_kaliplari.push(format!("C# 12 Primary Constructors (`public class X(string a)`) — {cs_primary_ctor} sınıf"));
    }
    if cs_private_set > 0 {
        dil_kaliplari.push(format!("Kapsüllenmiş özellikler (`{{ get; private set; }}`) — {cs_private_set} dosya"));
    }
    if cs_event_action > 0 {
        dil_kaliplari.push(format!("Gevşek bağlı olay iletişimi (`public event Action<...>`) — {cs_event_action} dosya"));
    }
    if cs_winforms_custom_ui > 0 {
        dil_kaliplari.push(format!("Özel çizimli DoubleBuffered WinForms UI bileşenleri — {cs_winforms_custom_ui} bileşen"));
    }
    if cs_async_task > 0 {
        dil_kaliplari.push(format!("Asenkron `async Task` servis imzaları — {cs_async_task} dosya"));
    }
    if js_esm > js_cjs && js_esm > 0 {
        dil_kaliplari.push(format!("Modern ES Modules (`import`/`export`) — {js_esm} dosya"));
    } else if js_cjs > 0 {
        dil_kaliplari.push(format!("CommonJS (`require`/`module.exports`) — {js_cjs} dosya"));
    }
    if js_arrow > 0 {
        dil_kaliplari.push("Kısa ok fonksiyonları (`=>`) ve sade fonksiyonel bileşim".into());
    }

    // İsimlendirme kuralları
    let mut isimlendirme = Vec::new();
    if cs_underscore_field > 0 {
        isimlendirme.push(format!("Private alanlar `_camelCase` ön ekli (`_router`, `_borderRadius`) — {cs_underscore_field} dosya"));
    }
    if cs_turkish_cap_iface > 0 {
        let ornek = if ornek_arayuzler.is_empty() { String::new() } else { format!(" (ör. `{}`)", ornek_arayuzler.join("`, `")) };
        isimlendirme.push(format!("`I`-ön eksiz Türkçe yetenek (capability) arayüz adları{ornek}"));
    } else if cs_i_prefix_iface > 0 {
        isimlendirme.push("Standart `I`-ön ekli C# arayüz adları (`IService`)".into());
    }
    let toplam_id = (tr_ident + en_ident).max(1);
    let tr_oran = ((tr_ident as f64 / toplam_id as f64) * 1000.0).round() / 10.0;
    if tr_oran >= 12.0 && tr_oran <= 80.0 {
        isimlendirme.push(format!("Hibrit adlandırma: mimari katman/tip adları İngilizce (`DTO`, `Service`, `Routing`), iş/yetenek ve enum değerleri anlaşılır Türkçe (%{tr_oran:.0} TR)"));
    } else if tr_oran > 80.0 {
        isimlendirme.push(format!("Baskın Türkçe tanımlayıcılar (%{tr_oran:.0} TR) — doğal, okunaklı alan dili"));
    } else {
        isimlendirme.push("İngilizce tanımlayıcılar, açıklamalar/yorumlar Türkçe".into());
    }
    if snake_say > camel_say && snake_say > 5 {
        isimlendirme.push("Fonksiyon ve değişkenlerde `snake_case` tercihi".into());
    } else if camel_say > 0 {
        isimlendirme.push("Sınıflarda `PascalCase`, değişken/parametrelerde `camelCase` tercihi".into());
    }

    let ort_dosya_satiri = if taranan_dosya > 0 { toplam_satir / taranan_dosya } else { 0 };
    let yorum_orani = if toplam_satir > 0 { ((yorum_satir as f64 / toplam_satir as f64) * 1000.0).round() / 10.0 } else { 0.0 };

    // Q2 Trap 4: Karantina listesini oluştur (yüksek güvenli veya tekrarlı anti-pattern'ler ASLA klonlanmaz!)
    let mut k_map: BTreeMap<String, (String, usize, String, String)> = BTreeMap::new();
    for x in &ham_bulgular {
        if x.guven == "kesin" || x.puan >= 6.8 {
            let yer = x.satir.map_or_else(|| x.yer.clone(), |s| format!("{}:{s}", x.yer));
            let entry = k_map.entry(x.kural.clone()).or_insert_with(|| {
                (x.baslik.clone(), 0, yer, x.en_baslik.to_string())
            });
            entry.1 += 1;
        }
    }
    let mut karantina: Vec<KarantinaOge> = k_map
        .into_iter()
        .map(|(kural, (baslik, adet, ornek_yer, neden_klonlanmaz))| KarantinaOge {
            kural,
            baslik,
            adet,
            ornek_yer,
            neden_klonlanmaz,
        })
        .collect();
    karantina.sort_by(|a, b| b.adet.cmp(&a.adet));

    let kutuphaneler_vec: Vec<String> = kutuphaneler.into_iter().take(14).collect();

    // Kompakt (~350-450 token) Teknik İngilizce STYLE-DNA.md üret (token şişmesi YOK!)
    let agents_md = agents_md_uret(
        &projeler,
        &diller,
        &mimari_tarz,
        &katmanlar,
        &dosya_son_ekleri,
        &dil_kaliplari,
        &isimlendirme,
        &kutuphaneler_vec,
        ort_dosya_satiri,
        &karantina,
    );
    let tahmini_token = (agents_md.len() / 4).max(1);

    Ok(StilDna {
        projeler,
        taranan_dosya,
        toplam_satir,
        diller,
        katmanlar,
        mimari_tarz,
        dosya_son_ekleri,
        dil_kaliplari,
        isimlendirme,
        kutuphaneler: kutuphaneler_vec,
        ort_dosya_satiri,
        yorum_orani_yuzde: yorum_orani,
        tr_tanimlayici_orani_yuzde: tr_oran,
        karantina,
        agents_md,
        tahmini_token,
    })
}

#[allow(clippy::too_many_arguments)]
fn agents_md_uret(
    projeler: &[String],
    diller: &BTreeMap<String, usize>,
    mimari_tarz: &str,
    katmanlar: &[String],
    son_ekler: &[String],
    dil_kaliplari: &[String],
    isimlendirme: &[String],
    kutuphaneler: &[String],
    ort_satir: usize,
    karantina: &[KarantinaOge],
) -> String {
    let dil_ozet = diller.iter().map(|(k, v)| format!("{k} ({v})")).collect::<Vec<_>>().join(", ");
    let katman_ozet = katmanlar.join(", ");
    let son_ek_ozet = son_ekler.join(", ");
    let mut s = format!(
        "# Personal Code Style DNA (Generated by Code Workbench)\n\
         > Derived from reference project(s): `{}` | Keep code readable in the author's style WITHOUT cloning legacy anti-patterns.\n\n\
         ## 1. Architecture & File Structure (FOLLOW THIS)\n\
         - **Stack:** {}\n\
         - **Architecture:** {}\n\
         - **Top Folders / Layers:** {}\n\
         - **File Role Suffixes:** {}\n\
         - **Target File Granularity:** Keep files concise (~{}–{} LOC average), single-responsibility.\n\n\
         ## 2. Language Idioms & Naming (MATCH AUTHOR READABILITY)\n",
        projeler.join(", "),
        if dil_ozet.is_empty() { "-" } else { &dil_ozet },
        mimari_tarz,
        if katman_ozet.is_empty() { "-" } else { &katman_ozet },
        if son_ek_ozet.is_empty() { "-" } else { &son_ek_ozet },
        ort_satir.clamp(40, 120),
        (ort_satir * 2).clamp(120, 320),
    );
    for k in dil_kaliplari.iter().take(6) {
        s.push_str(&format!("- {k}\n"));
    }
    for n in isimlendirme.iter().take(5) {
        s.push_str(&format!("- {n}\n"));
    }
    if !kutuphaneler.is_empty() {
        s.push_str(&format!("- **Preferred Libraries:** {}\n", kutuphaneler.join(", ")));
    }
    s.push_str("\n## 3. Anti-Pattern Quarantine (DO NOT CLONE FROM REFERENCE REPO!)\n");
    if karantina.is_empty() {
        s.push_str("- No high-confidence engineering anti-patterns detected in reference repo. Still enforce proper resource disposal, timeouts, atomic storage, and bounded caches.\n");
    } else {
        for q in karantina.iter().take(8) {
            s.push_str(&format!("- **NEVER replicate `{}`** ({}x in ref, e.g. `{}`): {}\n", q.kural, q.adet, q.ornek_yer, q.neden_klonlanmaz));
        }
    }
    s.push_str("\n## 4. Contextual Verification Rule\n- Before applying any static warning, read intent & prove bounds/lifecycle. Never dismiss real bugs with vague guesses; never over-engineer bounded constants or process-lifetime singletons.\n");
    s
}

#[cfg(test)]
mod testler {
    use super::*;
    use crate::modul::Cekirdek;
    use std::sync::Arc;

    #[test]
    fn yalniz_git_depolari_onerilir() {
        let k = dosya::deneme_klasoru(&[
            ("source/repos/bir/.git/HEAD", "x"),
            ("source/repos/grup/iki/.git/HEAD", "x"),
            ("source/repos/depo-degil/a.txt", "x"),
            ("Projects/cok/derin/uc/.git/HEAD", "x"),
        ]);
        let mut l: Vec<String> = onerilen_projeler(&k).iter().map(|y| Path::new(y).file_name().unwrap().to_string_lossy().into_owned()).collect();
        l.sort();
        assert_eq!(l, ["bir", "iki"]);
        let _ = fs::remove_dir_all(k);
    }

    #[test]
    fn katmanli_projeden_dna_cikarir_ve_anti_pattern_karantinaya_alir() {
        let k = dosya::deneme_klasoru(&[
            ("Core/Domain/User.cs", "namespace Core;\npublic class User(string name) { public string Name { get; private set; } = name; }\n"),
            ("Application/DTO/UserDTO.cs", "namespace Application;\npublic class UserDTO(string name) { public string Name { get; private set; } = name; }\n"),
            ("Infrastructure/Db.cs", "namespace Infrastructure;\npublic class Db {}\n"),
            ("WinForm/Interfaces/Auth/LoginYapabilir.cs", "namespace WinForm;\npublic interface LoginYapabilir { Task Login(); }\n"),
            ("WinForm/Services/BaseService.cs", "namespace WinForm;\npublic abstract class BaseService { public HttpClient HttpClient { get; set; } = new(); }\n"),
        ]);
        let veri = std::env::temp_dir().join("code-workbench-dna-test");
        let c = Arc::new(Cekirdek::kur(&veri).unwrap());
        let b = Baglam::sessiz(c);
        let dna = dna_cikar(&b, &[k.display().to_string()]).unwrap();
        assert!(dna.mimari_tarz.contains("Clean / Onion"));
        assert!(dna.dil_kaliplari.iter().any(|x| x.contains("Primary Constructors")));
        assert!(dna.isimlendirme.iter().any(|x| x.contains("LoginYapabilir")));
        // Q2 Trap 4: BaseService içindeki per-instance HttpClient karantinaya alınmış olmalı!
        assert!(dna.karantina.iter().any(|q| q.kural == "mem-cs-httpclient-new"), "{:?}", dna.karantina);
        assert!(dna.tahmini_token < 900, "AGENTS.md kompakt olmalı: {} token", dna.tahmini_token);
        let _ = fs::remove_dir_all(k);
    }
}
