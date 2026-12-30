//! Mühendislik Haritası arka ucu: seçilen proje klasöründeki teknoloji yığınını otomatik tanır.

use crate::{dosya, hata::Sonuc, modul::{Baglam, bilinmeyen, oku}};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub async fn cagir(is: &str, veri: Value, b: Baglam) -> Sonuc {
    match is {
        "tani" => {
            let klasor: String = oku(veri)?;
            b.arkada(move |b| {
                let kok = dosya::klasor_ac(&klasor)?;
                let (dosyalar, _) = dosya::gez(&b, &kok, true, 6_000)?;
                let mut iz: BTreeMap<&str, usize> = BTreeMap::new();
                for d in &dosyalar {
                    let k = d.goreli.to_ascii_lowercase();
                    if k.ends_with(".cs") || k.ends_with(".csproj") { *iz.entry("dotnet").or_insert(0) += 1; }
                    if k.ends_with(".js") || k.ends_with(".ts") || k.ends_with(".tsx") || k.ends_with("package.json") { *iz.entry("node").or_insert(0) += 1; }
                    if k.ends_with(".py") || k.ends_with("pyproject.toml") { *iz.entry("python").or_insert(0) += 1; }
                    if k.ends_with(".rs") || k.ends_with("cargo.toml") { *iz.entry("rust").or_insert(0) += 1; }
                    if k.ends_with(".sql") || k.ends_with(".db") || k.ends_with(".sqlite") { *iz.entry("sql").or_insert(0) += 1; }
                    if k.contains("dockerfile") || k.ends_with("wrangler.toml") || k.ends_with("wrangler.jsonc") || k.ends_with("firebase.json") || k.ends_with("docker-compose.yml") { *iz.entry("bulut").or_insert(0) += 1; }
                }
                Ok(json!(iz))
            })
            .await
        }
        _ => Err(bilinmeyen(is)),
    }
}
