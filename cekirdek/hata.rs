//! Arayüze giden hata. `kod` arayüzün ne yapacağına karar vermesi, `mesaj` kullanıcının okuması içindir.

use serde::Serialize;
use serde_json::Value;

pub type Sonuc<T = Value> = Result<T, Hata>;

#[derive(Debug, Clone, Serialize)]
pub struct Hata {
    pub kod: &'static str,
    pub mesaj: String,
    #[serde(skip_serializing_if = "Value::is_null")]
    pub ek: Value,
}

impl Hata {
    pub fn yeni(kod: &'static str, mesaj: impl Into<String>) -> Self {
        Self { kod, mesaj: mesaj.into(), ek: Value::Null }
    }
    pub fn ekli(mut self, ek: Value) -> Self {
        self.ek = ek;
        self
    }
    pub fn iptal() -> Self {
        Self::yeni("iptal", "İşlem durduruldu.")
    }
}

impl From<&str> for Hata {
    fn from(m: &str) -> Self {
        Self::yeni("hata", m)
    }
}
impl From<String> for Hata {
    fn from(m: String) -> Self {
        Self::yeni("hata", m)
    }
}
