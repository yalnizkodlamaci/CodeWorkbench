//! Bellek, RAM, GC ve Stack-vs-Heap Mühendislik Tarayıcısı (C#/.NET, JS/TS, Python, Rust, Go, Java).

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
use std::{sync::LazyLock, time::Instant};

kural!(CS_STRING_CONCAT_LOOP, "mem-cs-string-loop", "MEM", "DOTNET-GC", 7.6,
    "Döngü içinde string birleştirme (+=) — Gen0/LOH GC baskısı",
    "C#/.NET'te string değişmezdir (immutable). Döngüde her `+=` işlemi heap'te yeni string kopyası ayırır; büyük döngülerde O(n^2) kopyalama ve LOH (>85 KB) parçalanması yaratır.",
    "StringBuilder kullan (kapasite tahmini ile `new StringBuilder(256)`) veya `string.Join` / `string.Create` ile tek seferde oluştur.");

kural!(CS_HTTPCLIENT_NEW, "mem-cs-httpclient-new", "MEM", "MS-WAF", 8.4,
    "Her çağrıda `new HttpClient()` — soket (SNAT/TIME_WAIT) tükenmesi",
    "`new HttpClient()` sık çağrılırsa dispose edilse bile TCP soketleri 240 saniye TIME_WAIT durumunda kalarak uygulamayı kilitler ve bellek sızıntısına yol açar.",
    "ASP.NET Core'da `IHttpClientFactory` enjekte et ya da masaüstü/CLI'da `SocketsHttpHandler { PooledConnectionLifetime = TimeSpan.FromMinutes(2) }` ile tek static/singleton örnek paylaş.");

kural!(CS_UNDISPOSED_RES, "mem-cs-undisposed", "MEM", "DOTNET-GC", 7.8,
    "`IDisposable` kaynak `using` olmadan açılıyor (bellek/tutamak sızıntısı)",
    "FileStream, SqlConnection, MemoryStream, StreamReader, Bitmap veya DbCommand `using` olmadan oluşturulursa unmanaged RAM ve dosya/soket tutamaçları Finalizer kuyruğunda birikir.",
    "Değişkeni `using var ... = new ...` veya `await using var ...` ile tanımlayarak blok çıkışında deterministik serbest bırakmayı garanti et.");

kural!(CS_LOH_LOOP_ALLOC, "mem-cs-loh-loop", "MEM", "DOTNET-GC", 7.5,
    "Döngü içinde büyük dizi/tampon ayırma (`new byte[...]` — LOH riski)",
    "Döngü içinde sürekli `new byte[]` / `new char[]` ayırmak özellikle 85.000 bayt üstünde Large Object Heap'i (LOH) şişirir ve tam Gen2 GC duraklamalarını tetikler.",
    "Tamponu `ArrayPool<byte>.Shared.Rent(boy)` ile havuzdan ödünç alıp `finally` bloğunda `Return` et; küçük sabit boyutlar için `Span<T>` / `stackalloc` kullan.");

kural!(CS_GC_COLLECT, "mem-cs-gc-collect", "MEM", "DOTNET-GC", 6.8,
    "Üretim kodunda elle `GC.Collect()` çağrısı",
    "Elle `GC.Collect()` çağırmak .NET çöp toplayıcısının otomatik gen-ayarlama sezgiselini bozar, bütün iş parçacıklarını dondurur (stop-the-world) ve geçici nesneleri gereksiz yere Gen2'ye terfi ettirir.",
    "`GC.Collect()` çağrısını kaldır; asıl RAM artışını `using`, `ArrayPool<T>` ve önbellek boyutu sınırlarıyla kaynağında çöz.");

kural!(CS_BOXING_COLLECTION, "mem-cs-boxing", "MEM", "DOTNET-GC", 5.8,
    "Değer tiplerini heap'te kutulayan (boxing) eski koleksiyon (`ArrayList`/`Hashtable`)",
    "`ArrayList` veya `Hashtable` içine int/double/struct eklendiğinde her eleman stack yerine heap'te `object` olarak kutulanır (boxing) ve yüksek GC baskısı oluşturur.",
    "Genel tipli (generic) `List<T>`, `Dictionary<TKey, TValue>` veya `HashSet<T>` kullan.");

kural!(CS_DTO_RECORD_STRUCT, "mem-cs-stack-vs-heap", "MEM", "DOTNET-GC", 4.6,
    "Küçük salt-okunur veri taşıyıcı `class` yerine `readonly record struct` olabilir",
    "Yalnızca 2–4 değer alanı (int, double, decimal, long, DateTime, Guid) tutan küçük değişmez sınıflar heap'te nesne başlığı + referans maliyeti oluşturur.",
    "Kısa ömürlü, kopyalanması ucuz (<= 32 bayt) küçük değer taşıyıcıları `public readonly record struct ...` olarak stack üzerinde değerlendir.");

kural!(CS_EF_PREMATURE_TOLIST, "mem-cs-premature-tolist", "MEM", "MS-WAF", 8.2,
    "Veritabanı sorgusunda erken `.ToList()` / `.AsEnumerable()` ile tüm tabloyu RAM'e çekme",
    "`.Where()`, `.Take()` veya `.Count()` öncesinde `.ToList()` çağırmak SQL filtresini iptal edip milyonlarca satırı ağdan uygulama RAM'ine yükler.",
    "Önce `IQueryable` üzerinde `.AsNoTracking().Where(...).OrderBy(...).Take(...)` uygula, yalnızca son adımda `.ToListAsync(ct)` çağır.");

kural!(CS_STATIC_UNBOUNDED, "mem-cs-static-cache", "MEM", "DOTNET-GC", 7.4,
    "Sınırsız `static` koleksiyon — zamanla büyüyen bellek sızıntısı riski",
    "Uygulama ömrü boyunca yaşayan `static Dictionary` / `List` / `ConcurrentDictionary` yapıları çıkarma (eviction/TTL) kuralı olmadan büyürse OOM (OutOfMemoryException) kaçınılmaz olur.",
    "`IMemoryCache` / `MemoryCache` (SizeLimit + SlidingExpiration) kullan ya da en fazla N kayıt tutan LRU önbellek uygula.");

kural!(JS_UNBOUNDED_CACHE, "mem-js-unbounded-cache", "MEM", "NODE-BP", 7.2,
    "Modül düzeyinde sınırsız Map/Set/Array önbelleği (RAM sızıntısı)",
    "Üst düzey `const cache = new Map()` / `[]` koleksiyonuna sürekli ekleme yapılıp eski kayıtlar temizlenmezse V8 heap limiti aşılır ve süreç çöker.",
    "Kayıt sayısı/TTL sınırı koy (ör. `if (cache.size > 1000)` en eski anahtarı sil) veya `WeakMap` / LRU cache kullan.");

kural!(JS_EVENT_TIMER_LEAK, "mem-js-listener-leak", "MEM", "NODE-BP", 6.9,
    "Temizlenmeyen `setInterval` veya olay dinleyici (`addEventListener`)",
    "Bileşen/servis kapanırken `clearInterval` ya da `removeEventListener` çağrılmayan zamanlayıcılar ve dinleyiciler kapattıkları tüm closure değişkenlerini RAM'de canlı tutar.",
    "Zamanlayıcı kimliğini saklayıp kapanış/cleanup kancasında `clearInterval` çağır; dinleyicilerde `AbortController` (`{ signal }`) kullan.");

kural!(JS_READFILE_RAM, "mem-js-readfile-ram", "MEM", "NODE-BP", 6.2,
    "Büyük veri dosyası akış (stream) yerine tek seferde RAM'e okunuyor",
    "Log, CSV, JSONL veya medya dosyalarını `fs.readFile` / `readFileSync` ile tamamen belleğe almak eşzamanlı isteklerde RAM'i aniden katlar.",
    "`fs.createReadStream` + `readline` / `pipeline` kullanarak sabit bellek (O(1) RAM) ile parça parça işle.");

kural!(JS_JSON_DEEP_CLONE, "mem-js-json-clone", "MEM", "NODE-BP", 5.2,
    "Döngü/sıcak yolda `JSON.parse(JSON.stringify(...))` ile kopyalama",
    "Büyük nesneleri JSON metnine çevirip geri ayrıştırmak CPU'yu bloke eder, geçici büyük string'lerle V8 GC duraklaması yaratır ve Date/Map/Set tiplerini bozar.",
    "Yerleşik `structuredClone(obj)` kullan veya yalnızca değişen alanları kopyalayan yüzeysel/immutable güncelleme yap.");

kural!(RUST_CLONE_LOOP, "mem-rust-clone-loop", "MEM", "ARCH", 5.6,
    "Döngü içinde gereksiz `.clone()` / `.to_string()` heap ayırması",
    "Sık dönen döngülerde her adımda `.clone()` veya `.to_owned()` çağırmak heap ayırıcısını yorar ve önbellek yerelliğini (cache locality) düşürür.",
    "Döngü içinde referans (`&str`, `&[T]`) ödünç al, `Cow<'_, str>` kullan veya tamponu döngü dışında tek kez ayırıp `.clear()` ile yeniden kullan.");

kural!(PY_UNCLOSED_FILE, "mem-py-unclosed-file", "MEM", "ARCH", 6.5,
    "Python `open(...)` bağlam yöneticisi (`with`) olmadan kullanılıyor",
    "`with open(...)` olmadan açılan dosyalar hata durumunda açık kalır; CPython dışında (PyPy) veya yüksek trafikte dosya tanımlayıcı (FD) tükenmesine yol açar.",
    "Her zaman `with open(yol, encoding='utf-8') as f:` bloğu kullan.");

kural!(PY_MUTABLE_DEFAULT, "mem-py-mutable-default", "MEM", "ARCH", 7.1,
    "Fonksiyon imzasında değiştirilebilir varsayılan parametre (`=[]` / `={}`)",
    "Python varsayılan list/dict nesnesini fonksiyon tanımlandığında YALNIZCA BİR KEZ oluşturur; her çağrıda birikerek hem mantık hatası hem de sessiz bellek birikimine yol açar.",
    "Varsayılanı `None` yapıp fonksiyon içinde `if items is None: items = []` biçiminde başlat.");

pub fn kurallar() -> Vec<&'static Kural> {
    vec![
        &CS_STRING_CONCAT_LOOP, &CS_HTTPCLIENT_NEW, &CS_UNDISPOSED_RES, &CS_LOH_LOOP_ALLOC,
        &CS_GC_COLLECT, &CS_BOXING_COLLECTION, &CS_DTO_RECORD_STRUCT, &CS_EF_PREMATURE_TOLIST,
        &CS_STATIC_UNBOUNDED, &JS_UNBOUNDED_CACHE, &JS_EVENT_TIMER_LEAK, &JS_READFILE_RAM,
        &JS_JSON_DEEP_CLONE, &RUST_CLONE_LOOP, &PY_UNCLOSED_FILE, &PY_MUTABLE_DEFAULT,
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
    let (b_dotnet, b_js, b_sistem) = (aktif("dotnet"), aktif("js"), aktif("sistem"));

    let mut bulgular = Vec::new();
    let (mut taranan, mut atlanan_test, mut atlanan_vendor, mut buyuk, mut toplam_satir) = (0usize, 0usize, 0usize, 0usize, 0usize);

    for (idx, d) in dosyalar.iter().enumerate() {
        if b.durdu() {
            return Err(crate::hata::Hata::iptal());
        }
        if idx % 80 == 0 {
            b.bildir(json!({ "adim": format!("Bellek & GC taranıyor ({}/{})", idx + 1, dosyalar.len()) }));
        }
        if bellek.dosya_atlandi_mi(&d.goreli) {
            continue;
        }
        if !i.testler && dosya::test_mi(&d.goreli) {
            atlanan_test += 1;
            continue;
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
        if !i.testler && dil == Dil::Rust {
            if let Some(p) = ham.find("#[cfg(test)]") {
                ham.truncate(p);
            }
        }
        taranan += 1;
        toplam_satir += ham.lines().filter(|s| !s.trim().is_empty()).count();
        dosya_tara(&d.goreli, dil, &ham, b_dotnet, b_js, b_sistem, &mut bulgular);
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

pub fn dosya_tara(yol: &str, dil: Dil, ham: &str, b_dotnet: bool, b_js: bool, b_sistem: bool, cikis: &mut Vec<Bulgu>) {
    let m = maske::maskele(ham, dil);
    let satirlar: Vec<&str> = ham.lines().collect();
    let donguler = maske::dongu_bloklari(&m.yapi, dil);
    let rol = baglam::dosya_rolu(yol, dil, ham);

    let mut ekle_tam = |kural: &Kural, bayt: usize, ozel_kanit: Option<String>, ozel_guven: Option<&'static str>, ozel_puan: Option<f64>| {
        let s = satir_no(ham, bayt);
        if yoksayildi_mi(&satirlar, s, kural.ad) {
            return;
        }
        let kanit = ozel_kanit.unwrap_or_else(|| satir_kaniti(&satirlar, s));
        let mut b = kural.bulgu(yol, kanit).satirda(s).rol_ile(rol);
        if let Some(g) = ozel_guven {
            b = b.guvenle(g);
        }
        if let Some(p) = ozel_puan {
            b = b.puanla(p);
        }
        cikis.push(b);
    };

    if b_dotnet && dil == Dil::Cs {
        // 1. Döngü içi string +=
        static R_STR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"\b\w+\s*\+=\s*(?:\$?@?"|[\w\.]+\.ToString\s*\()"#).unwrap());
        for hit in R_STR.find_iter(&m.kod) {
            if maske::dongu_icinde_mi(&donguler, hit.start()) {
                ekle_tam(&CS_STRING_CONCAT_LOOP, hit.start(), None, None, None);
            }
        }
        // 2. new HttpClient() veya C# 9+ target-typed `HttpClient X = new()`
        static R_HTTP: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"\bnew\s+HttpClient\s*\(|\bHttpClient\s+\w+\s*(?:\{[^}\n]*\}\s*)?=\s*new\s*\(").unwrap()
        });
        for hit in R_HTTP.find_iter(&m.yapi) {
            let s = satir_no(ham, hit.start());
            let satir = satirlar.get(s.saturating_sub(1)).copied().unwrap_or("");
            if !satir.contains("static ") && !satir.contains("SocketsHttpHandler") {
                ekle_tam(&CS_HTTPCLIENT_NEW, hit.start(), None, None, None);
            }
        }
        // 3. IDisposable using olmadan
        static R_DISP: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?m)^[ \t]*(?:var|FileStream|MemoryStream|StreamReader|StreamWriter|SqlConnection|SqlCommand|SqliteConnection|NpgsqlConnection|Bitmap|Graphics)\s+\w+\s*=\s*new\s+(?:FileStream|MemoryStream|StreamReader|StreamWriter|SqlConnection|SqlCommand|SqliteConnection|NpgsqlConnection|Bitmap|Graphics)\s*\(").unwrap()
        });
        for hit in R_DISP.find_iter(&m.yapi) {
            let parca = hit.as_str();
            if !parca.contains("using ") {
                ekle_tam(&CS_UNDISPOSED_RES, hit.start(), None, None, None);
            }
        }
        // 4. Döngü içi büyük dizi ayırma (LOH / GC baskısı)
        static R_ARR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bnew\s+(?:byte|char|int|double|float)\s*\[\s*([^\]]+)\s*\]").unwrap());
        for cap in R_ARR.captures_iter(&m.yapi) {
            let full = cap.get(0).unwrap();
            let boy = cap[1].trim();
            let buyuk_sabit = boy.replace('_', "").parse::<usize>().is_ok_and(|n| n >= 1024);
            let dinamik = !boy.chars().all(|c| c.is_ascii_digit() || c == '_');
            if maske::dongu_icinde_mi(&donguler, full.start()) && (buyuk_sabit || dinamik) {
                ekle_tam(&CS_LOH_LOOP_ALLOC, full.start(), None, None, None);
            }
        }
        // 5. GC.Collect()
        static R_GC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bGC\.Collect\s*\(").unwrap());
        for hit in R_GC.find_iter(&m.yapi) {
            ekle_tam(&CS_GC_COLLECT, hit.start(), None, None, None);
        }
        // 6. ArrayList / Hashtable boxing
        static R_BOX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bnew\s+(?:ArrayList|Hashtable)\s*\(").unwrap());
        for hit in R_BOX.find_iter(&m.yapi) {
            ekle_tam(&CS_BOXING_COLLECTION, hit.start(), None, None, None);
        }
        // 7. Erken ToList / AsEnumerable sonrası Where / Take / First / Count
        static R_EF: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"\.(?:ToList|ToListAsync|ToArray|AsEnumerable)\s*\([^)]*\)\s*\.(?:Where|Take|Skip|First|FirstOrDefault|Single|Count|Any)\s*\(").unwrap()
        });
        for hit in R_EF.find_iter(&m.yapi) {
            ekle_tam(&CS_EF_PREMATURE_TOLIST, hit.start(), None, None, None);
        }
        // 8. Static sınırsız koleksiyon
        static R_STAT: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"\bstatic\s+(?:readonly\s+)?(?:Dictionary|ConcurrentDictionary|List|HashSet|Queue)<[^>]+>\s+\w+\s*=\s*new\b").unwrap()
        });
        for hit in R_STAT.find_iter(&m.yapi) {
            if !ham.contains("MemoryCache") && !ham.contains("Remove(") && !ham.contains("TryRemove(") && !ham.contains("Clear(") {
                ekle_tam(&CS_STATIC_UNBOUNDED, hit.start(), None, None, None);
            }
        }
        // 9. Küçük salt-okunur class -> readonly record struct önerisi (stack vs heap)
        static R_SMALL_CLASS: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"\bpublic\s+(?:sealed\s+)?class\s+([A-Z]\w*)\s*\{").unwrap()
        });
        let ayrac = maske::ayraclar(&m.yapi);
        for cap in R_SMALL_CLASS.captures_iter(&m.yapi) {
            let full = cap.get(0).unwrap();
            let ac = full.end() - 1;
            if let Some(&kapa) = ayrac.get(&ac) {
                let govde = &m.yapi[ac + 1..kapa];
                let prop_say = govde.matches("{ get;").count() + govde.matches("{ get; init; }").count();
                let metot_yok = !govde.contains('(') && !govde.contains("virtual ") && !govde.contains("set;");
                let sadece_deger = !govde.contains("List<") && !govde.contains("Dictionary<") && !govde.contains("string");
                if (2..=4).contains(&prop_say) && metot_yok && sadece_deger && govde.len() < 420 {
                    ekle_tam(&CS_DTO_RECORD_STRUCT, full.start(), Some(format!("class {} ({prop_say} salt-okunur değer alanı — readonly record struct adayı)", &cap[1])), None, None);
                }
            }
        }
    }

    if b_js && matches!(dil, Dil::Js | Dil::Html) {
        // 1. Modül seviyesi sınırsız Map/Set/Array cache
        static R_CACHE: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?m)^(?:const|let|var)\s+(\w*(?:cache|store|history|buffer|items|logs|records|sessions)\w*)\s*=\s*(?:new\s+(?:Map|Set)\s*\(\)|\[\s*\])").unwrap()
        });
        for cap in R_CACHE.captures_iter(&m.yapi) {
            let ad = &cap[1];
            let temizlik_var = m.yapi.contains(&format!("{ad}.delete("))
                || m.yapi.contains(&format!("{ad}.clear("))
                || m.yapi.contains(&format!("{ad}.shift("))
                || m.yapi.contains(&format!("{ad}.splice("))
                || m.yapi.contains(&format!("{ad}.slice("));
            if !temizlik_var {
                ekle_tam(&JS_UNBOUNDED_CACHE, cap.get(0).unwrap().start(), None, None, None);
            }
        }
        // 2. Temizlenmeyen setInterval — süreç ömürlü tekil üst düzey zamanlayıcı (heartbeat) ayrımı
        static R_INT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bsetInterval\s*\(").unwrap());
        if !m.yapi.contains("clearInterval") {
            let mut derinlik_harita = Vec::with_capacity(m.yapi.len());
            let mut d_say = 0usize;
            for b in m.yapi.bytes() {
                if b == b'{' { d_say += 1; } else if b == b'}' { d_say = d_say.saturating_sub(1); }
                derinlik_harita.push(d_say);
            }
            for hit in R_INT.find_iter(&m.yapi) {
                let d_seviye = derinlik_harita.get(hit.start()).copied().unwrap_or(0);
                let s = satir_no(ham, hit.start());
                if d_seviye == 0 {
                    ekle_tam(
                        &JS_EVENT_TIMER_LEAK,
                        hit.start(),
                        Some(format!("Modül kökü tekil zamanlayıcı (süreç ömürlü olabilir): {}", satir_kaniti(&satirlar, s))),
                        Some("inceleme"),
                        Some(4.2),
                    );
                } else {
                    let g = if rol == DosyaRolu::Sunucu { "kesin" } else { "inceleme" };
                    ekle_tam(&JS_EVENT_TIMER_LEAK, hit.start(), None, Some(g), None);
                }
            }
        }
        // 3. Büyük veri dosyası readFile/readFileSync (csv/log/jsonl/ndjson/parquet/zip)
        static R_RF: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r#"(?i)\breadFile(?:Sync)?\s*\([^)]*\.(?:csv|log|jsonl|ndjson|tsv|zip|mp4|wav|bin)['"`]"#).unwrap()
        });
        for hit in R_RF.find_iter(&m.kod) {
            ekle_tam(&JS_READFILE_RAM, hit.start(), None, None, None);
        }
        // 4. Döngü içi JSON.parse(JSON.stringify(...))
        static R_JCLONE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bJSON\.parse\s*\(\s*JSON\.stringify\s*\(").unwrap());
        for hit in R_JCLONE.find_iter(&m.yapi) {
            if maske::dongu_icinde_mi(&donguler, hit.start()) {
                ekle_tam(&JS_JSON_DEEP_CLONE, hit.start(), None, None, None);
            }
        }
    }

    if b_sistem {
        if dil == Dil::Rust && rol != DosyaRolu::AracBetik {
            static R_CLONE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.(?:clone|to_string|to_owned)\s*\(\s*\)").unwrap());
            let mut dongu_say = 0usize;
            for hit in R_CLONE.find_iter(&m.yapi) {
                if maske::dongu_icinde_mi(&donguler, hit.start()) {
                    dongu_say += 1;
                    if dongu_say <= 4 {
                        ekle_tam(&RUST_CLONE_LOOP, hit.start(), None, None, None);
                    }
                }
            }
        }
        if dil == Dil::Py {
            // with olmadan open(...)
            static R_OPEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^[ \t]*\w+\s*=\s*open\s*\(").unwrap());
            for hit in R_OPEN.find_iter(&m.yapi) {
                ekle_tam(&PY_UNCLOSED_FILE, hit.start(), None, None, None);
            }
            // def f(x=[]) / def f(x={})
            static R_MUT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^[ \t]*(?:async\s+)?def\s+\w+\s*\([^)]*=\s*(?:\[\s*\]|\{\s*\})").unwrap());
            for hit in R_MUT.find_iter(&m.yapi) {
                ekle_tam(&PY_MUTABLE_DEFAULT, hit.start(), None, None, None);
            }
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn csharp_bellek_ve_gc_kurallari_yakalanir() {
        let cs = r#"
public class Fiyat { public decimal Deger { get; init; } public long Zaman { get; init; } }
class Servis {
    static Dictionary<string, byte[]> _onbellek = new Dictionary<string, byte[]>();
    void Is(List<int> xs) {
        var client = new HttpClient();
        var fs = new FileStream("a.bin", FileMode.Open);
        string s = "";
        for (int i = 0; i < xs.Count; i++) {
            s += "satir";
            var buf = new byte[100000];
        }
        var d = db.Orders.ToList().Where(x => x.Id > 5);
        GC.Collect();
    }
}
"#;
        let mut l = vec![];
        dosya_tara("Servis.cs", Dil::Cs, cs, true, true, true, &mut l);
        let adlar: Vec<&str> = l.iter().map(|b| b.kural.as_str()).collect();
        for beklenen in [
            "mem-cs-stack-vs-heap", "mem-cs-static-cache", "mem-cs-httpclient-new",
            "mem-cs-undisposed", "mem-cs-string-loop", "mem-cs-loh-loop",
            "mem-cs-premature-tolist", "mem-cs-gc-collect",
        ] {
            assert!(adlar.contains(&beklenen), "eksik kural: {beklenen} -> {adlar:?}");
        }
    }

    #[test]
    fn js_ve_py_kurallari_ve_yoksay_calisir() {
        let js = "const cache = new Map();\nsetInterval(() => cache.set(Date.now(), 1), 1000);\n// kalite:yoksay\nfor (const x of arr) { const c = JSON.parse(JSON.stringify(x)); }\n";
        let mut l = vec![];
        dosya_tara("app.js", Dil::Js, js, true, true, true, &mut l);
        assert!(l.iter().any(|b| b.kural == "mem-js-unbounded-cache"));
        assert!(l.iter().any(|b| b.kural == "mem-js-listener-leak"));
        assert!(!l.iter().any(|b| b.kural == "mem-js-json-clone"));

        let py = "def ekle(a, liste=[]):\n    f = open('a.txt')\n    return liste\n";
        let mut lp = vec![];
        dosya_tara("m.py", Dil::Py, py, true, true, true, &mut lp);
        assert!(lp.iter().any(|b| b.kural == "mem-py-mutable-default"));
        assert!(lp.iter().any(|b| b.kural == "mem-py-unclosed-file"));
    }
}
