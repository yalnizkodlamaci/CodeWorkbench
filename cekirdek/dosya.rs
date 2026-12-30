//! Proje klasörünü gezer. Bağımlılık ve derleme klasörlerine girmez, hiçbir şeyi değiştirmez.

use crate::{hata::{Hata, Sonuc}, modul::Baglam};
use ignore::WalkBuilder;
use std::{path::{Path, PathBuf}, sync::LazyLock};

const ATLANAN: &[&str] = &[
    ".git", ".hg", ".svn", "node_modules", "bower_components", "dist", "obj", ".venv", "__pycache__",
    "site-packages", ".next", ".nuxt", ".svelte-kit", ".turbo", ".cache", ".gradle", ".idea", ".vs",
    ".vscode-test", ".wrangler", ".terraform", "coverage", "Pods", "DerivedData",
];

const KOSULLU: &[(&str, &[&str])] = &[
    ("target", &["Cargo.toml", "pom.xml"]),
    ("vendor", &["composer.json", "go.mod", "Gemfile"]),
    ("bin", &["*.csproj", "*.vbproj", "*.fsproj", "*.sln", "*.vcxproj"]),
    ("build", &["build.gradle", "build.gradle.kts", "CMakeLists.txt", "pubspec.yaml"]),
    ("out", &["build.gradle", "build.gradle.kts", "CMakeLists.txt"]),
];

fn atlanir(yol: &Path, ad: &str) -> bool {
    if ATLANAN.contains(&ad) || yol.join("pyvenv.cfg").is_file() {
        return true;
    }
    let ust = yol.parent().unwrap_or(yol);
    let var = |k: &Path, uzanti: &str| {
        std::fs::read_dir(k)
            .into_iter()
            .flatten()
            .flatten()
            .any(|d| d.file_name().to_string_lossy().ends_with(uzanti))
    };
    if ad == "packages" {
        return std::fs::read_dir(yol)
            .into_iter()
            .flatten()
            .flatten()
            .take(5)
            .any(|d| var(&d.path(), ".nupkg"));
    }
    KOSULLU.iter().find(|(k, _)| *k == ad).is_some_and(|(_, l)| {
        l.iter().any(|i| match i.strip_prefix('*') {
            Some(u) => var(ust, u),
            None => ust.join(i).is_file(),
        })
    })
}

pub struct Dosya {
    pub yol: PathBuf,
    pub goreli: String,
    pub boy: u64,
}

pub fn klasor_ac(metin: &str) -> Sonuc<PathBuf> {
    let y = metin.trim().trim_matches('"');
    if y.is_empty() {
        return Err(Hata::yeni("klasor", "Önce bir proje klasörü seç."));
    }
    let y = PathBuf::from(y);
    if !y.is_absolute() {
        return Err(Hata::yeni("klasor", "Klasörün tam yolunu yaz. Örnek: C:\\Projeler\\uygulamam"));
    }
    if !y.is_dir() {
        return Err(Hata::yeni("klasor", format!("Klasör bulunamadı: {}", y.display())));
    }
    Ok(y)
}

pub fn gez(b: &Baglam, kok: &Path, gitignore: bool, en_cok: usize) -> Sonuc<(Vec<Dosya>, bool)> {
    let mut l = vec![];
    let depo = kok.ancestors().any(|k| k.join(".git").exists());
    let g = WalkBuilder::new(kok)
        .hidden(false)
        .ignore(false)
        .git_ignore(gitignore)
        .git_exclude(gitignore)
        .git_global(false)
        .require_git(depo)
        .parents(depo)
        .filter_entry(|e| {
            e.depth() == 0
                || !e.file_type().is_some_and(|t| t.is_dir())
                || !atlanir(e.path(), &e.file_name().to_string_lossy())
        })
        .build();
    for e in g.flatten() {
        if b.durdu() {
            return Err(Hata::iptal());
        }
        if !e.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        if l.len() >= en_cok {
            return Ok((l, true));
        }
        let boy = e.metadata().map(|m| m.len()).unwrap_or(0);
        let yol = e.into_path();
        let goreli = yol.strip_prefix(kok).unwrap_or(&yol).to_string_lossy().replace('\\', "/");
        l.push(Dosya { yol, goreli, boy });
    }
    l.sort_by(|a, b| a.goreli.cmp(&b.goreli));
    Ok((l, false))
}

pub fn metin_oku(yol: &Path) -> Option<String> {
    let v = std::fs::read(yol).ok()?;
    if let Some((k, _)) = encoding_rs::Encoding::for_bom(&v) {
        return Some(k.decode(&v).0.into_owned());
    }
    if v.iter().take(8192).any(|b| *b == 0) {
        return None;
    }
    Some(String::from_utf8(v).unwrap_or_else(|e| encoding_rs::WINDOWS_1254.decode(e.as_bytes()).0.into_owned()))
}

pub fn test_mi(y: &str) -> bool {
    static R: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"(?i)(?:^|/)(?:tests?|__tests__|specs?|testler|fixtures?|__mocks__|mocks?|e2e|examples?|samples?|ornek(?:ler)?)/|(?:[._-](?:test|spec)|Tests?)\.\w+$|(?:^|/)test_[^/]*\.py$").unwrap()
    });
    R.is_match(y)
}

#[derive(serde::Deserialize)]
pub struct Yer {
    pub klasor: String,
    pub dosya: String,
    pub satir: usize,
}

/// Bulgunun çevresindeki kaynak kod satırlarını okur (yalnızca taranan klasörün içindeki dosyalar).
pub fn goster(y: Yer) -> Sonuc {
    let kok = klasor_ac(&y.klasor)?;
    let acik = |p: &Path| p.canonicalize().map_err(|_| Hata::yeni("dosya", "Dosya artık yerinde değil. Yeniden tara."));
    let yol = acik(&kok.join(&y.dosya))?;
    if !yol.starts_with(acik(&kok)?) {
        return Err("Dosya taranan klasörün dışında.".into());
    }
    let metin = metin_oku(&yol).ok_or(Hata::yeni("dosya", "Dosya okunamadı."))?;
    let l: Vec<&str> = metin.lines().collect();
    let bas = y.satir.saturating_sub(8).max(1);
    let son = (y.satir + 8).min(l.len());
    let bolum = l.get(bas - 1..son).unwrap_or_default().join("\n");
    Ok(serde_json::json!({ "ilk": bas, "metin": bolum }))
}

#[cfg(test)]
pub fn deneme_klasoru(dosyalar: &[(&str, &str)]) -> PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NO: AtomicU32 = AtomicU32::new(0);
    let k = std::env::temp_dir().join(format!("code-workbench-dosya-{}-{}", std::process::id(), NO.fetch_add(1, Ordering::Relaxed)));
    for (ad, icerik) in dosyalar {
        let y = k.join(ad);
        std::fs::create_dir_all(y.parent().unwrap()).unwrap();
        std::fs::write(y, icerik).unwrap();
    }
    k
}
