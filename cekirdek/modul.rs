//! Modüllerle arayüz arasındaki tek kapı: işi başlatır, ilerlemesini iletir, istenince durdurur.
//! Bir modülün çökmesi uygulamayı düşürmez, yalnızca o iş hatayla biter.

use crate::{hata::{Hata, Sonuc}, izin::Izin, kayit::Kayit};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::{collections::HashMap, future::Future, path::Path, sync::{Arc, Mutex}, time::{Duration, Instant}};
use tokio_util::sync::CancellationToken;

const TOPARLANMA: Duration = Duration::from_secs(3);
const ERKEN: Duration = Duration::from_secs(10);

pub struct Cekirdek {
    pub izin: Izin,
    pub kayit: Kayit,
    isler: Mutex<HashMap<u32, CancellationToken>>,
    erken: Mutex<HashMap<u32, Instant>>,
}

impl Cekirdek {
    pub fn kur(veri: &Path) -> std::io::Result<Self> {
        Ok(Self {
            izin: Izin::default(),
            kayit: Kayit::ac(veri)?,
            isler: Mutex::default(),
            erken: Mutex::default(),
        })
    }

    pub async fn yurut<F>(
        self: &Arc<Self>,
        no: u32,
        bildir: impl Fn(Value) + Send + Sync + 'static,
        is: impl FnOnce(Baglam) -> F,
    ) -> Sonuc
    where
        F: Future<Output = Sonuc> + Send + 'static,
    {
        let iptal = CancellationToken::new();
        {
            let mut isler = self.isler.lock().unwrap();
            isler.insert(no, iptal.clone());
            if self.erken.lock().unwrap().remove(&no).is_some_and(|z| z.elapsed() < ERKEN) {
                iptal.cancel();
            }
        }
        let b = Baglam { cekirdek: self.clone(), iptal: iptal.clone(), bildirim: Arc::new(bildir) };
        let mut gorev = tokio::spawn(is(b));
        let biten = tokio::select! {
            r = &mut gorev => Some(r),
            _ = iptal.cancelled() => tokio::time::timeout(TOPARLANMA, &mut gorev).await.ok(),
        };
        self.isler.lock().unwrap().remove(&no);
        match biten {
            Some(Ok(sonuc)) => sonuc,
            Some(Err(e)) => {
                eprintln!("modül çöktü: {e}");
                Err(Hata::yeni("coktu", "Bu işte beklenmeyen bir sorun çıktı. Uygulama çalışmaya devam ediyor, yeniden deneyebilirsin."))
            }
            None => {
                gorev.abort();
                Err(Hata::iptal())
            }
        }
    }

    pub fn durdur(&self, no: u32) {
        let isler = self.isler.lock().unwrap();
        if let Some(i) = isler.get(&no) {
            return i.cancel();
        }
        let mut erken = self.erken.lock().unwrap();
        erken.retain(|_, z| z.elapsed() < ERKEN);
        erken.insert(no, Instant::now());
    }
}

#[derive(Clone)]
pub struct Baglam {
    pub cekirdek: Arc<Cekirdek>,
    pub iptal: CancellationToken,
    bildirim: Arc<dyn Fn(Value) + Send + Sync>,
}

impl Baglam {
    pub fn bildir(&self, v: Value) {
        (self.bildirim)(v)
    }

    pub fn durdu(&self) -> bool {
        self.iptal.is_cancelled()
    }

    pub async fn durdurulabilir<T>(&self, is: impl Future<Output = Sonuc<T>>) -> Sonuc<T> {
        tokio::select! {
            biased;
            _ = self.iptal.cancelled() => Err(Hata::iptal()),
            s = is => s,
        }
    }

    pub async fn arkada<T: Send + 'static>(&self, is: impl FnOnce(Baglam) -> Sonuc<T> + Send + 'static) -> Sonuc<T> {
        let b = self.clone();
        tokio::task::spawn_blocking(move || is(b))
            .await
            .map_err(|e| Hata::yeni("coktu", format!("Tarama yarıda kaldı: {e}")))?
    }

    pub fn sessiz(cekirdek: Arc<Cekirdek>) -> Self {
        Self { cekirdek, iptal: CancellationToken::new(), bildirim: Arc::new(|_| {}) }
    }

    #[cfg(test)]
    pub fn deneme() -> Self {
        let k = std::env::temp_dir().join("code-workbench-birim");
        Self { cekirdek: Arc::new(Cekirdek::kur(&k).unwrap()), iptal: CancellationToken::new(), bildirim: Arc::new(|_| {}) }
    }
}

pub fn oku<T: DeserializeOwned>(veri: Value) -> Sonuc<T> {
    serde_json::from_value(veri).map_err(|e| Hata::yeni("veri", format!("Alanlardan biri eksik ya da hatalı: {e}")))
}

pub fn bilinmeyen(is: &str) -> Hata {
    Hata::yeni("veri", format!("Bilinmeyen iş: {is}"))
}
