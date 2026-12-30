//! Penceresiz CLI ve MCP kullanımı:
//! - `CodeWorkbench.exe tara <klasör> [--en-az ...] [--hazir] [--json ...] [--sarif ...] [--ai-prompt ...] [--ai-dossier ...]`
//! - `CodeWorkbench.exe mcp`  (Antigravity / Claude Code / Cursor yerel MCP sunucusu)
//! - `CodeWorkbench.exe karar <klasör> <kural> <dosya> <satır> <gerekçe>` (`.codeworkbench.json` geri bildirim hafızası)

use crate::{
    baglam::{ProjeBellek, ProjeKarar},
    dosya,
    hata::{Hata, Sonuc},
    mcp,
    modul::{Baglam, Cekirdek},
    moduller,
    rontgen::{self, MimariRontgen, SaglikOzet},
    surec,
};
use serde_json::{Value, json};
use std::{collections::{BTreeMap, HashSet}, env, io::Write, path::PathBuf, sync::Arc, time::Duration};
use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

const YARDIM: &str = "Code Workbench v2 — Radar + Bağlamsal Mühendislik Denetim Komut Satırı

  CodeWorkbench.exe tara <klasör> [seçenekler]
    --en-az <önem>         kritik, yuksek, orta ya da dusuk (varsayılan: orta)
    --hazir                yalnızca git add ile hazırlanmış dosyalardaki bulgular
    --json <dosya>         yapılandırılmış JSON raporu (+ Mimari Röntgen + Sağlık) yazar
    --sarif <dosya>        SARIF 2.1.0 raporu yazar (VS Code, GitHub)
    --ai-dossier <dosya>   Teknik İngilizce AI İnceleme Dosyası + Mimari Röntgen yazar
    --ai-prompt <dosya>    --ai-dossier ile aynı (geriye dönük uyumlu)

  CodeWorkbench.exe mcp
    Antigravity / Claude Code / Cursor için yerel MCP (stdio JSON-RPC 2.0) sunucusunu başlatır.

  CodeWorkbench.exe karar <klasör> <kural> <dosya> <satır> <gerekçe>
    Somut kod kanıtına dayalı bilinçli kararı proje .codeworkbench.json hafızasına kaydeder.

  Çıkış kodu: 0 temiz, 1 kesin/eşik üstü bulgu var, 2 çalıştırılamadı";

const ONEM: [&str; 5] = ["kritik", "yuksek", "orta", "dusuk", "bilgi"];
const ONEM_ADI: [&str; 5] = ["KRİTİK", "YÜKSEK", "ORTA", "DÜŞÜK", "BİLGİ"];

#[derive(Debug, Default, PartialEq)]
pub struct Secenek {
    pub klasor: String,
    pub en_az: usize,
    pub hazir: bool,
    pub sarif: Option<PathBuf>,
    pub json: Option<PathBuf>,
    pub ai_prompt: Option<PathBuf>,
}

pub struct TaramaSonuc {
    pub bulgular: Vec<Value>,
    pub rontgen: MimariRontgen,
    pub saglik: SaglikOzet,
}

fn coz(a: &[String]) -> Result<Secenek, String> {
    let mut s = Secenek { en_az: 2, ..Secenek::default() };
    let mut i = a.iter();
    while let Some(x) = i.next() {
        let mut deger = || i.next().cloned().ok_or(format!("{x} seçeneğinin değeri eksik."));
        match x.as_str() {
            "--en-az" => {
                let d = deger()?;
                let norm = d.to_ascii_lowercase().replace('ü', "u").replace('ş', "s").replace('ı', "i");
                s.en_az = ONEM[..4].iter().position(|o| *o == norm).ok_or(format!("Bilinmeyen önem: {d}"))?;
            }
            "--hazir" => s.hazir = true,
            "--sarif" => s.sarif = Some(deger()?.into()),
            "--json" => s.json = Some(deger()?.into()),
            "--ai-prompt" | "--ai-dossier" => s.ai_prompt = Some(deger()?.into()),
            _ if x.starts_with("--") => return Err(format!("Bilinmeyen seçenek: {x}")),
            _ if s.klasor.is_empty() => s.klasor = x.clone(),
            _ => return Err(format!("Fazladan değer: {x}")),
        }
    }
    if s.klasor.is_empty() { Err("Taranacak proje klasörünü yaz.".into()) } else { Ok(s) }
}

pub fn calistir() -> Option<i32> {
    let a: Vec<String> = env::args().skip(1).collect();
    let ilk = a.first()?.as_str();
    if ilk == "mcp" {
        return Some(mcp::calistir());
    }
    if !matches!(ilk, "tara" | "karar" | "--help" | "-h" | "/?" | "yardim") {
        return None;
    }
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    let yaz = |m: &str| {
        let mut c = std::io::stdout();
        let _ = writeln!(c, "{m}");
        let _ = c.flush();
    };
    if ilk == "karar" {
        if a.len() < 6 {
            yaz("Kullanım: CodeWorkbench.exe karar <klasör> <kural> <dosya> <satır> <gerekçe>");
            return Some(2);
        }
        let kok = match dosya::klasor_ac(&a[1]) {
            Ok(k) => k,
            Err(e) => { yaz(&e.mesaj); return Some(2); }
        };
        let satir = a[4].parse::<usize>().ok().filter(|n| *n > 0);
        let gerekce = a[5..].join(" ");
        let mut bellek = ProjeBellek::yukle(&kok);
        let k = ProjeKarar {
            kural: a[2].clone(),
            yer: a[3].clone(),
            satir,
            durum: "bilincli".into(),
            gerekce,
            zaman: String::new(),
        };
        return match bellek.karar_ekle(k).and_then(|()| bellek.kaydet(&kok)) {
            Ok(()) => { yaz(&format!("Karar kaydedildi: {}/.codeworkbench.json", kok.display())); Some(0) }
            Err(e) => { yaz(&format!("Karar kaydedilemedi: {e}")); Some(2) }
        };
    }
    if ilk != "tara" {
        yaz(YARDIM);
        return Some(0);
    }
    let s = match coz(&a[1..]) {
        Ok(s) => s,
        Err(m) => {
            yaz(&format!("{m}\n\n{YARDIM}"));
            return Some(2);
        }
    };
    let r = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| Hata::yeni("komut", e.to_string()))
        .and_then(|r| r.block_on(tara_detay(&s)));
    match r {
        Ok(sonuc) => {
            yaz(&metin(&s, &sonuc));
            let yaz_json = |y: &Option<PathBuf>, icerik: Value| {
                y.as_ref().map_or(Ok(()), |y| {
                    std::fs::write(y, serde_json::to_string_pretty(&icerik).unwrap_or_default())
                        .map_err(|e| yaz(&format!("{} yazılamadı: {e}", y.display())))
                })
            };
            let yaz_ai = s.ai_prompt.as_ref().map_or(Ok(()), |y| {
                std::fs::write(y, ai_dosya_uret_en(&s.klasor, &sonuc))
                    .map_err(|e| yaz(&format!("{} yazılamadı: {e}", y.display())))
            });
            let durum = yaz_json(&s.sarif, sarif(&sonuc.bulgular))
                .and(yaz_json(&s.json, json!({
                    "arac": "Code Workbench",
                    "surum": env!("CARGO_PKG_VERSION"),
                    "klasor": s.klasor,
                    "saglik_puani": sonuc.saglik.puan,
                    "saglik": sonuc.saglik,
                    "rontgen": sonuc.rontgen,
                    "bulgular": sonuc.bulgular
                })))
                .and(yaz_ai);
            if durum.is_err() { Some(2) } else { Some(i32::from(!sonuc.bulgular.is_empty())) }
        }
        Err(h) => {
            yaz(&format!("Tarama yapılamadı: {}", h.mesaj));
            Some(2)
        }
    }
}

pub async fn tara_detay(s: &Secenek) -> Sonuc<TaramaSonuc> {
    let veri = env::temp_dir().join("code-workbench-komut");
    let c = Arc::new(Cekirdek::kur(&veri).map_err(|e| Hata::yeni("komut", e.to_string()))?);
    let b = Baglam::sessiz(c);
    let kok_yol = dosya::klasor_ac(&s.klasor)?;
    let kok = kok_yol.display().to_string();
    let hazir: Option<HashSet<String>> = if s.hazir { Some(hazirlananlar(&b, &kok).await?) } else { None };
    let rontgen = rontgen::rontgen_cikar(&b, &kok_yol, true)?;
    if hazir.as_ref().is_some_and(HashSet::is_empty) {
        let saglik = rontgen::saglik_hesapla(&[], rontgen.toplam_satir);
        return Ok(TaramaSonuc { bulgular: vec![], rontgen, saglik });
    }
    let genel = json!({ "klasor": kok, "bolumler": [], "testler": false, "gitignore": true });
    let (m1, m2, m3, m4, m5) = tokio::join!(
        moduller::bellek_tarayici::cagir("tara", genel.clone(), b.clone()),
        moduller::async_algoritma::cagir("tara", genel.clone(), b.clone()),
        moduller::depolama_bulut::cagir("tara", genel.clone(), b.clone()),
        moduller::mimari_kalite::cagir("tara", genel.clone(), b.clone()),
        moduller::paket_derleme::cagir("tara", genel, b.clone()),
    );
    let mut l: Vec<Value> = [m1?, m2?, m3?, m4?, m5?]
        .iter()
        .flat_map(|v| v["bulgular"].as_array().cloned().unwrap_or_default())
        .collect();
    let sira = |b: &Value| ONEM.iter().position(|o| b["onem"] == *o).unwrap_or(4);
    let guven_sira = |b: &Value| if b["guven"] == "kesin" { 0u8 } else { 1u8 };
    l.retain(|b| sira(b) <= s.en_az && hazir.as_ref().is_none_or(|h| h.contains(b["yer"].as_str().unwrap_or(""))));
    l.sort_by(|a, b| {
        guven_sira(a)
            .cmp(&guven_sira(b))
            .then_with(|| sira(a).cmp(&sira(b)))
            .then_with(|| b["puan"].as_f64().unwrap_or(0.0).total_cmp(&a["puan"].as_f64().unwrap_or(0.0)))
    });
    let saglik = rontgen::saglik_hesapla(&l, rontgen.toplam_satir);
    Ok(TaramaSonuc { bulgular: l, rontgen, saglik })
}

async fn hazirlananlar(b: &Baglam, kok: &str) -> Sonuc<HashSet<String>> {
    let git = surec::bul("git", &surec::program_klasoru(r"Git\cmd")).ok_or(Hata::yeni("komut", "git bulunamadı."))?;
    let k = surec::Komut {
        program: git,
        arg: ["-C", kok, "-c", "core.quotepath=off", "diff", "--cached", "--name-only", "--diff-filter=ACMR"].map(String::from).to_vec(),
        ortam: &[],
        sure: Duration::from_secs(20),
        sinir: 16 << 20,
    };
    let (m, c) = surec::metni_al(b, &k).await?;
    if c.kod != Some(0) {
        return Err(Hata::yeni("komut", format!("git çalışmadı: {}", c.hata.lines().next().unwrap_or("ayrıntı yok"))));
    }
    Ok(m.lines().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect())
}

fn yer(b: &Value) -> String {
    let y = b["yer"].as_str().unwrap_or("");
    b["satir"].as_u64().map_or(y.to_string(), |s| format!("{y}:{s}"))
}

pub fn metin(s: &Secenek, sonuc: &TaramaSonuc) -> String {
    let l = &sonuc.bulgular;
    let mut m = vec![format!(
        "Code Workbench v2 — {} (Sağlık: {}/100 | Kesin: {} · İnceleme Radarı: {} | {:.1} KLOC, {} vendor atlandı)",
        s.klasor,
        sonuc.saglik.puan,
        sonuc.saglik.kesin_sayisi,
        sonuc.saglik.inceleme_sayisi,
        sonuc.saglik.kloc,
        sonuc.rontgen.atlanan_vendor
    )];
    for b in l.iter().take(160) {
        let o = ONEM.iter().position(|o| b["onem"] == *o).unwrap_or(4);
        let g = if b["guven"] == "kesin" { "KESİN" } else { "RADAR" };
        let alan = b["alan"].as_str().unwrap_or("");
        m.push(format!("{:<5} {:<6} [{:<3}] {}  {}", g, ONEM_ADI[o], alan, yer(b), b["baslik"].as_str().unwrap_or("")));
        if let Some(k) = b["kanit"].as_str().and_then(|k| k.lines().next()).filter(|k| !k.trim().is_empty()) {
            m.push(format!("                     {}", k.trim().chars().take(140).collect::<String>()));
        }
    }
    if l.len() > 160 {
        m.push(format!("... ve {} bulgu daha", l.len() - 160));
    }
    m.push(if l.is_empty() {
        "Mühendislik bulgusu yok. Kod temiz!".into()
    } else {
        format!(
            "Toplam {} bulgu ({} kesin hata, {} bağlama bağlı inceleme)",
            l.len(),
            sonuc.saglik.kesin_sayisi,
            sonuc.saglik.inceleme_sayisi
        )
    });
    m.join("\n")
}

/// Teknik İngilizce AI İnceleme Dosyası:
/// - Anti-Sycophancy + Anti-Laziness Protokolü (somut kod kanıtı olmadan reddetmek yasak!)
/// - Mimari Röntgen (hiçbir kuralın bilmediği büyük mimari sorunları açığa çıkarır)
/// - Katman 1 (Kesin Hatalar) + Katman 2 (Bağlama Bağlı Radar + DISPROVE_CRITERIA)
pub fn ai_dosya_uret_en(klasor: &str, sonuc: &TaramaSonuc) -> String {
    let kesin: Vec<&Value> = sonuc.bulgular.iter().filter(|b| b["guven"] == "kesin").collect();
    let inceleme: Vec<&Value> = sonuc.bulgular.iter().filter(|b| b["guven"] != "kesin").collect();

    let alan_satir = sonuc
        .saglik
        .alan_puanlari
        .iter()
        .map(|(k, v)| format!("{k}:{v}"))
        .collect::<Vec<_>>()
        .join(" · ");

    let mut out = format!(
        "# Code Workbench v2 — Contextual Engineering Investigation Dossier\n\n\
         - **Project:** `{klasor}`\n\
         - **KLOC-Normalized Health Score:** **{}/100** (~{:.1} KLOC)\n\
         - **Per-Pillar Scores:** {alan_satir}\n\
         - **Findings Split:** **{} High-Confidence (`KESİN`)** | **{} Contextual Radar (`İNCELEME`)**\n\n\
         ## 1. Contextual Verification Protocol (READ BEFORE TOUCHING CODE)\n\
         You are acting as a senior systems engineer & skeptical reviewer (**not** a blind linter-obeying bot).\n\
         1. **Understand Intent First:** Before editing any finding, read the surrounding function/module to determine its real domain purpose, input cardinality (`n`), and process lifecycle.\n\
         2. **Anti-Sycophancy:** DO NOT blindly refactor valid code just because a static radar flagged it (e.g., bounded `16x16x16` voxel/matrix loops, process-lifetime singletons reclaimed by OS on exit, or protocol-ordered WebSocket/stream reads).\n\
         3. **Anti-Laziness (Strict Proof Rule):** You are **FORBIDDEN** from dismissing any finding with vague guesses like *\"probably small\"* or *\"unlikely to grow\"*. To mark a finding `DISMISSED_INTENTIONAL`, you MUST cite exact code lines proving a bound, eviction, lifecycle, or protocol constraint. If uncertain, classify as `TRADEOFF_ASK_USER`.\n\
         4. **Three-Way Verdict Required:** For each investigated item, decide:\n\
            - `REAL_BUG` -> Fix cleanly without over-engineering.\n\
            - `DISMISSED_INTENTIONAL` -> Leave code untouched; cite concrete proof and optionally record it in `.codeworkbench.json` via `codeworkbench_record_decision` (or `CodeWorkbench.exe karar ...`).\n\
            - `TRADEOFF_ASK_USER` -> Explain performance/correctness gain vs complexity cost.\n\
         5. **Dijkstra's Law:** Passing static radar or small-data local tests never proves the absence of production-scale bugs. Also inspect the Architectural X-Ray hotspots below for systemic flaws beyond static rules.\n\n",
        sonuc.saglik.puan,
        sonuc.saglik.kloc,
        kesin.len(),
        inceleme.len(),
    );

    out.push_str(&rontgen::rontgen_md_en(&sonuc.rontgen));

    out.push_str(&format!("## 2. Tier 1 — High-Confidence Engineering Issues ({})\n\n", kesin.len()));
    if kesin.is_empty() {
        out.push_str("_No high-confidence deterministic bugs detected._\n\n");
    } else {
        for (idx, b) in kesin.iter().take(45).enumerate() {
            out.push_str(&format!(
                "### 1.{}. [{}] {} — `{}` (role=`{}`)\n\
                 - **Rule / Pillar:** `{}` · {} ({}) · Impact {}/10\n\
                 - **Evidence:** `{}`\n\
                 - **DISPROVE_CRITERIA (concrete proof required to dismiss):** {}\n\n",
                idx + 1,
                b["onem"].as_str().unwrap_or("").to_uppercase(),
                b["en_baslik"].as_str().filter(|s| !s.is_empty()).unwrap_or(b["baslik"].as_str().unwrap_or("")),
                yer(b),
                b["rol"].as_str().unwrap_or("cekirdek"),
                b["kural"].as_str().unwrap_or(""),
                b["alan"].as_str().unwrap_or(""),
                b["standart"].as_str().unwrap_or(""),
                b["puan"].as_f64().unwrap_or(0.0),
                b["kanit"].as_str().unwrap_or("").replace('`', "'").lines().next().unwrap_or(""),
                b["disprove_en"].as_str().unwrap_or(""),
            ));
        }
        if kesin.len() > 45 {
            out.push_str(&format!("_...and {} more high-confidence findings (see JSON export)._\n\n", kesin.len() - 45));
        }
    }

    out.push_str(&format!("## 3. Tier 2 — Contextual Radar Suspects ({} — Verify Intent Before Editing)\n\n", inceleme.len()));
    if inceleme.is_empty() {
        out.push_str("_No contextual radar suspects._\n\n");
    } else {
        // Kural bazında kompakt grupla ki AI token yanmasın ve her kuralın DISPROVE_CRITERIA'sını tek yerde net görsün!
        let mut gruplar: BTreeMap<String, Vec<&Value>> = BTreeMap::new();
        for b in &inceleme {
            gruplar.entry(b["kural"].as_str().unwrap_or("").to_string()).or_default().push(*b);
        }
        for (kural, liste) in gruplar {
            let ilk = liste[0];
            out.push_str(&format!(
                "### `{kural}` — {} ({} hits)\n\
                 - **DISPROVE_CRITERIA:** {}\n",
                ilk["en_baslik"].as_str().filter(|s| !s.is_empty()).unwrap_or(ilk["baslik"].as_str().unwrap_or("")),
                liste.len(),
                ilk["disprove_en"].as_str().unwrap_or(""),
            ));
            for b in liste.iter().take(10) {
                out.push_str(&format!(
                    "  - `{}` (role=`{}`): `{}`\n",
                    yer(b),
                    b["rol"].as_str().unwrap_or("cekirdek"),
                    b["kanit"].as_str().unwrap_or("").replace('`', "'").lines().next().unwrap_or("").chars().take(110).collect::<String>()
                ));
            }
            if liste.len() > 10 {
                out.push_str(&format!("  - _...and {} more occurrences of `{kural}`_\n", liste.len() - 10));
            }
            out.push('\n');
        }
    }

    out.push_str(&format!(
        "## 4. Verification Loop\n\
         After fixing confirmed `REAL_BUG` items and recording `DISMISSED_INTENTIONAL` proofs in `.codeworkbench.json`, re-run:\n\
         `CodeWorkbench.exe tara \"{klasor}\" --en-az orta --ai-dossier code-workbench-dossier.md`\n"
    ));
    out
}

fn sarif(l: &[Value]) -> Value {
    let mut kurallar: Vec<&Value> = vec![];
    for b in l {
        if !kurallar.iter().any(|k| k["kural"] == b["kural"]) {
            kurallar.push(b);
        }
    }
    let duzey = |b: &Value| match (b["guven"].as_str(), b["onem"].as_str()) {
        (Some("kesin"), Some("kritik" | "yuksek")) => "error",
        (_, Some("kritik" | "yuksek" | "orta")) => "warning",
        _ => "note",
    };
    json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": [{
            "tool": {
                "driver": {
                    "name": "Code Workbench",
                    "version": env!("CARGO_PKG_VERSION"),
                    "rules": kurallar.iter().map(|b| json!({
                        "id": b["kural"],
                        "shortDescription": { "text": b["en_baslik"].as_str().unwrap_or(b["baslik"].as_str().unwrap_or("")) },
                        "fullDescription": { "text": b["anlam"] },
                        "help": { "text": b["cozum"] },
                        "defaultConfiguration": { "level": duzey(b) },
                        "properties": { "tags": ["engineering", b["alan"], b["standart"], b["guven"]] }
                    })).collect::<Vec<_>>()
                }
            },
            "results": l.iter().map(|b| json!({
                "ruleId": b["kural"],
                "level": duzey(b),
                "message": { "text": format!("[{}] {}. {}", b["guven"].as_str().unwrap_or("kesin").to_uppercase(), b["baslik"].as_str().unwrap_or(""), b["anlam"].as_str().unwrap_or("")) },
                "locations": [{
                    "physicalLocation": {
                        "artifactLocation": { "uri": b["yer"].as_str().unwrap_or("").replace('\\', "/").replace(' ', "%20") },
                        "region": { "startLine": b["satir"].as_u64().unwrap_or(1).max(1) }
                    }
                }]
            })).collect::<Vec<_>>()
        }]
    })
}

#[cfg(test)]
mod testler {
    use super::*;

    fn s(m: &str) -> Result<Secenek, String> {
        coz(&m.split(' ').filter(|x| !x.is_empty()).map(String::from).collect::<Vec<_>>())
    }

    #[test]
    fn secenekler_okunur() {
        assert_eq!(
            s("C:\\p --en-az yüksek --hazir --sarif a.sarif --ai-dossier ai.md").unwrap(),
            Secenek {
                klasor: "C:\\p".into(),
                en_az: 1,
                hazir: true,
                sarif: Some("a.sarif".into()),
                ai_prompt: Some("ai.md".into()),
                ..Secenek::default()
            }
        );
        assert_eq!(s(".").unwrap().en_az, 2);
        for m in ["", "--hazir", ". --en-az", ". --en-az cok", ". --bilinmeyen", "a b"] {
            assert!(s(m).is_err(), "{m}");
        }
    }

    #[tokio::test]
    async fn klasor_cli_taramasi_ve_inceleme_dosyasi_calisir() {
        let k = crate::dosya::deneme_klasoru(&[
            ("src/server.js", "const app = express(); app.listen(3000);\nconst cache = new Map();\nasync function run(arr) { for (const x of arr) { await fetch('https://ext.api/' + x); fs.writeFileSync('a.json', JSON.stringify(x)); } }\n"),
            ("package.json", r#"{ "name": "demo", "dependencies": { "moment": "*" } }"#),
        ]);
        let sonuc = tara_detay(&Secenek { klasor: k.display().to_string(), en_az: 2, ..Secenek::default() }).await.unwrap();
        assert!(sonuc.bulgular.iter().any(|b| b["alan"] == "MEM"), "{:?}", sonuc.bulgular);
        assert!(sonuc.bulgular.iter().any(|b| b["alan"] == "ASY"), "{:?}", sonuc.bulgular);
        assert!(sonuc.bulgular.iter().any(|b| b["alan"] == "STR"), "{:?}", sonuc.bulgular);
        assert!(sonuc.bulgular.iter().any(|b| b["alan"] == "PKG"), "{:?}", sonuc.bulgular);
        let p = ai_dosya_uret_en("demo", &sonuc);
        assert!(p.contains("Contextual Verification Protocol"));
        assert!(p.contains("Architectural X-Ray"));
        assert!(p.contains("DISPROVE_CRITERIA"));
        let _ = std::fs::remove_dir_all(k);
    }
}
