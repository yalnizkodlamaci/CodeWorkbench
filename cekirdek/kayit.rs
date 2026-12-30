//! Zaman damgalı denetim kaydı (JSON Lines). Dosya yalnızca sona eklenerek büyür;
//! uygulama yarıda kapansa da önceki kayıtlar bozulmaz.

use crate::hata::{Hata, Sonuc};
use serde_json::Value;
use std::{fs, io::{self, Write}, path::{Path, PathBuf}, sync::Mutex};

const EN_COK: u64 = 24 << 20;

pub struct Kayit {
    yol: PathBuf,
    kilit: Mutex<()>,
}

impl Kayit {
    pub fn ac(klasor: &Path) -> io::Result<Self> {
        fs::create_dir_all(klasor)?;
        let yol = klasor.join("kayit.jsonl");
        if fs::metadata(&yol).is_ok_and(|m| m.len() > EN_COK) {
            let hepsi = fs::read(&yol)?;
            let yari = &hepsi[hepsi.len() / 2..];
            let bas = yari.iter().position(|b| *b == b'\n').map_or(0, |n| n + 1);
            let gecici = yol.with_extension("yeni");
            fs::write(&gecici, &yari[bas..])?;
            fs::rename(gecici, &yol)?;
        }
        Ok(Self { yol, kilit: Mutex::new(()) })
    }

    pub fn ekle(&self, v: &Value) -> Sonuc<()> {
        let _k = self.kilit.lock().unwrap();
        let satir = format!("{v}\n");
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.yol)
            .and_then(|mut d| d.write_all(satir.as_bytes()))
            .map_err(|e| Hata::yeni("kayit", format!("Sonuç kayda yazılamadı: {e}")))
    }

    pub fn hepsi(&self) -> Vec<Value> {
        let _k = self.kilit.lock().unwrap();
        fs::read_to_string(&self.yol)
            .unwrap_or_default()
            .lines()
            .filter_map(|s| serde_json::from_str(s).ok())
            .collect()
    }

    pub fn sil(&self) -> Sonuc<()> {
        let _k = self.kilit.lock().unwrap();
        match fs::remove_file(&self.yol) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(Hata::yeni("kayit", format!("Kayıt silinemedi: {e}"))),
            _ => Ok(()),
        }
    }
}
