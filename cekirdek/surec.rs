//! Kurulu CLI araçlarını arka planda güvenli biçimde çalıştırır (git, dotnet-counters vb.).

use crate::{hata::{Hata, Sonuc}, modul::Baglam};
use std::{env, path::{Path, PathBuf}, process::Stdio, time::Duration};
use tokio::{io::{AsyncRead, AsyncReadExt}, process::{Child, Command}};

pub struct Komut {
    pub program: PathBuf,
    pub arg: Vec<String>,
    pub ortam: &'static [(&'static str, &'static str)],
    pub sure: Duration,
    pub sinir: usize,
}

#[derive(Debug, Default)]
pub struct Cikti {
    pub kod: Option<i32>,
    pub hata: String,
    pub kesildi: bool,
    pub sure_doldu: bool,
}

pub fn bul(ad: &str, ek: &[PathBuf]) -> Option<PathBuf> {
    let yollar = env::var_os("PATH").unwrap_or_default();
    ek.iter()
        .cloned()
        .chain(env::split_paths(&yollar))
        .filter(|k| k.is_absolute())
        .map(|k| k.join(format!("{ad}.exe")))
        .find(|y| y.is_file())
}

pub fn program_klasoru(ad: &str) -> Vec<PathBuf> {
    ["ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"]
        .iter()
        .filter_map(env::var_os)
        .map(|k| Path::new(&k).join(ad))
        .collect()
}

pub async fn metni_al(b: &Baglam, k: &Komut) -> Sonuc<(String, Cikti)> {
    let mut c = Command::new(&k.program);
    c.args(&k.arg)
        .envs(k.ortam.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    c.creation_flags(windows_sys::Win32::System::Threading::CREATE_NO_WINDOW);
    let mut surec = c.spawn().map_err(|e| Hata::yeni("arac", format!("{} başlatılamadı: {e}", k.program.display())))?;
    let _aile = Aile::kur(&surec);
    let (mut cikis, hata) = (surec.stdout.take().unwrap(), surec.stderr.take().unwrap());
    let hata = tokio::spawn(basini_oku(hata, 64 * 1024));

    let mut s = Cikti::default();
    let mut ham = Vec::with_capacity(16 * 1024);
    let mut parca = [0u8; 8192];
    let son = tokio::time::sleep(k.sure);
    tokio::pin!(son);
    let bitti = loop {
        let okunan = tokio::select! {
            biased;
            _ = b.iptal.cancelled() => break false,
            _ = &mut son => { s.sure_doldu = true; break false }
            r = cikis.read(&mut parca) => r.unwrap_or(0),
        };
        if okunan == 0 {
            break true;
        }
        ham.extend_from_slice(&parca[..okunan]);
        if ham.len() > k.sinir {
            s.kesildi = true;
            break false;
        }
    };
    if bitti {
        s.kod = surec.wait().await.ok().and_then(|d| d.code());
    } else {
        let _ = surec.start_kill();
    }
    drop(_aile);
    s.hata = tokio::time::timeout(Duration::from_secs(2), hata).await.ok().and_then(Result::ok).unwrap_or_default();
    if b.durdu() {
        Err(Hata::iptal())
    } else {
        Ok((String::from_utf8_lossy(&ham).into_owned(), s))
    }
}

async fn basini_oku(mut o: impl AsyncRead + Unpin, sinir: usize) -> String {
    let mut hepsi = vec![];
    let mut parca = vec![0u8; 4096];
    while let Ok(n @ 1..) = o.read(&mut parca).await {
        if hepsi.len() < sinir {
            hepsi.extend_from_slice(&parca[..n]);
        }
    }
    String::from_utf8_lossy(&hepsi).trim().to_string()
}

struct Aile(#[cfg(windows)] windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Aile {
    fn kur(c: &Child) -> Option<Self> {
        use windows_sys::Win32::System::JobObjects::*;
        unsafe {
            let is = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if is.is_null() {
                return None;
            }
            let aile = Self(is);
            let mut sinir: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            sinir.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let tamam = SetInformationJobObject(is, JobObjectExtendedLimitInformation, (&raw const sinir).cast(), size_of_val(&sinir) as u32) != 0
                && AssignProcessToJobObject(is, c.raw_handle()?.cast()) != 0;
            tamam.then_some(aile)
        }
    }
}

#[cfg(windows)]
impl Drop for Aile {
    fn drop(&mut self) {
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}

#[cfg(windows)]
unsafe impl Send for Aile {}
