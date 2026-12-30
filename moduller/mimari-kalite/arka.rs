//! Mimari, Yapısal Kod Sağlığı, Gözlemlenebilirlik ve Test Kapısı Tarayıcısı.
//! Gerçek yapısal ölçüm yapar: dosya/fonksiyon boyu, iç içelik derinliği, parametre sayısı, dairesel import grafı (DFS).

use crate::{
    baglam::{self, DosyaRolu, ProjeBellek},
    bulgu::{Bulgu, Kural, satir_kaniti, satir_no, yoksayildi_mi},
    dosya,
    hata::Sonuc,
    maske::{self, Dil},
    modul::{Baglam, bilinmeyen, oku},
};
use regex::Regex;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::{HashMap, HashSet}, path::Path, sync::LazyLock, time::Instant};

kural!(ARC_GOD_FILE, "arc-god-file", "ARC", "ARCH", 5.8,
    "Aşırı büyük kaynak dosya (God File > 650 satır)",
    "650 satırı aşan dosyalar birden çok sorumluluğu bir arada taşır; bakım maliyeti, birleştirme çakışması ve test zorluğu katlanır.",
    "Dosyayı tek sorumluluk ilkesine (SRP) göre alt modüllere ayır (ör. veri erişimi, iş kuralı, arayüz/yardımcılar).");

kural!(ARC_GOD_FUNCTION, "arc-god-function", "ARC", "ARCH", 6.2,
    "Aşırı uzun fonksiyon / metot (> 110 satır)",
    "110 satırdan uzun fonksiyonların bilişsel karmaşıklığı yüksektir; kenar durum hataları gözden kaçar ve birim testi yazılamaz.",
    "İş mantığını adlandırılmış, tek iş yapan küçük yardımcı fonksiyonlara böl (ideal: 20–50 satır).");

kural!(ARC_DEEP_NESTING, "arc-deep-nesting", "ARC", "ARCH", 6.0,
    "Derin iç içe blok (5+ seviye) — yüksek bilişsel karmaşıklık",
    "5 ve daha fazla katman iç içe `if`/`for`/`try` bloğu akışın okunmasını zorlaştırır ve dallanma hatalarına yol açar.",
    "Erken dönüş (guard clause: `if (!gecerli) return;`) kullanarak blokları düzleştir ve iç blokları ayrı fonksiyona çıkar.");

kural!(ARC_MANY_PARAMS, "arc-too-many-params", "ARC", "ARCH", 4.5,
    "Fonksiyon çok fazla parametre alıyor (6+ parametre)",
    "6 ve üzeri konumsal parametre alan fonksiyonları çağırırken sıra karıştırmak kolaydır ve imzayı büyütmek tüm çağrıları kırar.",
    "İlgili parametreleri tek bir seçenek/istek nesnesi (`Options` / `struct` / `record`) içinde topla.");

kural!(ARC_EMPTY_CATCH, "arc-empty-catch", "ARC", "SRE", 7.4,
    "Boş `catch` / `except: pass` bloğu — hatalar sessizce yutuluyor",
    "Hataları loglamadan veya işlemeden yutan boş `catch` blokları canlı ortamda saatlerce bulunamayan sessiz arızalar üretir.",
    "En azından yapılandırılmış hata kaydı (log/metrik) yaz veya hatayı üst katmana bağlam ekleyerek ilet.");

kural!(ARC_CIRCULAR_IMPORT, "arc-circular-import", "ARC", "ARCH", 7.6,
    "Dairesel modül bağımlılığı (Circular Import)",
    "A -> B -> A biçimindeki dairesel bağımlılıklar başlatma sırası hatalarına (undefined export), test izolasyonu bozulmasına ve sıkı bağımlılığa yol açar.",
    "Ortak tipleri veya paylaşılan iş mantığını üçüncü bir temel modüle çıkararak bağımlılık grafını tek yönlü (DAG) yap.");

kural!(OBS_CONSOLE_SPAM, "obs-unstructured-log", "OBS", "SRE", 4.2,
    "Yoğun ham `console.log` / `Console.WriteLine` / `print` kullanımı",
    "Üretim kodunda düzeysiz (info/warn/error ayrımı olmayan) konsol çıktıları hem I/O yavaşlatır hem de üretimde log filtrelemeyi imkânsız kılar.",
    "Yapılandırılmış bir logger (`pino`, `serilog`, `tracing`, `logging`) kullanıp seviye (Debug/Info/Error) ve bağlam (JSON) yaz.");

kural!(OBS_TODO_BACKLOG, "obs-todo-hack-backlog", "OBS", "ARCH", 3.2,
    "Dosyada birikmiş yüksek `TODO`/`FIXME`/`HACK` teknik borcu",
    "Aynı dosyada 5'ten fazla tamamlanmamış `TODO`/`FIXME`/`HACK` notu yarım kalmış kenar durumları ve ertelenmiş mimari riskleri gösterir.",
    "Kritik `FIXME`/`HACK` maddelerini iş takip kaydına dönüştür veya kalıcı çözümlerini uygula.");

kural!(OBS_NO_HEALTH_ENDPOINT, "obs-no-health-endpoint", "OBS", "SRE", 5.6,
    "Web/API sunucusunda `/health` veya `/ready` sağlık uç noktası bulunamadı",
    "Sağlık uç noktası olmadan yük dengeleyici, orkestratör veya izleme araçları uygulamanın kilitlenip kilitlenmediğini anlayamaz.",
    "Hafif bir `GET /health` (liveness) ve veritabanı bağlantısını kontrol eden `GET /ready` (readiness) uç noktası ekle.");

kural!(TST_NO_TESTS, "tst-no-test-suite", "TST", "MS-WAF", 6.5,
    "Projede otomatik test dosyası bulunamadı",
    "Birim veya entegrasyon testi olmayan projelerde yapılan her performans/mimari değişiklik sessiz regresyon riski taşır.",
    "Kritik iş mantığı ve API uç noktaları için en az temel duman + birim testleri (`vitest`, `xUnit`, `pytest`, `cargo test`) ekle.");

kural!(TST_NO_LINTER_CI, "tst-no-linter-config", "TST", "ARCH", 3.8,
    "Projede kod biçimleyici / linter / EditorConfig yapılandırması yok",
    "Otomatik linter/biçimleyici kuralı olmayan projelerde zamanla tutarsız kod stili ve gözden kaçan statik hatalar birikir.",
    "Projeye uygun olarak `.editorconfig`, `eslint.config.*`, `ruff.toml`, `rustfmt.toml` veya `.github/workflows` kalite kapısı ekle.");

pub fn kurallar() -> Vec<&'static Kural> {
    vec![
        &ARC_GOD_FILE, &ARC_GOD_FUNCTION, &ARC_DEEP_NESTING, &ARC_MANY_PARAMS,
        &ARC_EMPTY_CATCH, &ARC_CIRCULAR_IMPORT, &OBS_CONSOLE_SPAM, &OBS_TODO_BACKLOG,
        &OBS_NO_HEALTH_ENDPOINT, &TST_NO_TESTS, &TST_NO_LINTER_CI,
    ]
}

#[derive(Deserialize)]
struct TaramaIstek {
    klasor: String,
    #[serde(default)]
    bolumler: Vec<String>,
    #[serde(default)]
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
    let (b_yapi, b_gozlem, b_test) = (aktif("yapi"), aktif("gozlem"), aktif("test"));

    let mut bulgular = Vec::new();
    let (mut taranan, mut atlanan_test, mut atlanan_vendor, mut buyuk, mut toplam_satir) = (0usize, 0usize, 0usize, 0usize, 0usize);
    let mut test_var = false;
    let mut linter_var = false;
    let mut sunucu_dosya: Option<String> = None;
    let mut health_var = false;
    let mut graf: HashMap<String, Vec<String>> = HashMap::new();
    let mevcut_dosyalar: HashSet<String> = dosyalar.iter().map(|d| d.goreli.clone()).collect();

    for (idx, d) in dosyalar.iter().enumerate() {
        if b.durdu() {
            return Err(crate::hata::Hata::iptal());
        }
        if idx % 80 == 0 {
            b.bildir(json!({ "adim": format!("Mimari & Kod Sağlığı taranıyor ({}/{})", idx + 1, dosyalar.len()) }));
        }
        if bellek.dosya_atlandi_mi(&d.goreli) {
            continue;
        }
        let ad_kucuk = d.goreli.rsplit('/').next().unwrap_or("").to_ascii_lowercase();
        if matches!(
            ad_kucuk.as_str(),
            ".editorconfig" | ".eslintrc" | ".eslintrc.json" | ".eslintrc.js" | "eslint.config.js"
                | "eslint.config.mjs" | "biome.json" | ".prettierrc" | "ruff.toml" | "rustfmt.toml" | "clippy.toml"
        ) || d.goreli.starts_with(".github/workflows/")
        {
            linter_var = true;
        }
        if dosya::test_mi(&d.goreli) {
            test_var = true;
            if !i.testler {
                atlanan_test += 1;
                continue;
            }
        }
        let Some(dil) = maske::dil(&d.goreli) else { continue };
        if matches!(dil, Dil::Ayar | Dil::Sql) {
            continue;
        }
        if d.boy > 1_500_000 {
            buyuk += 1;
            continue;
        }
        let Some(mut ham) = dosya::metin_oku(&d.yol) else { continue };
        if baglam::vendor_veya_uretilmis_mi(&d.goreli, &ham) {
            atlanan_vendor += 1;
            continue;
        }
        if ham.contains("#[test]") || ham.contains("#[tokio::test]") || ham.contains("[Fact]") || ham.contains("[Test]") || ham.contains("describe(") {
            test_var = true;
        }
        if !i.testler && dil == Dil::Rust {
            if let Some(p) = ham.find("#[cfg(test)]") {
                ham.truncate(p);
            }
        }
        taranan += 1;
        toplam_satir += ham.lines().filter(|s| !s.trim().is_empty()).count();

        if ham.contains("app.listen(") || ham.contains("createServer(") || ham.contains("MapGet(") || ham.contains("FastAPI(") || ham.contains("Flask(") {
            if sunucu_dosya.is_none() {
                sunucu_dosya = Some(d.goreli.clone());
            }
        }
        let kucuk = ham.to_ascii_lowercase();
        if kucuk.contains("/health") || kucuk.contains("/ready") || kucuk.contains("/livez") || kucuk.contains("maphealthchecks") {
            health_var = true;
        }

        if b_yapi && dil == Dil::Js {
            import_topla(&d.goreli, &ham, &mevcut_dosyalar, &mut graf);
        }
        dosya_tara(&d.goreli, dil, &ham, b_yapi, b_gozlem, &mut bulgular);
    }

    if b_yapi {
        for dongu in dairesel_bul(&graf) {
            let ilk = dongu.first().cloned().unwrap_or_default();
            bulgular.push(ARC_CIRCULAR_IMPORT.bulgu(ilk, dongu.join(" -> ")).satirda(1));
        }
    }
    if b_gozlem {
        if let Some(s_dosya) = sunucu_dosya {
            if !health_var {
                bulgular.push(OBS_NO_HEALTH_ENDPOINT.bulgu(s_dosya, "Sunucu giriş noktası tespit edildi ancak /health veya /ready rotası yok.").rol_ile(DosyaRolu::Sunucu));
            }
        }
    }
    if b_test && taranan >= 3 {
        if !test_var {
            bulgular.push(TST_NO_TESTS.bulgu(".", format!("{taranan} kaynak dosya tarandı, hiç test dosyası/fonksiyonu bulunamadı.")));
        }
        if !linter_var {
            bulgular.push(TST_NO_LINTER_CI.bulgu(".", ".editorconfig, ESLint, Biome, Ruff, rustfmt veya GitHub Actions yapılandırması bulunamadı."));
        }
    }

    let onceki = bulgular.len();
    bulgular.retain(|x| !bellek.kural_susturuldu_mu(&x.kural, &x.yer, x.satir));
    let karar_atlanan = onceki - bulgular.len();

    bulgular.sort_by(|a, b| b.puan.total_cmp(&a.puan).then_with(|| a.yer.cmp(&b.yer)));
    Ok(json!({
        "bulgular": bulgular,
        "taranan": taranan,
        "toplam_satir": toplam_satir,
        "atlanan_test": atlanan_test,
        "atlanan_vendor": atlanan_vendor,
        "karar_atlanan": karar_atlanan,
        "buyuk": buyuk,
        "kesildi": kesildi,
        "sure": bas.elapsed().as_millis(),
    }))
}

fn dosya_tara(yol: &str, dil: Dil, ham: &str, b_yapi: bool, b_gozlem: bool, cikis: &mut Vec<Bulgu>) {
    let satirlar: Vec<&str> = ham.lines().collect();
    let m = maske::maskele(ham, dil);
    let rol = baglam::dosya_rolu(yol, dil, ham);

    let mut ekle = |kural: &Kural, s: usize, kanit: String, ozel_guven: Option<&'static str>, ozel_puan: Option<f64>| {
        if yoksayildi_mi(&satirlar, s, kural.ad) {
            return;
        }
        let mut b = kural.bulgu(yol, kanit).satirda(s).rol_ile(rol);
        if let Some(g) = ozel_guven {
            b = b.guvenle(g);
        }
        if let Some(p) = ozel_puan {
            b = b.puanla(p);
        }
        cikis.push(b);
    };

    if b_yapi {
        // 1. God File (>650 satır)
        if satirlar.len() > 650 {
            ekle(&ARC_GOD_FILE, 1, format!("{} satır ({} önerilen üst sınır: 650)", satirlar.len(), yol), None, None);
        }

        // 2. Uzun fonksiyon (>110 satır) + 3. Çok parametre (6+, grafik/geometri primitifleri hariç)
        if matches!(dil, Dil::Js | Dil::Cs | Dil::Java | Dil::Rust | Dil::Go | Dil::C | Dil::Php) {
            let ayrac = maske::ayraclar(&m.yapi);
            static R_FN: LazyLock<Regex> = LazyLock::new(|| {
                Regex::new(r"(?m)(?:function\s+(\w+)|(?:fn|func)\s+(\w+)|(?:public|private|protected|internal|static|async)\s+(?:static\s+|async\s+)?[\w<>\[\]\?]+\s+(\w+))\s*\(([^)]{0,400})\)\s*(?:->\s*[^\{]{1,80})?\{").unwrap()
            });
            for cap in R_FN.captures_iter(&m.yapi) {
                let full = cap.get(0).unwrap();
                let ad = cap.get(1).or(cap.get(2)).or(cap.get(3)).map_or("fonksiyon", |x| x.as_str());
                let params = cap.get(4).map_or("", |x| x.as_str()).trim();
                let bas_s = satir_no(ham, full.start());
                if !params.is_empty() && rol != DosyaRolu::GrafikOyun {
                    let ad_k = ad.to_ascii_lowercase();
                    let grafik_fn = matches!(
                        ad_k.as_str(),
                        "rect" | "line" | "arc" | "circle" | "ellipse" | "draw" | "fill" | "stroke"
                            | "color" | "rgba" | "hsla" | "box" | "metin" | "yazi" | "ciz" | "render"
                            | "matrix" | "quad" | "triangle" | "sprite" | "blit"
                    ) || ad_k.starts_with("draw") || ad_k.starts_with("render");
                    let p_say = params.split(',').filter(|p| !p.trim().is_empty()).count();
                    if p_say >= 6 && !grafik_fn {
                        ekle(&ARC_MANY_PARAMS, bas_s, format!("{ad}(...) {p_say} parametre alıyor"), None, None);
                    }
                }
                let ac = full.end() - 1;
                if let Some(&kapa) = ayrac.get(&ac) {
                    let son_s = satir_no(ham, kapa);
                    let uzunluk = son_s.saturating_sub(bas_s) + 1;
                    if uzunluk > 110 {
                        ekle(&ARC_GOD_FUNCTION, bas_s, format!("{ad}() {uzunluk} satır uzunluğunda"), None, None);
                    }
                }
            }

            // 4. Gerçek akış (control-flow) iç içelik derinliği: JS nesne literallerini (`return { id: ... }`) saymaz!
            let (mut en_derin, mut en_satir) = (0usize, 0usize);
            let mut yigin_kontrol: Vec<bool> = Vec::new();
            let mut aktif_kontrol = 0usize;
            let bytes = m.yapi.as_bytes();
            let mut s_no = 1usize;
            for (pos, &b) in bytes.iter().enumerate() {
                match b {
                    b'\n' => s_no += 1,
                    b'{' => {
                        let on_bas = pos.saturating_sub(64);
                        let oncesi = baglam::guvenli_dilim(&m.yapi, on_bas, pos).trim_end();
                        // Yalnızca gerçek kontrol akışı bloklarını say (if/else/for/while/loop/try/catch/switch/match)
                        let kontrol = oncesi.ends_with(')')
                            && (oncesi.contains("if") || oncesi.contains("for") || oncesi.contains("while")
                                || oncesi.contains("switch") || oncesi.contains("catch"))
                            || oncesi.ends_with("else")
                            || oncesi.ends_with("try")
                            || oncesi.ends_with("finally")
                            || oncesi.ends_with("loop")
                            || oncesi.contains("match ");
                        yigin_kontrol.push(kontrol);
                        if kontrol {
                            aktif_kontrol += 1;
                            if aktif_kontrol > en_derin {
                                en_derin = aktif_kontrol;
                                en_satir = s_no;
                            }
                        }
                    }
                    b'}' => {
                        if let Some(true) = yigin_kontrol.pop() {
                            aktif_kontrol = aktif_kontrol.saturating_sub(1);
                        }
                    }
                    _ => {}
                }
            }
            if en_derin >= 5 {
                ekle(&ARC_DEEP_NESTING, en_satir, format!("Akış derinliği {en_derin} seviye: {}", satir_kaniti(&satirlar, en_satir)), None, None);
            }

            // 5. Boş catch bloğu — Q1+Q2: açıklayıcı yorumlu bilinçli catch hariç, AMA içinde TODO/FIXME varsa YİNE YAKALA!
            static R_CATCH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bcatch\b(?:\s*\([^)]*\))?\s*\{\s*\}").unwrap());
            for hit in R_CATCH.find_iter(&m.yapi) {
                let ham_ic = ham.get(hit.start()..hit.end()).unwrap_or("");
                let yorum_var = ham_ic.contains("/*") || ham_ic.contains("//");
                let kucuk_ic = ham_ic.to_ascii_lowercase();
                let todo_var = kucuk_ic.contains("todo") || kucuk_ic.contains("fixme") || kucuk_ic.contains("hack") || kucuk_ic.contains("sonra") || kucuk_ic.contains("gecici");
                if yorum_var && !todo_var {
                    continue;
                }
                let s = satir_no(ham, hit.start());
                if rol == DosyaRolu::OnYuz && !todo_var {
                    ekle(&ARC_EMPTY_CATCH, s, satir_kaniti(&satirlar, s), Some("inceleme"), Some(4.5));
                } else {
                    ekle(&ARC_EMPTY_CATCH, s, satir_kaniti(&satirlar, s), Some("kesin"), None);
                }
            }
        } else if dil == Dil::Py {
            static R_PY_CATCH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^[ \t]*except(?:\s+[^:\n]+)?:\s*\n[ \t]*pass\b").unwrap());
            for hit in R_PY_CATCH.find_iter(&m.yapi) {
                let s = satir_no(ham, hit.start());
                ekle(&ARC_EMPTY_CATCH, s, satir_kaniti(&satirlar, s), Some("kesin"), None);
            }
        }
    }

    if b_gozlem {
        // 6. Yoğun console.log / print — CLI/AracBetik dosyaları hariç!
        if rol != DosyaRolu::AracBetik {
            static R_LOG: LazyLock<Regex> = LazyLock::new(|| {
                Regex::new(r"\b(?:console\.log|Console\.WriteLine|fmt\.Println|System\.out\.println)\s*\(").unwrap()
            });
            let hits: Vec<_> = R_LOG.find_iter(&m.yapi).collect();
            if hits.len() >= 8 {
                let s = satir_no(ham, hits[0].start());
                ekle(&OBS_CONSOLE_SPAM, s, format!("Bu dosyada {} adet yapılandırılmamış konsol çıktısı var", hits.len()), None, None);
            }
        }

        // 7. TODO / FIXME / HACK yoğunluğu (>= 5)
        static R_TODO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(?:TODO|FIXME|HACK|XXX)\b").unwrap());
        let todos: Vec<_> = R_TODO.find_iter(ham).collect();
        if todos.len() >= 5 {
            let s = satir_no(ham, todos[0].start());
            ekle(&OBS_TODO_BACKLOG, s, format!("Dosyada {} adet TODO/FIXME/HACK notu birikmiş", todos.len()), None, None);
        }
    }
}

fn import_topla(yol: &str, ham: &str, mevcut: &HashSet<String>, graf: &mut HashMap<String, Vec<String>>) {
    static R_IMP: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?:import\s+[^;\n]*?from\s+|require\s*\(\s*)['"](\.[^'"]+)['"]"#).unwrap()
    });
    let klasor = Path::new(yol).parent().unwrap_or(Path::new(""));
    for cap in R_IMP.captures_iter(ham) {
        let hedef = normalize_yol(&klasor.join(&cap[1]));
        let adaylar = [
            hedef.clone(),
            format!("{hedef}.js"),
            format!("{hedef}.ts"),
            format!("{hedef}.mjs"),
            format!("{hedef}.jsx"),
            format!("{hedef}.tsx"),
            format!("{hedef}/index.js"),
            format!("{hedef}/index.ts"),
        ];
        if let Some(bulunan) = adaylar.into_iter().find(|a| mevcut.contains(a)) {
            if bulunan != yol {
                graf.entry(yol.to_string()).or_default().push(bulunan);
            }
        }
    }
}

fn normalize_yol(p: &Path) -> String {
    let mut parcalar = Vec::new();
    for c in p.components() {
        match c {
            std::path::Component::Normal(s) => parcalar.push(s.to_string_lossy().into_owned()),
            std::path::Component::ParentDir => { parcalar.pop(); }
            _ => {}
        }
    }
    parcalar.join("/")
}

fn dairesel_bul(graf: &HashMap<String, Vec<String>>) -> Vec<Vec<String>> {
    let mut renk: HashMap<&str, u8> = HashMap::new(); // 0=beyaz, 1=gri, 2=siyah
    let mut yigin: Vec<String> = Vec::new();
    let mut donguler: Vec<Vec<String>> = Vec::new();
    let mut gorulen: HashSet<String> = HashSet::new();

    fn dfs<'a>(
        u: &'a str,
        graf: &'a HashMap<String, Vec<String>>,
        renk: &mut HashMap<&'a str, u8>,
        yigin: &mut Vec<String>,
        donguler: &mut Vec<Vec<String>>,
        gorulen: &mut HashSet<String>,
    ) {
        renk.insert(u, 1);
        yigin.push(u.to_string());
        if let Some(komsu) = graf.get(u) {
            for v in komsu {
                match renk.get(v.as_str()).copied().unwrap_or(0) {
                    1 => {
                        if let Some(pos) = yigin.iter().position(|x| x == v) {
                            let mut halka: Vec<String> = yigin[pos..].to_vec();
                            let mut imza = halka.clone();
                            imza.sort();
                            if gorulen.insert(imza.join("|")) {
                                halka.push(v.clone());
                                donguler.push(halka);
                            }
                        }
                    }
                    0 => dfs(v, graf, renk, yigin, donguler, gorulen),
                    _ => {}
                }
            }
        }
        yigin.pop();
        renk.insert(u, 2);
    }

    let mut anahtarlar: Vec<&String> = graf.keys().collect();
    anahtarlar.sort();
    for k in anahtarlar {
        if renk.get(k.as_str()).copied().unwrap_or(0) == 0 {
            dfs(k, graf, &mut renk, &mut yigin, &mut donguler, &mut gorulen);
        }
    }
    donguler
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn mimari_metrikler_ve_dairesel_import_calisir() {
        let mut uzun = String::from("function dev(a, b, c, d, e, f) {\n  if (a) { if (b) { if (c) { if (d) { if (e) { try { x(); } catch (err) {} } } } } }\n");
        for _ in 0..120 {
            uzun.push_str("  let z = 1;\n");
        }
        uzun.push_str("}\n");
        let mut l = vec![];
        dosya_tara("dev.js", Dil::Js, &uzun, true, true, &mut l);
        let adlar: Vec<&str> = l.iter().map(|b| b.kural.as_str()).collect();
        assert!(adlar.contains(&"arc-too-many-params"));
        assert!(adlar.contains(&"arc-god-function"));
        assert!(adlar.contains(&"arc-deep-nesting"));
        assert!(adlar.contains(&"arc-empty-catch"));

        let mut g = HashMap::new();
        g.insert("a.js".into(), vec!["b.js".into()]);
        g.insert("b.js".into(), vec!["a.js".into()]);
        let d = dairesel_bul(&g);
        assert_eq!(d.len(), 1);
    }
}
