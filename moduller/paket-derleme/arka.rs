//! Paket, Bağımlılık Şişkinliği ve Derleme Hijyeni Tarayıcısı (Node, Rust, .NET, Python).

use crate::{
    agac,
    baglam::ProjeBellek,
    bulgu::{Bulgu, Kural},
    dosya,
    hata::Sonuc,
    modul::{Baglam, bilinmeyen, oku},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashSet, path::Path, time::Instant};

kural!(PKG_NO_LOCKFILE, "pkg-no-lockfile", "PKG", "BUILD", 7.2,
    "Bağımlılık kilit dosyası (lockfile) eksik",
    "`package-lock.json`, `pnpm-lock.yaml`, `yarn.lock`, `Cargo.lock` veya `uv.lock` olmadan her kurulum farklı alt sürüm indirir; 'bende çalışıyordu' hatalarına ve beklenmeyen paket şişmesine yol açar.",
    "Paket yöneticisinin kilit dosyasını üret ve depoya (git) dahil et.");

kural!(PKG_UNPINNED_VERSION, "pkg-unpinned-version", "PKG", "BUILD", 6.4,
    "Sabitlenmemiş bağımlılık sürümü (`*` veya `latest`)",
    "Sürümü `*` ya da `latest` bırakmak sonraki derlemede kırıcı (breaking) ana sürüm indirip uygulamayı ansızın bozar.",
    "Bağımlılığı belirli bir semantik sürüm aralığına (`^1.2.3` veya tam sürüme) sabitle.");

kural!(PKG_HEAVY_LEGACY, "pkg-heavy-legacy-lib", "PKG", "BUILD", 5.4,
    "Ağır veya bakımı bitmiş kütüphane (`moment`, tam `lodash`, `request`, `underscore`)",
    "`moment` (~300 KB, tree-shake edilemez ve bakımı durdu), tam `lodash` veya kaldırılmış `request` paketleri hem açılış süresini hem paket boyutunu şişirir.",
    "`moment` yerine `Intl.DateTimeFormat`/`dayjs`/`date-fns`, tam `lodash` yerine yerel JS/ESM tekil fonksiyonlar, `request` yerine yerleşik `fetch` kullan.");

kural!(PKG_DUPLICATE_HTTP, "pkg-duplicate-http-clients", "PKG", "BUILD", 4.6,
    "Aynı projede birden çok HTTP istemci kütüphanesi birlikte kurulu",
    "`axios`, `node-fetch`, `got`, `superagent` gibi aynı işi yapan birden çok kütüphane hem bağımlılık ağacını hem bellek ayak izini büyütür.",
    "Projede tek bir HTTP istemcisi (Node 18+ yerleşik `fetch` veya tek seçilmiş istemci) üzerinde standartlaş.");

kural!(PKG_LARGE_ASSET, "pkg-large-tracked-file", "PKG", "BUILD", 5.8,
    "Depoda büyük ikili / veri dosyası (> 5 MB)",
    "5 MB'tan büyük ikili, arşiv, veritabanı veya medya dosyaları git geçmişini ve derleme/paket boyutunu kalıcı olarak şişirir.",
    "Büyük dosyaları `.gitignore`'a al, bulut depolamaya (R2/S3) veya Git LFS'e taşı.");

kural!(PKG_GITIGNORE_MISSING, "pkg-gitignore-gaps", "PKG", "BUILD", 5.2,
    "`.gitignore` dosyası eksik veya derleme çıktı klasörlerini içermiyor",
    "`node_modules/`, `target/`, `bin/`, `obj/`, `.venv/` gibi klasörler dışlanmazsa depo şişer ve araç taramaları yavaşlar.",
    "Proje köküne teknoloji yığınına uygun eksiksiz bir `.gitignore` dosyası ekle.");

kural!(PKG_CARGO_RELEASE_OPT, "pkg-cargo-release-profile", "PKG", "BUILD", 4.2,
    "Rust `Cargo.toml` release profilinde `lto` / `strip` optimizasyonu tanımlı değil",
    "Varsayılan Cargo release derlemesi sembol tablolarını ve bağlantı zamanı optimizasyonunu (LTO) açmaz; üretilen `.exe` gereksiz yere büyük ve daha yavaş kalır.",
    "`[profile.release]` altına `lto = \"thin\"` ve `strip = true` ekleyerek boyutu %30–60 küçült.");

kural!(PKG_NODE_ENGINES, "pkg-node-engines-missing", "PKG", "BUILD", 3.6,
    "`package.json` içinde `engines.node` sürüm sınırı tanımlı değil",
    "Beklenen Node.js sürümü belirtilmediğinde ekip veya CI farklı çalışma zamanıyla açılıp beklenmeyen API uyumsuzlukları yaşayabilir.",
    "`package.json` içine `\"engines\": { \"node\": \">=20\" }` ekle.");

pub fn kurallar() -> Vec<&'static Kural> {
    vec![
        &PKG_NO_LOCKFILE, &PKG_UNPINNED_VERSION, &PKG_HEAVY_LEGACY, &PKG_DUPLICATE_HTTP,
        &PKG_LARGE_ASSET, &PKG_GITIGNORE_MISSING, &PKG_CARGO_RELEASE_OPT, &PKG_NODE_ENGINES,
    ]
}

#[derive(Deserialize)]
struct TaramaIstek {
    klasor: String,
    #[serde(default)]
    bolumler: Vec<String>,
    #[serde(default)]
    #[allow(dead_code)]
    testler: bool,
    #[serde(default = "varsayilan_evet")]
    gitignore: bool,
}
fn varsayilan_evet() -> bool { true }

pub async fn cagir(is: &str, veri: Value, b: Baglam) -> Sonuc {
    match is {
        "tara" => {
            let i: TaramaIstek = oku(veri)?;
            b.arkada(move |b| tara(&b, i)).await
        }
        "goster" => {
            let y: dosya::Yer = oku(veri)?;
            b.arkada(move |_| dosya::goster(y)).await
        }
        _ => Err(bilinmeyen(is)),
    }
}

fn tara(b: &Baglam, i: TaramaIstek) -> Sonuc {
    let bas = Instant::now();
    let kok = dosya::klasor_ac(&i.klasor)?;
    let bellek = ProjeBellek::yukle(&kok);
    let (dosyalar, kesildi) = dosya::gez(b, &kok, i.gitignore, 15_000)?;
    let aktif = |ad: &str| i.bolumler.is_empty() || i.bolumler.iter().any(|x| x == ad);
    let (b_paket, b_derleme, b_boyut) = (aktif("paket"), aktif("derleme"), aktif("boyut"));

    let mut bulgular: Vec<Bulgu> = Vec::new();
    let mut taranan = 0usize;
    let mevcut: HashSet<String> = dosyalar.iter().map(|d| d.goreli.clone()).collect();
    let mut diller = HashSet::new();

    for d in &dosyalar {
        if b.durdu() {
            return Err(crate::hata::Hata::iptal());
        }
        let ad = d.goreli.rsplit('/').next().unwrap_or("");
        if b_boyut && d.boy > 5 * 1024 * 1024 {
            bulgular.push(PKG_LARGE_ASSET.bulgu(
                &d.goreli,
                format!("{:.1} MB (önerilen sınır: 5 MB)", d.boy as f64 / 1_048_576.0),
            ));
        }

        if ad == "package.json" {
            diller.insert("node");
            taranan += 1;
            if let Some(ham) = dosya::metin_oku(&d.yol) {
                if b_paket {
                    package_json_denetle(&d.goreli, &ham, &mevcut, &mut bulgular);
                }
            }
        } else if ad == "Cargo.toml" {
            diller.insert("rust");
            taranan += 1;
            if let Some(ham) = dosya::metin_oku(&d.yol) {
                cargo_toml_denetle(&d.goreli, &ham, &mevcut, b_paket, b_derleme, &mut bulgular);
            }
        } else if ad.ends_with(".csproj") {
            diller.insert("dotnet");
            taranan += 1;
        } else if ad == "requirements.txt" || ad == "pyproject.toml" {
            diller.insert("py");
            taranan += 1;
            if b_paket && ad == "requirements.txt" {
                if let Some(ham) = dosya::metin_oku(&d.yol) {
                    for (idx, satir) in ham.lines().enumerate() {
                        let s = satir.trim();
                        if !s.is_empty() && !s.starts_with('#') && !s.starts_with('-') && !s.contains("==") && !s.contains(">=") && !s.contains("~=") {
                            bulgular.push(PKG_UNPINNED_VERSION.bulgu(&d.goreli, s).satirda(idx + 1));
                        }
                    }
                }
            }
        }
    }

    if b_derleme && !diller.is_empty() {
        let gi_yol = kok.join(".gitignore");
        let gi = dosya::metin_oku(&gi_yol).unwrap_or_default();
        let mut eksik = Vec::new();
        if diller.contains("node") && !gi.contains("node_modules") { eksik.push("node_modules"); }
        if diller.contains("rust") && !gi.contains("target") { eksik.push("target/"); }
        if diller.contains("dotnet") && (!gi.contains("bin") || !gi.contains("obj")) { eksik.push("bin/ & obj/"); }
        if diller.contains("py") && !gi.contains(".venv") && !gi.contains("__pycache__") { eksik.push(".venv / __pycache__"); }
        if !eksik.is_empty() {
            bulgular.push(PKG_GITIGNORE_MISSING.bulgu(".gitignore", format!("Eksik dışlamalar: {}", eksik.join(", "))).satirda(1));
        }
    }

    let onceki = bulgular.len();
    bulgular.retain(|x| !bellek.dosya_atlandi_mi(&x.yer) && !bellek.kural_susturuldu_mu(&x.kural, &x.yer, x.satir));
    let karar_atlanan = onceki - bulgular.len();

    bulgular.sort_by(|a, b| b.puan.total_cmp(&a.puan).then_with(|| a.yer.cmp(&b.yer)));
    Ok(json!({
        "bulgular": bulgular,
        "taranan": taranan.max(dosyalar.len().min(1)),
        "toplam_satir": 0,
        "atlanan_test": 0,
        "atlanan_vendor": 0,
        "karar_atlanan": karar_atlanan,
        "buyuk": 0,
        "kesildi": kesildi,
        "sure": bas.elapsed().as_millis(),
    }))
}

fn package_json_denetle(yol: &str, ham: &str, mevcut: &HashSet<String>, cikis: &mut Vec<Bulgu>) {
    let Some(kok) = agac::json(ham) else { return };
    let dizin = Path::new(yol).parent().map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
    let ekli = |ad: &str| if dizin.is_empty() { ad.to_string() } else { format!("{dizin}/{ad}") };
    let kilit_var = ["package-lock.json", "pnpm-lock.yaml", "yarn.lock", "bun.lockb", "bun.lock"]
        .iter()
        .any(|k| mevcut.contains(&ekli(k)) || mevcut.contains(*k));

    let deps = kok.al("dependencies").map(|d| d.nesne()).unwrap_or(&[]);
    let dev_deps = kok.al("devDependencies").map(|d| d.nesne()).unwrap_or(&[]);
    if (!deps.is_empty() || !dev_deps.is_empty()) && !kilit_var {
        cikis.push(PKG_NO_LOCKFILE.bulgu(yol, "package-lock.json / pnpm-lock.yaml / yarn.lock bulunamadı").satirda(1));
    }
    if kok.yol(&["engines", "node"]).is_none() && !deps.is_empty() {
        cikis.push(PKG_NODE_ENGINES.bulgu(yol, "engines.node alanı tanımlı değil").satirda(1));
    }

    let agir = ["moment", "lodash", "request", "underscore", "left-pad", "bluebird"];
    let mut http_istemciler = Vec::new();
    for (ad, dugum) in deps.iter().chain(dev_deps.iter()) {
        let v = dugum.metin().trim();
        if matches!(v, "*" | "latest" | "next" | "") {
            cikis.push(PKG_UNPINNED_VERSION.bulgu(yol, format!("\"{ad}\": \"{v}\"")).satirda(dugum.satir));
        }
        if agir.contains(&ad.as_str()) {
            cikis.push(PKG_HEAVY_LEGACY.bulgu(yol, format!("\"{ad}\": \"{v}\"")).satirda(dugum.satir));
        }
        if matches!(ad.as_str(), "axios" | "node-fetch" | "got" | "superagent" | "undici" | "ky" | "request") {
            http_istemciler.push((ad.as_str(), dugum.satir));
        }
    }
    if http_istemciler.len() >= 2 {
        let adlar = http_istemciler.iter().map(|(a, _)| *a).collect::<Vec<_>>().join(", ");
        cikis.push(PKG_DUPLICATE_HTTP.bulgu(yol, format!("Aynı projede: {adlar}")).satirda(http_istemciler[0].1));
    }
}

fn cargo_toml_denetle(yol: &str, ham: &str, mevcut: &HashSet<String>, b_paket: bool, b_derleme: bool, cikis: &mut Vec<Bulgu>) {
    let Some(kok) = agac::toml(ham) else { return };
    if b_paket {
        let dizin = Path::new(yol).parent().map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
        let lock = if dizin.is_empty() { "Cargo.lock".to_string() } else { format!("{dizin}/Cargo.lock") };
        if kok.al("package").is_some() && !mevcut.contains(&lock) && !mevcut.contains("Cargo.lock") {
            cikis.push(PKG_NO_LOCKFILE.bulgu(yol, "Cargo.lock bulunamadı").satirda(1));
        }
        if let Some(deps) = kok.al("dependencies") {
            for (ad, d) in deps.nesne() {
                if d.metin() == "*" || d.yazi(&["version"]) == "*" {
                    cikis.push(PKG_UNPINNED_VERSION.bulgu(yol, format!("{ad} = \"*\"")).satirda(d.satir));
                }
            }
        }
    }
    if b_derleme && kok.al("package").is_some() {
        let rel = kok.yol(&["profile", "release"]);
        let lto_var = rel.and_then(|r| r.al("lto")).is_some();
        let strip_var = rel.and_then(|r| r.al("strip")).is_some();
        if !lto_var && !strip_var {
            cikis.push(PKG_CARGO_RELEASE_OPT.bulgu(yol, "[profile.release] lto / strip eksik").satirda(1));
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn package_ve_cargo_hijyeni_yakalanir() {
        let mut l = vec![];
        let pkg = r#"{ "name": "a", "dependencies": { "moment": "*", "axios": "^1.0.0", "node-fetch": "^3.0.0" } }"#;
        package_json_denetle("package.json", pkg, &HashSet::new(), &mut l);
        let adlar: Vec<&str> = l.iter().map(|b| b.kural.as_str()).collect();
        assert!(adlar.contains(&"pkg-no-lockfile"));
        assert!(adlar.contains(&"pkg-unpinned-version"));
        assert!(adlar.contains(&"pkg-heavy-legacy-lib"));
        assert!(adlar.contains(&"pkg-duplicate-http-clients"));
        assert!(adlar.contains(&"pkg-node-engines-missing"));

        let mut lc = vec![];
        cargo_toml_denetle("Cargo.toml", "[package]\nname = \"x\"\n[dependencies]\nfoo = \"*\"\n", &HashSet::new(), true, true, &mut lc);
        assert!(lc.iter().any(|b| b.kural == "pkg-unpinned-version"));
        assert!(lc.iter().any(|b| b.kural == "pkg-cargo-release-profile"));
    }
}
