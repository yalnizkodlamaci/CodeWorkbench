//! Depolama, SQLite/SQL, JSON Disk Yazma ve Bulut Dayanıklılığı Tarayıcısı.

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

kural!(STR_JSON_NON_ATOMIC, "str-json-non-atomic", "STR", "SQLITE", 8.0,
    "Doğrudan `.json` dosyasına ham yazma — elektrik/çökme anında dosya bozulur",
    "`writeFileSync('veri.json', ...)` veya `File.WriteAllText('veri.json', ...)` dosyanın üzerine doğrudan yazar. Yazma yarıda kesilirse JSON sıfırlanır veya bozulur; eşzamanlı iki istek birbirinin verisini ezer.",
    "Sık güncellenen durum/veri için SQLite (WAL modu) veya veritabanı kullan. Mutlaka JSON gerekiyorsa atomik yaz: geçici `.tmp` dosyasına yaz -> `fsync` -> `rename` ile hedefi değiştir.");

kural!(STR_JSON_IN_HOT_PATH, "str-json-loop-or-handler", "STR", "SQLITE", 7.8,
    "Döngü veya istek işleyici içinde JSON dosyası yazılıyor (I/O darboğazı)",
    "Her döngü adımında veya HTTP isteğinde tüm JSON dosyasını baştan serileştirip diske yazmak disk G/Ç kuyruğunu kilitler ve saniyedeki işlem kapasitesini çökertir.",
    "Veriyi bellekte kuyruklayıp SQLite transaction içine toplu yaz veya PostgreSQL/SQLite WAL tablosu kullan.");

kural!(STR_SQLITE_NO_WAL, "str-sqlite-no-wal", "STR", "SQLITE", 6.8,
    "SQLite bağlantısında `PRAGMA journal_mode = WAL` ve `busy_timeout` eksik",
    "Varsayılan rollback journal modunda tek bir yazma işlemi tüm okuyucuları bloklar ve eşzamanlı erişimde `SQLITE_BUSY (database is locked)` hatası üretir.",
    "Veritabanı açılışında `PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL; PRAGMA busy_timeout = 5000;` çalıştır.");

kural!(STR_SQL_SELECT_STAR, "str-sql-select-star", "STR", "MS-WAF", 4.8,
    "`SELECT *` sorgusu — gereksiz ağ/RAM aktarımı ve şema kırılganlığı",
    "`SELECT *` büyük metin/BLOB sütunlarını bile çekerek bellek ve ağ bandını şişirir, kapsayan indekslerin (covering index) kullanılmasını engeller.",
    "Yalnızca ihtiyaç duyulan sütunları açıkça yaz (`SELECT id, ad, durum FROM ...`).");

kural!(STR_SQL_NO_LIMIT, "str-sql-no-limit", "STR", "MS-WAF", 6.2,
    "Koşulsuz/sınırsız `SELECT` sorgusu (`LIMIT`/`TOP` yok)",
    "Satır sınırı (`LIMIT`, `TOP`, `FETCH FIRST`) olmayan listeleme sorguları tablo büyüdükçe tüm veriyi RAM'e yığarak uygulamayı yavaşlatır veya OOM'a sokar.",
    "Sayfalama (`LIMIT ? OFFSET ?` veya keyset `WHERE id < ? LIMIT 50`) ekle.");

kural!(STR_N_PLUS_ONE_DB, "str-db-n-plus-one", "STR", "MS-WAF", 8.4,
    "Döngü içinde veritabanı sorgusu — N+1 sorgu problemi",
    "Döngünün her turunda ayrı `SELECT`/`query`/`FindAsync` çalıştırmak 1.000 kayıt için 1.001 ağ gidiş-gelişi (round-trip) oluşturur ve veritabanını kilitler.",
    "Kayıtları döngü dışında tek bir `WHERE id IN (...)` veya `JOIN` / EF Core `.Include()` sorgusuyla toplu çek.");

kural!(STR_MULTI_WRITE_NO_TX, "str-db-no-transaction", "STR", "SQLITE", 7.1,
    "Döngü içinde transaction olmadan çoklu INSERT/UPDATE yazımı",
    "Transaction dışındaki her SQLite/SQL `INSERT`/`UPDATE` ayrı bir disk `fsync` yapar (saniyede ~50 satırla sınırlı kalır ve yarıda kesilirse veri tutarsızlaşır).",
    "Tüm toplu yazmayı tek bir `BEGIN TRANSACTION ... COMMIT` (veya batch `INSERT`) bloğu içine al.");

kural!(CLD_EPHEMERAL_DISK, "cld-ephemeral-disk", "CLD", "12-FACTOR", 7.9,
    "Bulut/konteyner projesinde yerel diske kalıcı veri yazılıyor (yeniden başlatmada silinir)",
    "Dockerfile/Wrangler/Cloud Run/Railway gibi bulut ortamlarında konteyner dosya sistemi geçicidir (ephemeral). Yerel `.json`/`.db`/upload dosyaları her deploy veya yeniden başlatmada kaybolur.",
    "Kalıcı veriyi yönetilen veritabanına (PostgreSQL/D1/Firestore) ve dosyaları bulut nesne depolamasına (S3 / Cloudflare R2 / Azure Blob / GCS) ya da kalıcı volume'a kaydet.");

kural!(CLD_NO_GRACEFUL_SHUTDOWN, "cld-no-graceful-shutdown", "CLD", "SRE", 6.7,
    "Sunucu giriş dosyasında zarif kapanış (`SIGTERM`/`SIGINT`) işleyicisi yok",
    "Konteyner veya işletim sistemi süreci durdururken `SIGTERM` dinlenmezse açık HTTP istekleri yarıda kesilir ve bekleyen veritabanı/disk yazmaları bozulabilir.",
    "`SIGTERM` ve `SIGINT` sinyallerini yakalayıp yeni bağlantıları kapat, devam eden istekleri bitir ve DB bağlantısını temiz kapat.");

kural!(CLD_LOCALHOST_PROD, "cld-hardcoded-localhost", "CLD", "12-FACTOR", 5.9,
    "Kod/yapılandırmada ortam değişkeni olmadan sabit `localhost` / `127.0.0.1` bağlantısı",
    "Bağlantı adresini `process.env` / `IConfiguration` yerine koda sabit `localhost` yazmak başka makinede veya buluta çıktığında servisin çökmesine yol açar.",
    "Adresi ortam değişkeninden oku (`process.env.API_URL ?? 'http://localhost:3000'`) ve başlangıçta eksikse fail-fast hata ver.");

pub fn kurallar() -> Vec<&'static Kural> {
    vec![
        &STR_JSON_NON_ATOMIC, &STR_JSON_IN_HOT_PATH, &STR_SQLITE_NO_WAL, &STR_SQL_SELECT_STAR,
        &STR_SQL_NO_LIMIT, &STR_N_PLUS_ONE_DB, &STR_MULTI_WRITE_NO_TX, &CLD_EPHEMERAL_DISK,
        &CLD_NO_GRACEFUL_SHUTDOWN, &CLD_LOCALHOST_PROD,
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
    let (b_json, b_sql, b_bulut) = (aktif("json"), aktif("sql"), aktif("bulut"));

    let bulut_projesi = dosyalar.iter().any(|d| {
        let ad = d.goreli.rsplit('/').next().unwrap_or("").to_ascii_lowercase();
        ad == "dockerfile" || ad.starts_with("dockerfile.") || ad == "docker-compose.yml" || ad == "docker-compose.yaml"
            || ad == "wrangler.toml" || ad == "wrangler.jsonc" || ad == "vercel.json" || ad == "fly.toml" || ad == "firebase.json"
    });
    let bulut_depolama_var = dosyalar.iter().any(|d| d.goreli.ends_with("package.json") || d.goreli.ends_with(".csproj") || d.goreli.ends_with("requirements.txt"))
        && dosyalar.iter().filter(|d| d.goreli.ends_with("package.json") || d.goreli.ends_with(".csproj") || d.goreli.ends_with("requirements.txt")).any(|d| {
            dosya::metin_oku(&d.yol).is_some_and(|m| {
                let k = m.to_ascii_lowercase();
                k.contains("aws-sdk") || k.contains("@aws-sdk/client-s3") || k.contains("azure.storage")
                    || k.contains("@google-cloud/storage") || k.contains("firebase") || k.contains("supabase")
                    || k.contains("boto3") || k.contains("pg") || k.contains("npgsql") || k.contains("mongoose")
            })
        });

    let mut bulgular = Vec::new();
    let (mut taranan, mut atlanan_test, mut atlanan_vendor, mut buyuk, mut toplam_satir) = (0usize, 0usize, 0usize, 0usize, 0usize);

    for (idx, d) in dosyalar.iter().enumerate() {
        if b.durdu() {
            return Err(crate::hata::Hata::iptal());
        }
        if idx % 80 == 0 {
            b.bildir(json!({ "adim": format!("Depolama & Bulut taranıyor ({}/{})", idx + 1, dosyalar.len()) }));
        }
        if bellek.dosya_atlandi_mi(&d.goreli) {
            continue;
        }
        if !i.testler && dosya::test_mi(&d.goreli) {
            atlanan_test += 1;
            continue;
        }
        let Some(dil) = maske::dil(&d.goreli) else { continue };
        if dil == Dil::Ayar {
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
        dosya_tara(&d.goreli, dil, &ham, bulut_projesi, bulut_depolama_var, b_json, b_sql, b_bulut, &mut bulgular);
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

#[allow(clippy::too_many_arguments)]
pub fn dosya_tara(
    yol: &str,
    dil: Dil,
    ham: &str,
    bulut_projesi: bool,
    bulut_depolama_var: bool,
    b_json: bool,
    b_sql: bool,
    b_bulut: bool,
    cikis: &mut Vec<Bulgu>,
) {
    let m = maske::maskele(ham, dil);
    let satirlar: Vec<&str> = ham.lines().collect();
    let donguler = maske::dongu_bloklari(&m.yapi, dil);
    let rol = baglam::dosya_rolu(yol, dil, ham);

    let mut ekle = |kural: &Kural, bayt: usize, ozel: Option<String>| {
        let s = satir_no(ham, bayt);
        if yoksayildi_mi(&satirlar, s, kural.ad) {
            return;
        }
        let kanit = ozel.unwrap_or_else(|| satir_kaniti(&satirlar, s));
        cikis.push(kural.bulgu(yol, kanit).satirda(s).rol_ile(rol));
    };

    if b_json && rol != DosyaRolu::AracBetik {
        static R_JSON_W: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r#"(?i)(?:writeFileSync|writeFile|File\.WriteAllText(?:Async)?|json\.dump|std::fs::write)\s*\([^;\n]{0,180}(?:\.json\b|JSON\.stringify|JsonSerializer\.Serialize)"#).unwrap()
        });
        let atomik_var = m.kod.contains("renameSync") || m.kod.contains("fs.rename") || m.kod.contains("File.Replace") || m.kod.contains("File.Move") || m.kod.contains(".tmp") || m.kod.contains("os.replace");
        for hit in R_JSON_W.find_iter(&m.kod) {
            if !atomik_var {
                ekle(&STR_JSON_NON_ATOMIC, hit.start(), None);
            }
            if maske::dongu_icinde_mi(&donguler, hit.start()) {
                ekle(&STR_JSON_IN_HOT_PATH, hit.start(), None);
            }
        }
    }

    if b_sql {
        // 1. SQLite açılışı ama WAL yok
        static R_SQLITE: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?i)\b(?:new\s+Database|sqlite3\.connect|SqliteConnection|rusqlite::Connection::open|better-sqlite3)\b").unwrap()
        });
        if let Some(hit) = R_SQLITE.find(&m.kod) {
            let k = m.kod.to_ascii_lowercase();
            if !k.contains("journal_mode") && !k.contains("wal") && !k.contains(":memory:") {
                ekle(&STR_SQLITE_NO_WAL, hit.start(), None);
            }
        }
        // 2. SELECT *
        static R_STAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bSELECT\s+\*\s+FROM\s+\w+").unwrap());
        for hit in R_STAR.find_iter(&m.kod) {
            ekle(&STR_SQL_SELECT_STAR, hit.start(), None);
        }
        // 3. SELECT ... FROM tablo (WHERE/LIMIT/TOP/COUNT olmadan tam tablo taraması)
        static R_NOLIM: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r#"(?i)['"`]\s*SELECT\s+[^'"`\n]{1,100}\bFROM\s+\w+(?:\s+ORDER\s+BY\s+[^'"`\n]{1,50})?\s*;?\s*['"`]"#).unwrap()
        });
        for hit in R_NOLIM.find_iter(&m.kod) {
            let u = hit.as_str().to_ascii_uppercase();
            let toplama = ["COUNT(", "SUM(", "AVG(", "MIN(", "MAX("].iter().any(|k| u.contains(k));
            if !toplama && !u.contains("LIMIT ") && !u.contains("TOP ") && !u.contains("FETCH ") && !u.contains("WHERE ") {
                ekle(&STR_SQL_NO_LIMIT, hit.start(), None);
            }
        }
        // 4. Döngü içi DB sorgusu (N+1)
        static R_DB_Q: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"\.(?:query|execute|prepare|findOne|findUnique|findFirst|FindAsync|FirstOrDefaultAsync|SingleOrDefaultAsync|ExecuteReader|ExecuteScalar|QueryFirst|QueryAsync)\s*\(").unwrap()
        });
        for hit in R_DB_Q.find_iter(&m.yapi) {
            if maske::dongu_icinde_mi(&donguler, hit.start()) {
                ekle(&STR_N_PLUS_ONE_DB, hit.start(), None);
            }
        }
        // 5. Döngü içi transaction olmadan INSERT/UPDATE
        static R_DB_W: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r#"(?i)(?:INSERT\s+INTO|UPDATE\s+\w+\s+SET|\.SaveChanges(?:Async)?\s*\()"#).unwrap()
        });
        let tx_var = {
            let k = m.kod.to_ascii_lowercase();
            k.contains("transaction") || k.contains("begin immediate") || k.contains("begin;")
        };
        if !tx_var {
            for hit in R_DB_W.find_iter(&m.kod) {
                if maske::dongu_icinde_mi(&donguler, hit.start()) {
                    ekle(&STR_MULTI_WRITE_NO_TX, hit.start(), None);
                }
            }
        }
    }

    if b_bulut {
        // 1. Bulut/konteyner projesinde yerel diske kalıcı veri yazımı
        if bulut_projesi && !bulut_depolama_var {
            static R_LOCAL_STORE: LazyLock<Regex> = LazyLock::new(|| {
                Regex::new(r#"(?i)(?:writeFile|appendFile|File\.WriteAll|sqlite3\.connect|new\s+Database)\s*\(\s*['"`](?:\./|uploads/|data/|db/|/tmp/)"#).unwrap()
            });
            for hit in R_LOCAL_STORE.find_iter(&m.kod) {
                ekle(&CLD_EPHEMERAL_DISK, hit.start(), None);
            }
        }
        // 2. Sunucu dinleyicisinde SIGTERM / graceful shutdown eksikliği
        static R_LISTEN: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"\b(?:app|server|httpServer)\.listen\s*\(|\buvicorn\.run\s*\(|\bapp\.Run\s*\(\s*\)").unwrap()
        });
        if let Some(hit) = R_LISTEN.find(&m.yapi) {
            let k = m.kod.to_ascii_lowercase();
            let zarif_var = k.contains("sigterm") || k.contains("sigint") || k.contains("applicationstopping") || k.contains("graceful") || k.contains("ctrl_c");
            if !zarif_var {
                ekle(&CLD_NO_GRACEFUL_SHUTDOWN, hit.start(), None);
            }
        }
        // 3. Hardcoded localhost (ortam değişkeni fallback olmadan; UI placeholder/varsayılan form örneği hariç)
        if rol != DosyaRolu::OnYuz && rol != DosyaRolu::AracBetik {
            static R_LH: LazyLock<Regex> = LazyLock::new(|| {
                Regex::new(r#"['"`]https?://(?:localhost|127\.0\.0\.1):\d+[^'"`\n]*['"`]"#).unwrap()
            });
            for hit in R_LH.find_iter(&m.kod) {
                let s = satir_no(ham, hit.start());
                let satir = satirlar.get(s.saturating_sub(1)).copied().unwrap_or("");
                let k = satir.to_ascii_lowercase();
                if !k.contains("env") && !satir.contains("||") && !satir.contains("??")
                    && !k.contains("default") && !k.contains("fallback")
                    && !k.contains("placeholder") && !k.contains("varsayilan") && !k.contains("ornek")
                {
                    ekle(&CLD_LOCALHOST_PROD, hit.start(), None);
                }
            }
        }
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn json_sql_ve_bulut_kurallari_yakalanir() {
        let js = r#"
const db = new Database('./data/app.db');
const hepsi = db.prepare('SELECT * FROM users').all();
for (const u of hepsi) {
  const detay = await db.query('SELECT id FROM orders');
  fs.writeFileSync('./data/state.json', JSON.stringify(detay));
}
app.listen(3000);
const api = 'http://localhost:8080/v1';
"#;
        let mut l = vec![];
        dosya_tara("server.js", Dil::Js, js, true, false, true, true, true, &mut l);
        let adlar: Vec<&str> = l.iter().map(|b| b.kural.as_str()).collect();
        for beklenen in [
            "str-sqlite-no-wal", "str-sql-select-star", "str-sql-no-limit",
            "str-db-n-plus-one", "str-json-non-atomic", "str-json-loop-or-handler",
            "cld-ephemeral-disk", "cld-no-graceful-shutdown", "cld-hardcoded-localhost",
        ] {
            assert!(adlar.contains(&beklenen), "eksik: {beklenen} -> {adlar:?}");
        }
    }
}
