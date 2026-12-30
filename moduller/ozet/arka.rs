//! Özet ekranı arka ucu: izlenen yerel/uzak API uç noktalarının canlı sağlık yoklaması.

use crate::{ag, hata::Sonuc, http::{self, Istek}, modul::{Baglam, bilinmeyen, oku}};
use serde_json::{Value, json};
use std::time::Instant;

pub async fn cagir(is: &str, veri: Value, b: Baglam) -> Sonuc {
    match is {
        "saglik" => {
            let adres: String = oku(veri)?;
            let u = ag::adres_oku(&adres)?;
            let bas = Instant::now();
            let istek = Istek::al(u).surede_ms(5000);
            match http::gonder(&b, &istek).await {
                Ok(y) => {
                    let hal = match y.durum {
                        200..=399 => "acik",
                        400..=499 => "uyari",
                        _ => "sorun",
                    };
                    Ok(json!({ "hal": hal, "durum": y.durum, "sure": bas.elapsed().as_millis(), "ileti": format!("HTTP {}", y.durum) }))
                }
                Err(e) if e.kod == "izin" => Err(e),
                Err(e) => Ok(json!({ "hal": "kapali", "durum": 0, "sure": bas.elapsed().as_millis(), "ileti": e.mesaj })),
            }
        }
        _ => Err(bilinmeyen(is)),
    }
}
