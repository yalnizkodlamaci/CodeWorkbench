//! `moduller/` altındaki her klasörü uygulamaya bağlar. Yeni modül için başka bir yere kayıt yazılmaz.
//! `modul.js` zorunludur (ad, simge, açıklama, ekran). `arka.rs` varsa Rust tarafı da bağlanır; içinde `pub fn kurallar()` varsa
//! modülün kuralları Mühendislik Haritasına kendiliğinden girer.
//! Ekran dosyalarını da `gen/arayuz/` içinde toplar. Uygulamaya yalnızca bu klasör gömülür; kaynak kod dağıtılan exe'ye girmez.

use std::{collections::BTreeSet, env, fmt::Write, fs, path::{Path, PathBuf}};

const EKRAN: [&str; 9] = ["html", "css", "js", "json", "webp", "png", "svg", "ico", "woff2"];

fn ekran_dosyalari(kok: &Path, klasor: &Path, l: &mut Vec<PathBuf>) {
    for k in fs::read_dir(klasor).into_iter().flatten().filter_map(Result::ok) {
        let y = k.path();
        if y.is_dir() {
            ekran_dosyalari(kok, &y, l);
        } else if y.extension().is_some_and(|u| EKRAN.iter().any(|e| u.eq_ignore_ascii_case(e))) {
            l.push(y.strip_prefix(kok).unwrap().to_path_buf());
        }
    }
}

fn ekrani_topla(kaynaklar: [&Path; 2], hedef: &Path) {
    let mut kalan = BTreeSet::new();
    for kok in kaynaklar {
        let mut l = Vec::new();
        ekran_dosyalari(kok, kok, &mut l);
        for y in l {
            let (icerik, yeni) = (fs::read(kok.join(&y)).unwrap(), hedef.join(&y));
            assert!(kalan.insert(y.clone()), "Aynı adda iki ekran dosyası var: {}", y.display());
            if fs::read(&yeni).ok().as_ref() != Some(&icerik) {
                fs::create_dir_all(yeni.parent().unwrap()).unwrap();
                fs::write(yeni, icerik).unwrap();
            }
        }
    }
    let mut eski = Vec::new();
    ekran_dosyalari(hedef, hedef, &mut eski);
    for y in eski.into_iter().filter(|y| !kalan.contains(y)) {
        fs::remove_file(hedef.join(y)).unwrap();
    }
}

fn main() {
    println!("cargo:rerun-if-changed=moduller");
    println!("cargo:rerun-if-changed=arayuz");
    let proje = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    ekrani_topla([&proje.join("arayuz"), &proje.join("moduller")], &proje.join("gen").join("arayuz"));
    let kok = proje.join("moduller");
    let mut klasorler: Vec<_> = fs::read_dir(&kok)
        .expect("moduller klasörü okunamadı")
        .filter_map(Result::ok)
        .filter(|k| k.path().join("modul.js").is_file())
        .map(|k| k.file_name().into_string().expect("modül klasörünün adı okunamadı"))
        .collect();
    klasorler.sort();

    let (mut baglar, mut kollar, mut kurallar) = (String::new(), String::new(), String::new());
    for ad in &klasorler {
        assert!(
            ad.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') && ad != "cekirdek",
            "Modül klasörünün adında yalnızca küçük harf, rakam ve tire olabilir: {ad}"
        );
        let arka = kok.join(ad).join("arka.rs");
        if arka.is_file() {
            let kimlik = ad.replace('-', "_");
            writeln!(baglar, "#[path = {:?}]\npub mod {kimlik};", arka.display().to_string()).unwrap();
            writeln!(kollar, "        {ad:?} => {kimlik}::cagir(is, veri, b).await,").unwrap();
            if fs::read_to_string(&arka).unwrap_or_default().contains("\npub fn kurallar()") {
                writeln!(kurallar, "        ({ad:?}, {kimlik}::kurallar()),").unwrap();
            }
        }
    }
    let kod = format!(
        "{baglar}\npub const LISTE: &[&str] = &{klasorler:?};\n\n\
         /// Modül -> denetlediği mühendislik kuralları\n\
         pub fn kurallar() -> Vec<(&'static str, Vec<&'static crate::bulgu::Kural>)> {{\n    vec![\n{kurallar}    ]\n}}\n\n\
         pub async fn cagir(modul: &str, is: &str, veri: serde_json::Value, b: crate::modul::Baglam) -> crate::hata::Sonuc {{\n    match modul {{\n{kollar}        _ => Err(format!(\"Modülün Rust tarafı yok: {{modul}}\").into()),\n    }}\n}}\n"
    );
    fs::write(Path::new(&env::var("OUT_DIR").unwrap()).join("moduller.rs"), kod).unwrap();
    tauri_build::build();
}
