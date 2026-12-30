//! Async / Eşzamanlılık ve Algoritmik Karmaşıklık (O(n^2) / O(n^3)) Mühendislik Tarayıcısı.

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

/* ---------- ASYNC & EŞZAMANLILIK ---------- */

kural!(ASY_CS_ASYNC_VOID, "asy-cs-async-void", "ASY", "DOTNET-GC", 8.6,
    "`async void` metot — yakalanamayan istisna süreci çökertir",
    "`async void` metotlar `await` edilemez ve içlerindeki istisnalar `try/catch` ile yakalanamaz; doğrudan SynchronizationContext'e düşerek tüm uygulamayı düşürür.",
    "UI olay işleyicisi değilse dönüş tipini `async Task` yap. Olay işleyicisinde ise tüm gövdeyi `try/catch` ile sar.");

kural!(ASY_CS_SYNC_OVER_ASYNC, "asy-cs-sync-over-async", "ASY", "MS-WAF", 9.1,
    "Asenkron görev üzerinde `.Result` / `.Wait()` bloklaması (Deadlock & Thread-Pool boğulması)",
    "`.Result`, `.Wait()` veya `.GetAwaiter().GetResult()` çağırmak iş parçacığını bloklar; ASP.NET/UI bağlamında kilitlenme (deadlock), yüksek eşzamanlılıkta thread-pool açlığı yaratır.",
    "Çağrı zincirini uçtan uca `await` ile asenkron hâle getir (`async Task` -> `await`).");

kural!(ASY_AWAIT_IN_LOOP, "asy-await-in-loop", "ASY", "NODE-BP", 7.3,
    "Döngü içinde sıralı `await` — N kat gecikme (paralellik kaybı)",
    "Bağımsız ağ veya G/Ç işlemlerini döngü içinde tek tek `await` etmek her isteği bir öncekinin bitmesini beklemeye zorlar (100 istek x 50ms = 5 saniye).",
    "Bağımsız çağrıları eşzamanlılık sınırı (ör. `Promise.all` / p-limit / `Task.WhenAll` / `SemaphoreSlim` / `tokio::JoinSet`) ile paralel çalıştır.");

kural!(ASY_HTTP_NO_TIMEOUT, "asy-http-no-timeout", "ASY", "SRE", 7.8,
    "Dış HTTP çağrısında zaman aşımı (`timeout` / `AbortSignal`) yok",
    "Zaman aşımı tanımlanmayan `fetch()`, `axios`, `requests.get()` çağrıları karşı sunucu yanıt vermezse sonsuza kadar asılı kalıp bağlantı havuzunu tüketir.",
    "JS'de `{ signal: AbortSignal.timeout(8000) }`, Python'da `timeout=8`, C#'da `CancellationToken` / `HttpClient.Timeout` tanımla.");

kural!(ASY_SYNC_IO_BLOCK, "asy-sync-io-block", "ASY", "NODE-BP", 7.5,
    "Event loop / async akışı bloklayan senkron I/O veya `Thread.Sleep`",
    "Node.js'de `fs.readFileSync`/`execSync` veya C#/Python async kodda `Thread.Sleep`/`time.sleep` tüm eşzamanlı kullanıcı isteklerini dondurur.",
    "Node'da `fs.promises` / `execFile`, C#'da `await Task.Delay(...)`, Python'da `await asyncio.sleep(...)` kullan.");

kural!(ASY_UNHANDLED_PROMISE, "asy-floating-promise", "ASY", "NODE-BP", 6.4,
    "`.then(...)` zincirinde `.catch(...)` hata yakalayıcısı eksik",
    "Hata yakalayıcısı olmayan Promise reddedildiğinde Node.js 18+ doğrudan süreci sonlandırır (`UnhandledPromiseRejection`) veya sessizce boşa düşer.",
    "Zincire `.catch(err => ...)` ekle ya da `try { await ... } catch (err) { ... }` kullan.");

/* ---------- ALGORİTMA & KARMAŞIKLIK (O(n^2) / O(n^3)) ---------- */

kural!(ALG_NESTED_LOOP_N2, "alg-nested-loop-n2", "ALG", "ALGO", 6.6,
    "İç içe döngü — O(n^2) karmaşıklık riski",
    "İki dinamik koleksiyon üzerinde iç içe döngü kurmak veri 10 kat büyüdüğünde işlem süresini 100 katına çıkarır (10.000 x 10.000 = 100 milyon adım).",
    "İç döngü eşleştirme/arama yapıyorsa önceden `Map`/`Dictionary`/`HashMap` ya da `Set`/`HashSet` kurup karmaşıklığı O(n)'e düşür.");

kural!(ALG_NESTED_LOOP_N3, "alg-nested-loop-n3", "ALG", "ALGO", 8.5,
    "Üçlü iç içe döngü — O(n^3) patlama riski",
    "3 veya daha derin iç içe döngü birkaç yüz elemanla bile saniyelerce CPU kilitlemesine yol açar.",
    "Veriyi önceden indeksle (hash map / prefix sum / sıralı iki işaretçi) veya algoritmayı alt problemlere bölerek O(n^2) / O(n log n) düzeyine indir.");

kural!(ALG_LOOKUP_IN_LOOP, "alg-lookup-in-loop", "ALG", "ALGO", 7.4,
    "Döngü içinde doğrusal arama (`.includes`/`.find`/`.indexOf`/`.Contains`) — gizli O(n^2)",
    "Bir döngünün her adımında dizi/liste üzerinde `.includes()`, `.find()`, `.filter()`, `.indexOf()` veya `.Contains()` çağırmak görünmez bir O(n^2) döngüsü oluşturur.",
    "Döngüden önce bir kez `new Set(dizi)` / `new Map(...)` / `HashSet<T>` / `Dictionary<K,V>` oluşturup döngü içinde O(1) `.has()` / `.Contains()` kullan.");

kural!(ALG_REGEX_IN_LOOP, "alg-regex-in-loop", "ALG", "ALGO", 6.5,
    "Döngü içinde her adımda Regex derleme (`new RegExp` / `Regex::new` / `re.compile`)",
    "Düzenli ifadeyi döngü gövdesinde yeniden derlemek her yinelemede sonlu durum makinesini baştan kurar ve hem CPU hem bellek harcar.",
    "Regex nesnesini döngü dışında (veya `static LazyLock<Regex>` / `RegexOptions.Compiled` / modül sabiti olarak) yalnızca bir kez derle.");

kural!(ALG_SHIFT_IN_LOOP, "alg-shift-in-loop", "ALG", "ALGO", 6.8,
    "Döngü içinde dizi başına ekleme/silme (`shift`/`unshift`/`insert(0)`/`RemoveAt(0)`) — O(n^2)",
    "Dinamik dizinin başından eleman silmek veya başına eklemek kalan tüm elemanları bellekte sola/sağa kaydırır (O(n) x n = O(n^2)).",
    "Kuyruk gerekiyorsa `Queue<T>` / `collections.deque` / `VecDeque` kullan; aksi halde sona `.push()` ekleyip sonda tek kez `.reverse()` yap.");

kural!(ALG_SORT_IN_LOOP, "alg-sort-in-loop", "ALG", "ALGO", 7.2,
    "Döngü içinde tekrarlı sıralama (`.sort()` / `OrderBy()`) — O(n^2 log n)",
    "Her döngü adımında koleksiyonu baştan sıralamak yüksek CPU tüketimine neden olur.",
    "Sıralamayı döngü dışına taşı; sürekli en küçük/en büyük eleman gerekiyorsa ikili yığın (PriorityQueue / heap) kullan.");

pub fn kurallar() -> Vec<&'static Kural> {
    vec![
        &ASY_CS_ASYNC_VOID, &ASY_CS_SYNC_OVER_ASYNC, &ASY_AWAIT_IN_LOOP, &ASY_HTTP_NO_TIMEOUT,
        &ASY_SYNC_IO_BLOCK, &ASY_UNHANDLED_PROMISE, &ALG_NESTED_LOOP_N2, &ALG_NESTED_LOOP_N3,
        &ALG_LOOKUP_IN_LOOP, &ALG_REGEX_IN_LOOP, &ALG_SHIFT_IN_LOOP, &ALG_SORT_IN_LOOP,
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
    let (b_async, b_algo) = (aktif("async"), aktif("algo"));

    let mut bulgular = Vec::new();
    let (mut taranan, mut atlanan_test, mut atlanan_vendor, mut buyuk, mut toplam_satir) = (0usize, 0usize, 0usize, 0usize, 0usize);

    for (idx, d) in dosyalar.iter().enumerate() {
        if b.durdu() {
            return Err(crate::hata::Hata::iptal());
        }
        if idx % 80 == 0 {
            b.bildir(json!({ "adim": format!("Async & Algoritma taranıyor ({}/{})", idx + 1, dosyalar.len()) }));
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
        dosya_tara(&d.goreli, dil, &ham, b_async, b_algo, &mut bulgular);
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

pub fn dosya_tara(yol: &str, dil: Dil, ham: &str, b_async: bool, b_algo: bool, cikis: &mut Vec<Bulgu>) {
    let m = maske::maskele(ham, dil);
    let satirlar: Vec<&str> = ham.lines().collect();
    let donguler = maske::dongu_bloklari(&m.yapi, dil);
    let rol = baglam::dosya_rolu(yol, dil, ham);

    let mut ekle = |kural: &Kural, bayt: usize, ozel_kanit: Option<String>, ozel_guven: Option<&'static str>, ozel_puan: Option<f64>| {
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

    if b_async {
        if dil == Dil::Cs {
            static R_AV: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\basync\s+void\s+(\w+)\s*\(").unwrap());
            for cap in R_AV.captures_iter(&m.yapi) {
                let ad = &cap[1];
                let s = satir_no(ham, cap.get(0).unwrap().start());
                let satir = satirlar.get(s.saturating_sub(1)).copied().unwrap_or("");
                if !satir.contains("EventArgs") && !ad.ends_with("_Click") && !ad.ends_with("_Load") {
                    ekle(&ASY_CS_ASYNC_VOID, cap.get(0).unwrap().start(), None, None, None);
                }
            }
            static R_SYNC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.(?:Result\b|Wait\s*\(\s*\)|GetAwaiter\s*\(\s*\)\s*\.GetResult\s*\()").unwrap());
            for hit in R_SYNC.find_iter(&m.yapi) {
                ekle(&ASY_CS_SYNC_OVER_ASYNC, hit.start(), None, None, None);
            }
        }

        // Döngü içi sıralı await — protokol gereği sıralı (WebSocket/stream/retry/cursor) ve tek seferlik CLI betikleri hariç
        if matches!(dil, Dil::Js | Dil::Cs | Dil::Py | Dil::Rust) && rol != DosyaRolu::AracBetik {
            static R_AWAIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:\bawait\s+\w+|\.await\b)").unwrap());
            let mut gorulen_dongu = std::collections::HashSet::new();
            for hit in R_AWAIT.find_iter(&m.yapi) {
                if let Some(bl) = donguler.iter().rev().find(|b| hit.start() > b.bas && hit.start() < b.son) {
                    if bl.sirali_zorunlu || bl.sabit_kucuk {
                        continue;
                    }
                    if gorulen_dongu.insert(bl.bas) {
                        let satir = satir_kaniti(&satirlar, satir_no(ham, hit.start()));
                        if !satir.contains("sleep") && !satir.contains("Delay") && !satir.contains("next(") && !satir.contains("recv(") && !satir.contains("ReceiveAsync") {
                            ekle(&ASY_AWAIT_IN_LOOP, hit.start(), None, Some("inceleme"), None);
                        }
                    }
                }
            }
        }

        // HTTP çağrısı timeout eksikliği — tarayıcı içi same-origin `/api/...` çağrıları gürültü oluşturmaz
        if matches!(dil, Dil::Js | Dil::Html) {
            static R_FETCH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(?:fetch|axios\.(?:get|post|put|delete|request))\s*\(").unwrap());
            for hit in R_FETCH.find_iter(&m.yapi) {
                let pencere = baglam::guvenli_dilim(&m.kod, hit.start(), hit.end() + 260);
                if pencere.contains("signal") || pencere.contains("timeout") || pencere.contains("AbortController") {
                    continue;
                }
                let goreli_onyuz = rol == DosyaRolu::OnYuz
                    && (pencere.contains("('/") || pencere.contains("(\"/") || pencere.contains("(`/"));
                if goreli_onyuz {
                    continue;
                }
                if rol == DosyaRolu::AracBetik {
                    ekle(&ASY_HTTP_NO_TIMEOUT, hit.start(), None, Some("inceleme"), Some(4.8));
                } else {
                    ekle(&ASY_HTTP_NO_TIMEOUT, hit.start(), None, None, None);
                }
            }
            // Senkron bloklayıcı I/O — YALNIZCA Sunucu rolünde (CLI/build betiklerinde writeFileSync/execSync normaldir!)
            static R_JS_SYNC: LazyLock<Regex> = LazyLock::new(|| {
                Regex::new(r"\b(?:fs\.)?(?:readFileSync|writeFileSync|execSync|spawnSync|pbkdf2Sync|scryptSync)\s*\(").unwrap()
            });
            if rol == DosyaRolu::Sunucu {
                for hit in R_JS_SYNC.find_iter(&m.yapi) {
                    ekle(&ASY_SYNC_IO_BLOCK, hit.start(), None, None, None);
                }
            }
            // .then(...) catch olmadan — değişkene atanan / return / await edilen ya da 2 argümanlı .then(ok, err) hariç
            static R_THEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.then\s*\(").unwrap());
            for hit in R_THEN.find_iter(&m.yapi) {
                let bolge = baglam::guvenli_dilim(&m.yapi, hit.start(), hit.end() + 260);
                let satir_basi = m.yapi[..hit.start()].rfind('\n').map_or(0, |n| n + 1);
                let oncesi = &m.yapi[satir_basi..hit.start()];
                let saklandi = oncesi.contains("return ")
                    || oncesi.contains("await ")
                    || oncesi.contains(" = ")
                    || oncesi.contains("=> ");
                if !bolge.contains(".catch(") && !saklandi {
                    ekle(&ASY_UNHANDLED_PROMISE, hit.start(), None, Some("inceleme"), None);
                }
            }
        }
        if dil == Dil::Py {
            static R_REQ: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\brequests\.(?:get|post|put|delete|patch|head|request)\s*\(").unwrap());
            for hit in R_REQ.find_iter(&m.kod) {
                if !baglam::guvenli_dilim(&m.kod, hit.start(), hit.end() + 180).contains("timeout") {
                    let g = if rol == DosyaRolu::AracBetik { Some("inceleme") } else { None };
                    ekle(&ASY_HTTP_NO_TIMEOUT, hit.start(), None, g, None);
                }
            }
            if m.yapi.contains("async def ") {
                static R_SLEEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\btime\.sleep\s*\(").unwrap());
                for hit in R_SLEEP.find_iter(&m.yapi) {
                    ekle(&ASY_SYNC_IO_BLOCK, hit.start(), None, None, None);
                }
            }
        }
        if dil == Dil::Cs && m.yapi.contains("async ") {
            static R_TSLEEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bThread\.Sleep\s*\(").unwrap());
            for hit in R_TSLEEP.find_iter(&m.yapi) {
                ekle(&ASY_SYNC_IO_BLOCK, hit.start(), None, None, None);
            }
        }
    }

    if b_algo {
        // 1. Dinamik iç içe döngüler (Sabit küçük 16x16x16 / .slice(-1) döngüleri dinamik_derinlik=0 verir!)
        for bl in &donguler {
            if bl.dinamik_derinlik >= 3 {
                let puan = if matches!(rol, DosyaRolu::GrafikOyun | DosyaRolu::AracBetik) { Some(5.8) } else { None };
                ekle(
                    &ALG_NESTED_LOOP_N3,
                    bl.baslik,
                    Some(format!("Dinamik derinlik {} iç içe döngü: {}", bl.dinamik_derinlik, satir_kaniti(&satirlar, satir_no(ham, bl.baslik)))),
                    Some("inceleme"),
                    puan,
                );
            } else if bl.dinamik_derinlik == 2 && !matches!(rol, DosyaRolu::GrafikOyun | DosyaRolu::AracBetik) {
                ekle(&ALG_NESTED_LOOP_N2, bl.baslik, None, Some("inceleme"), None);
            }
        }

        // 2. Döngü içi doğrusal arama — string alt-metin araması (`.includes('x')` / `.Contains("foo")`) ve Set/Map hariç!
        if rol != DosyaRolu::AracBetik {
            static R_LIN: LazyLock<Regex> = LazyLock::new(|| {
                Regex::new(r"\.(?:includes|find|findIndex|indexOf|Contains|IndexOf|FirstOrDefault)\s*\(").unwrap()
            });
            for hit in R_LIN.find_iter(&m.yapi) {
                if maske::dongu_icinde_mi(&donguler, hit.start()) {
                    let s = satir_kaniti(&satirlar, satir_no(ham, hit.start()));
                    // Argüman sabit string/char literali ise (örn. metin.includes('http') veya str.Contains("abc")) dizi O(n^2) değildir!
                    let arg_sonrasi = baglam::guvenli_dilim(&m.kod, hit.end(), hit.end() + 8).trim_start();
                    let metin_arama = arg_sonrasi.starts_with('\'') || arg_sonrasi.starts_with('"') || arg_sonrasi.starts_with('`');
                    let muaf = metin_arama
                        || s.contains("Set(")
                        || s.contains("HashSet")
                        || s.contains("Dictionary")
                        || s.contains("Map(")
                        || (dil == Dil::Rust && (s.contains(".find(") && !s.contains(".iter().find(")));
                    if !muaf {
                        ekle(&ALG_LOOKUP_IN_LOOP, hit.start(), None, Some("inceleme"), None);
                    }
                }
            }
        }

        // 3. Döngü içi Regex derleme (Q2: sabit döngü içinde bile gerçek maliyettir!)
        static R_RE: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"\b(?:new\s+RegExp|new\s+Regex|Regex::new|re\.compile|regexp\.Compile)\s*\(").unwrap()
        });
        for hit in R_RE.find_iter(&m.yapi) {
            if maske::dongu_icinde_mi(&donguler, hit.start()) {
                ekle(&ALG_REGEX_IN_LOOP, hit.start(), None, None, None);
            }
        }

        // 4. Döngü içi dizi başından silme/ekleme
        static R_SHIFT: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"\.(?:shift|unshift)\s*\(|\.(?:insert|RemoveAt)\s*\(\s*0\b").unwrap()
        });
        for hit in R_SHIFT.find_iter(&m.yapi) {
            if maske::dongu_icinde_mi(&donguler, hit.start()) {
                ekle(&ALG_SHIFT_IN_LOOP, hit.start(), None, None, None);
            }
        }

        // 5. Döngü içi sıralama
        static R_SORT: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"\.(?:sort|sort_by|OrderBy|OrderByDescending)\s*\(|\bsorted\s*\(").unwrap()
        });
        for hit in R_SORT.find_iter(&m.yapi) {
            if maske::dongu_icinde_mi(&donguler, hit.start()) {
                ekle(&ALG_SORT_IN_LOOP, hit.start(), None, None, None);
            }
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn async_ve_o_n2_kurallari_calisir() {
        let js = r#"
async function yukle(idler, liste) {
  for (const id of idler) {
    const r = await fetch('/api/' + id);
    if (liste.includes(id)) {
      const rx = new RegExp(id);
      liste.unshift(id);
      liste.sort();
    }
    for (const j of liste) {
      for (const k of liste) {
        console.log(j, k);
      }
    }
  }
}
"#;
        let mut l = vec![];
        dosya_tara("servis.js", Dil::Js, js, true, true, &mut l);
        let adlar: Vec<&str> = l.iter().map(|b| b.kural.as_str()).collect();
        for beklenen in [
            "asy-await-in-loop", "asy-http-no-timeout", "alg-lookup-in-loop",
            "alg-regex-in-loop", "alg-shift-in-loop", "alg-sort-in-loop",
            "alg-nested-loop-n2", "alg-nested-loop-n3",
        ] {
            assert!(adlar.contains(&beklenen), "eksik: {beklenen} -> {adlar:?}");
        }
    }

    #[test]
    fn csharp_async_tuzaklari_yakalanir() {
        let cs = "async void Boz() { var x = GetAsync().Result; Thread.Sleep(100); }\n";
        let mut l = vec![];
        dosya_tara("A.cs", Dil::Cs, cs, true, true, &mut l);
        assert!(l.iter().any(|b| b.kural == "asy-cs-async-void"));
        assert!(l.iter().any(|b| b.kural == "asy-cs-sync-over-async"));
        assert!(l.iter().any(|b| b.kural == "asy-sync-io-block"));
    }
}
