//! Yerel MCP (Model Context Protocol) JSON-RPC 2.0 Sunucusu (`CodeWorkbench.exe mcp`).
//! Antigravity, Claude Code, Cursor veya herhangi bir AI kodlama ajanının Code Workbench'i
//! doğrudan kendi aracı gibi çağırıp Mimari Röntgen + AI İnceleme Dosyası + Kod DNA'sı almasını
//! ve gerekçeli kararları `.codeworkbench.json` dosyasına işlemesini sağlar.

use crate::{
    baglam::{ProjeBellek, ProjeKarar},
    dosya,
    komut::{self, Secenek},
    modul::{Baglam, Cekirdek},
    moduller,
    rontgen,
};
use serde_json::{Value, json};
use std::{
    env,
    io::{self, BufRead, Write},
    sync::Arc,
};

pub fn calistir() -> i32 {
    let rt = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
        Ok(r) => r,
        Err(_) => return 2,
    };
    let veri = env::temp_dir().join("code-workbench-mcp");
    let Ok(c) = Cekirdek::kur(&veri) else { return 2 };
    let cekirdek = Arc::new(c);

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();

    for satir in stdin.lock().lines() {
        let Ok(satir) = satir else { break };
        let t = satir.trim();
        if t.is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(t) {
            Ok(v) => v,
            Err(e) => {
                let err = json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": { "code": -32700, "message": format!("Parse error: {e}") }
                });
                let _ = writeln!(out, "{err}");
                let _ = out.flush();
                continue;
            }
        };
        if let Some(resp) = rt.block_on(istek_isle(&cekirdek, req)) {
            let _ = writeln!(out, "{resp}");
            let _ = out.flush();
        }
    }
    0
}

pub async fn istek_isle(cekirdek: &Arc<Cekirdek>, req: Value) -> Option<Value> {
    let id = req.get("id").cloned();
    let method = req["method"].as_str().unwrap_or("");
    // Bildirimlerde (id yoksa) yanıt gönderilmez
    if id.is_none() && method.starts_with("notifications/") {
        return None;
    }
    let id = id.unwrap_or(Value::Null);

    let sonuc = match method {
        "initialize" => Ok(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": { "tools": {} },
            "serverInfo": {
                "name": "code-workbench",
                "version": env!("CARGO_PKG_VERSION")
            }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": araclar_listesi() })),
        "tools/call" => {
            let ad = req["params"]["name"].as_str().unwrap_or("");
            let args = req["params"].get("arguments").cloned().unwrap_or_else(|| json!({}));
            arac_cagir(cekirdek, ad, args).await
        }
        _ => Err((-32601, format!("Method not found: {method}"))),
    };

    Some(match sonuc {
        Ok(res) => json!({ "jsonrpc": "2.0", "id": id, "result": res }),
        Err((code, message)) => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } }),
    })
}

fn araclar_listesi() -> Value {
    json!([
        {
            "name": "codeworkbench_scan_dossier",
            "description": "Scan a local codebase and return a Technical English Contextual Investigation Dossier containing the Architectural X-Ray, KLOC-normalized Health Score, Tier 1 high-confidence bugs, and Tier 2 contextual suspects with strict DISPROVE_CRITERIA.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Absolute path to the project folder" },
                    "min_severity": { "type": "string", "enum": ["kritik", "yuksek", "orta", "dusuk"], "description": "Minimum severity (default: orta)" }
                },
                "required": ["path"]
            }
        },
        {
            "name": "codeworkbench_xray",
            "description": "Generate a fast 1-page Architectural X-Ray of a codebase: KLOC, languages, file roles, top complexity hotspots, and all DB / Disk / Network / Background-Timer boundaries.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Absolute path to the project folder" }
                },
                "required": ["path"]
            }
        },
        {
            "name": "codeworkbench_inspect_code",
            "description": "Read surrounding source code lines around a specific file and line number inside a project folder to verify intent, bounds, and lifecycle.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Absolute path to the project root" },
                    "file": { "type": "string", "description": "Relative file path reported by Code Workbench" },
                    "line": { "type": "integer", "description": "1-based line number" }
                },
                "required": ["path", "file", "line"]
            }
        },
        {
            "name": "codeworkbench_record_decision",
            "description": "Record a reasoned engineering decision (dismissal with concrete code proof) into the project's .codeworkbench.json feedback memory so future scans suppress proven intentional patterns.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Absolute path to the project root" },
                    "rule": { "type": "string", "description": "Rule ID (e.g. alg-nested-loop-n3)" },
                    "file": { "type": "string", "description": "Relative file path" },
                    "line": { "type": "integer", "description": "1-based line number" },
                    "reason": { "type": "string", "description": "Concrete proof citing exact bounds/lifecycle (min 8 chars, no vague guesses)" }
                },
                "required": ["path", "rule", "file", "reason"]
            }
        },
        {
            "name": "codeworkbench_extract_style_dna",
            "description": "Analyze 1 to 4 reference projects to extract a compact (~400-token) personal STYLE-DNA.md (architecture, naming, language idioms) while quarantining engineering anti-patterns so AI does not clone legacy bugs.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "paths": { "type": "array", "items": { "type": "string" }, "description": "List of absolute paths to reference project folders" }
                },
                "required": ["paths"]
            }
        }
    ])
}

async fn arac_cagir(cekirdek: &Arc<Cekirdek>, ad: &str, args: Value) -> Result<Value, (i32, String)> {
    let metin_sonuc = |metin: String, hata: bool| {
        json!({
            "content": [{ "type": "text", "text": metin }],
            "isError": hata
        })
    };

    match ad {
        "codeworkbench_scan_dossier" => {
            let path = args["path"].as_str().unwrap_or("").to_string();
            let min = args["min_severity"].as_str().unwrap_or("orta");
            let en_az = match min {
                "kritik" => 0,
                "yuksek" => 1,
                "dusuk" => 3,
                _ => 2,
            };
            let sec = Secenek { klasor: path.clone(), en_az, ..Secenek::default() };
            match komut::tara_detay(&sec).await {
                Ok(sonuc) => Ok(metin_sonuc(komut::ai_dosya_uret_en(&path, &sonuc), false)),
                Err(e) => Ok(metin_sonuc(format!("Scan failed: {}", e.mesaj), true)),
            }
        }
        "codeworkbench_xray" => {
            let path = args["path"].as_str().unwrap_or("");
            let kok = match dosya::klasor_ac(path) {
                Ok(k) => k,
                Err(e) => return Ok(metin_sonuc(e.mesaj, true)),
            };
            let b = Baglam::sessiz(cekirdek.clone());
            match rontgen::rontgen_cikar(&b, &kok, true) {
                Ok(r) => Ok(metin_sonuc(rontgen::rontgen_md_en(&r), false)),
                Err(e) => Ok(metin_sonuc(e.mesaj, true)),
            }
        }
        "codeworkbench_inspect_code" => {
            let yer = dosya::Yer {
                klasor: args["path"].as_str().unwrap_or("").into(),
                dosya: args["file"].as_str().unwrap_or("").into(),
                satir: args["line"].as_u64().unwrap_or(1) as usize,
            };
            match dosya::goster(yer) {
                Ok(v) => {
                    let ilk = v["ilk"].as_u64().unwrap_or(1);
                    let kod = v["metin"].as_str().unwrap_or("");
                    let numarali = kod
                        .lines()
                        .enumerate()
                        .map(|(i, s)| format!("{:>4} | {s}", ilk as usize + i))
                        .collect::<Vec<_>>()
                        .join("\n");
                    Ok(metin_sonuc(numarali, false))
                }
                Err(e) => Ok(metin_sonuc(e.mesaj, true)),
            }
        }
        "codeworkbench_record_decision" => {
            let path = args["path"].as_str().unwrap_or("");
            let kok = match dosya::klasor_ac(path) {
                Ok(k) => k,
                Err(e) => return Ok(metin_sonuc(e.mesaj, true)),
            };
            let mut bellek = ProjeBellek::yukle(&kok);
            let karar = ProjeKarar {
                kural: args["rule"].as_str().unwrap_or("").into(),
                yer: args["file"].as_str().unwrap_or("").into(),
                satir: args["line"].as_u64().map(|n| n as usize),
                durum: "bilincli".into(),
                gerekce: args["reason"].as_str().unwrap_or("").into(),
                zaman: String::new(),
            };
            match bellek.karar_ekle(karar).and_then(|()| bellek.kaydet(&kok)) {
                Ok(()) => Ok(metin_sonuc(format!("Recorded decision in {}/.codeworkbench.json", kok.display()), false)),
                Err(e) => Ok(metin_sonuc(e, true)),
            }
        }
        "codeworkbench_extract_style_dna" => {
            let paths: Vec<String> = args["paths"]
                .as_array()
                .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                .unwrap_or_default();
            let b = Baglam::sessiz(cekirdek.clone());
            match moduller::kod_dna::dna_cikar(&b, &paths) {
                Ok(dna) => Ok(metin_sonuc(dna.agents_md, false)),
                Err(e) => Ok(metin_sonuc(e.mesaj, true)),
            }
        }
        _ => Err((-32602, format!("Unknown tool: {ad}"))),
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[tokio::test]
    async fn mcp_initialize_list_ve_dossier_calisir() {
        let veri = env::temp_dir().join("code-workbench-mcp-test");
        let c = Arc::new(Cekirdek::kur(&veri).unwrap());

        let init = istek_isle(&c, json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} })).await.unwrap();
        assert_eq!(init["result"]["serverInfo"]["name"], "code-workbench");

        let list = istek_isle(&c, json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })).await.unwrap();
        let tools = list["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 5);

        let k = dosya::deneme_klasoru(&[
            ("server.js", "const app = express(); app.listen(3000);\nasync function f(xs) { for (const x of xs) { await fetch('https://a.com/' + x); } }\n"),
        ]);
        let call = istek_isle(&c, json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "codeworkbench_scan_dossier",
                "arguments": { "path": k.display().to_string(), "min_severity": "orta" }
            }
        })).await.unwrap();
        let txt = call["result"]["content"][0]["text"].as_str().unwrap();
        assert!(txt.contains("Contextual Verification Protocol"), "{txt}");
        assert!(txt.contains("Architectural X-Ray"), "{txt}");
        assert!(txt.contains("DISPROVE_CRITERIA"), "{txt}");
        let _ = std::fs::remove_dir_all(k);
    }
}
