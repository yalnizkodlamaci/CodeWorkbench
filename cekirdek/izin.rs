//! Bu bilgisayarın dışına giden her bağlantı önce buradan geçer.
//! Yerel adres serbesttir. Başka adrese, kullanıcı o oturumda onay vermeden tek bayt gitmez.

use crate::hata::{Hata, Sonuc};
use serde_json::json;
use std::{collections::HashSet, net::IpAddr, sync::Mutex};

#[derive(Default)]
pub struct Izin(Mutex<HashSet<String>>);

pub fn yerel(ip: &IpAddr) -> bool {
    ip.to_canonical().is_loopback()
}

impl Izin {
    pub fn ver(&self, host: &str) {
        self.0.lock().unwrap().insert(host.to_lowercase());
    }

    pub fn denetle(&self, host: &str, adresler: &[IpAddr]) -> Sonuc<()> {
        if adresler.iter().all(yerel) || self.0.lock().unwrap().contains(&host.to_lowercase()) {
            return Ok(());
        }
        Err(Hata::yeni("izin", format!("{host} yerel bir adres değil, onay vermeden yük gönderilmez.")).ekli(json!({ "host": host })))
    }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn yalniz_yerel_adres_serbest() {
        let i = Izin::default();
        let ip = |s: &str| vec![s.parse::<IpAddr>().unwrap()];
        for a in ["127.0.0.1", "127.8.9.1", "::1", "::ffff:127.0.0.1"] {
            assert!(i.denetle("localhost", &ip(a)).is_ok(), "{a}");
        }
        assert_eq!(i.denetle("api.ornek.com", &ip("93.184.216.34")).unwrap_err().kod, "izin");
        i.ver("api.ornek.com");
        assert!(i.denetle("api.ornek.com", &ip("93.184.216.34")).is_ok());
    }
}
