//! AI, MCP & CLI Köprüsü arka ucu:
//! canlı CLI önizleme, Teknik İngilizce AI İnceleme Dosyası, Mimari Röntgen,
//! `.codeworkbench.json` proje karar hafızası ve Git pre-commit kancası yönetimi.

use crate::{
    baglam::ProjeBellek,
    dosya,
    hata::{Hata, Sonuc},
    komut::{self, Secenek},
    modul::{Baglam, bilinmeyen, oku},
    rontgen,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{fs, path::PathBuf};

const KANCA_IMZA: &str = "# code-workbench-pre-commit";

#[derive(Deserialize)]
struct OnizleIstek {
    klasor: String,
    #[serde(default = "varsayilan_en_az")]
    en_az: usize,
}
fn varsayilan_en_az() -> usize { 2 }

#[derive(Deserialize)]
struct KancaIstek {
    klasor: String,
    #[serde(default)]
    exe: String,
    #[serde(default = "varsayilan_kanca_onem")]
    en_az: String,
}
fn varsayilan_kanca_onem() -> String { "yuksek".into() }

pub async fn cagir(is: &str, veri: Value, _b: Baglam) -> Sonuc {
    match is {
        "onizle" => {
            let i: OnizleIstek = oku(veri)?;
            let sec = Secenek { klasor: i.klasor.clone(), en_az: i.en_az.min(3), ..Secenek::default() };
            let sonuc = komut::tara_detay(&sec).await?;
            let cikti = komut::metin(&sec, &sonuc);
            let dossier = komut::ai_dosya_uret_en(&i.klasor, &sonuc);
            let xray_md = rontgen::rontgen_md_en(&sonuc.rontgen);
            Ok(json!({
                "cikti": cikti,
                "prompt": dossier,
                "xray_md": xray_md,
                "puan": sonuc.saglik.puan,
                "kesin": sonuc.saglik.kesin_sayisi,
                "inceleme": sonuc.saglik.inceleme_sayisi,
                "kloc": sonuc.saglik.kloc,
                "atlanan_vendor": sonuc.rontgen.atlanan_vendor,
                "bulgu_sayisi": sonuc.bulgular.len()
            }))
        }
        "kararlar" => {
            let klasor: String = oku(veri)?;
            let kok = dosya::klasor_ac(&klasor)?;
            Ok(json!(ProjeBellek::yukle(&kok)))
        }
        "kanca_durum" => {
            let klasor: String = oku(veri)?;
            let kok = dosya::klasor_ac(&klasor)?;
            let git_dir = kok.join(".git");
            if !git_dir.is_dir() {
                return Ok(json!({ "git": false, "kurulu": false }));
            }
            let yol = git_dir.join("hooks").join("pre-commit");
            let kurulu = fs::read_to_string(&yol).ok().is_some_and(|m| m.contains(KANCA_IMZA));
            Ok(json!({ "git": true, "kurulu": kurulu, "yol": yol.display().to_string() }))
        }
        "kanca_kur" => {
            let i: KancaIstek = oku(veri)?;
            let kok = dosya::klasor_ac(&i.klasor)?;
            let hooks = kok.join(".git").join("hooks");
            if !kok.join(".git").is_dir() {
                return Err(Hata::yeni("git", "Bu klasörde .git deposu bulunamadı."));
            }
            fs::create_dir_all(&hooks).map_err(|e| Hata::yeni("dosya", e.to_string()))?;
            let yol = hooks.join("pre-commit");
            let exe = if i.exe.trim().is_empty() {
                std::env::current_exe().unwrap_or_else(|_| PathBuf::from("CodeWorkbench.exe")).display().to_string()
            } else {
                i.exe
            };
            let exe_sh = exe.replace('\\', "/");
            let kanca = format!(
                "#!/bin/sh\n{KANCA_IMZA}\n\"{exe_sh}\" tara \"$(git rev-parse --show-toplevel)\" --hazir --en-az {}\n",
                i.en_az
            );
            fs::write(&yol, kanca).map_err(|e| Hata::yeni("dosya", format!("Kanca yazılamadı: {e}")))?;
            Ok(json!({ "kurulu": true, "yol": yol.display().to_string() }))
        }
        "kanca_kaldir" => {
            let klasor: String = oku(veri)?;
            let kok = dosya::klasor_ac(&klasor)?;
            let yol = kok.join(".git").join("hooks").join("pre-commit");
            if fs::read_to_string(&yol).ok().is_some_and(|m| m.contains(KANCA_IMZA)) {
                let _ = fs::remove_file(&yol);
            }
            Ok(json!({ "kurulu": false }))
        }
        _ => Err(bilinmeyen(is)),
    }
}
