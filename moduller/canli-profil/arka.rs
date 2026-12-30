//! Canlı Windows Süreç RAM, CPU, Handle, Thread ve Bellek Sızıntısı / GC Eğilim İzleyicisi.

use crate::{
    bulgu::{Bulgu, Kural},
    hata::{Hata, Sonuc},
    modul::{Baglam, bilinmeyen, oku},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{mem::size_of, time::{Duration, Instant}};

kural!(RT_RAM_LEAK, "rt-ram-leak-slope", "MEM", "DOTNET-GC", 8.6,
    "Çalışma anında sürekli artan RAM eğilimi — bellek sızıntısı şüphesi",
    "İzleme süresince sürecin özel belleği (Private Bytes) geri düşmeden doğrusal olarak yükseldi. Çöp toplayıcı (GC) nesneleri serbest bırakamıyor veya sınırsız önbellek/dinleyici birikiyor.",
    "Uygulamada sınırsız Map/Dictionary/List önbelleklerini, temizlenmeyen event listener/timer'ları ve `using` olmadan açılan kaynakları incele.");

kural!(RT_RAM_HIGH, "rt-ram-high-usage", "MEM", "MS-WAF", 6.8,
    "Yüksek çalışma zamanı bellek tüketimi (> 1024 MB)",
    "Süreç izleme sırasında 1 GB üzerinde bellek tüketti. Konteyner veya kullanıcı makinesinde bellek baskısı ve takas (swap) yavaşlaması yaratır.",
    "Büyük dosyaları stream ile oku, veritabanı sorgularına LIMIT/sayfalama ekle ve önbellek boyutlarını sınırla.");

kural!(RT_HANDLE_LEAK, "rt-handle-leak", "MEM", "SRE", 8.0,
    "Süreç tutamaç (Handle) sayısı sürekli artıyor — dosya/soket sızıntısı",
    "Açılan dosya, soket, veritabanı bağlantısı veya çekirdek nesneleri kapatılmadığı için işletim sistemi handle sayısı sürekli tırmanıyor; sınır aşılınca uygulama çöker.",
    "Dosya/soket akışlarını `using`/`with`/`defer` ile kapat ve `HttpClient` örneklerini yeniden kullan.");

kural!(RT_CPU_SUSTAINED, "rt-cpu-sustained", "OBS", "SRE", 6.5,
    "Sürekli yüksek işlemci kullanımı (ortalama > %80 CPU)",
    "İzleme penceresinde süreç sürekli çok yüksek CPU tüketti; sonsuz döngü, O(n^2) sıcak yol veya aşırı sık polling/GC döngüsü olabilir.",
    "Sıcak döngüleri profille, gereksiz JSON serileştirme / Regex derleme / polling aralıklarını azalt.");

pub fn kurallar() -> Vec<&'static Kural> {
    vec![&RT_RAM_LEAK, &RT_RAM_HIGH, &RT_HANDLE_LEAK, &RT_CPU_SUSTAINED]
}

#[derive(Serialize, Clone, Debug)]
pub struct SurecBilgi {
    pub pid: u32,
    pub ad: String,
    pub calisma_zamani: &'static str,
    pub ozel_mb: f64,
    pub calisma_mb: f64,
    pub handle: u32,
    pub thread: u32,
}

#[derive(Serialize, Clone, Debug)]
pub struct Ornek {
    pub sn: f64,
    pub ozel_mb: f64,
    pub calisma_mb: f64,
    pub tepe_mb: f64,
    pub cpu: f64,
    pub handle: u32,
    pub thread: u32,
    pub sayfa_hatasi: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct HamOlcum {
    pub ozel_mb: f64,
    pub calisma_mb: f64,
    pub tepe_mb: f64,
    pub handle: u32,
    pub sayfa_hatasi: u32,
    pub cpu_100ns: u64,
}

#[derive(Deserialize)]
struct IzleIstek {
    pid: u32,
    #[serde(default)]
    ad: String,
    #[serde(default = "varsayilan_aralik")]
    aralik_ms: u64,
    #[serde(default = "varsayilan_sure")]
    sure_sn: u64,
}
fn varsayilan_aralik() -> u64 { 500 }
fn varsayilan_sure() -> u64 { 30 }

pub async fn cagir(is: &str, veri: Value, b: Baglam) -> Sonuc {
    match is {
        "surecler" => {
            let suzgec: String = veri.as_str().unwrap_or("").to_ascii_lowercase();
            b.arkada(move |_| {
                let mut l = surecleri_listele();
                if !suzgec.is_empty() {
                    l.retain(|s| s.ad.to_ascii_lowercase().contains(&suzgec) || s.pid.to_string().contains(&suzgec) || s.calisma_zamani.to_ascii_lowercase().contains(&suzgec));
                }
                Ok(json!(l))
            })
            .await
        }
        "izle" => {
            let i: IzleIstek = oku(veri)?;
            izle(&b, i).await
        }
        _ => Err(bilinmeyen(is)),
    }
}

fn calisma_zamani_tahmin(ad: &str) -> &'static str {
    let k = ad.to_ascii_lowercase();
    if k.contains("dotnet") || k.ends_with(".vshost.exe") || k.contains("iisexpress") || k.contains("w3wp") {
        ".NET / CLR"
    } else if k.starts_with("node") || k.contains("bun") || k.contains("deno") || k.contains("electron") {
        "Node / V8"
    } else if k.starts_with("python") || k.contains("uvicorn") || k.contains("gunicorn") {
        "Python"
    } else if k.starts_with("java") || k.starts_with("javaw") {
        "JVM"
    } else if k.contains("postgres") || k.contains("mysqld") || k.contains("sqlservr") || k.contains("mongod") || k.contains("redis") {
        "Veritabanı"
    } else if k.contains("msedgewebview") || k.contains("chrome") || k.contains("msedge") {
        "WebView / Tarayıcı"
    } else {
        "Yerel / Native"
    }
}

#[cfg(windows)]
pub fn tek_olcum(pid: u32) -> Option<HamOlcum> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, FILETIME},
        System::{
            ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX},
            Threading::{GetProcessHandleCount, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
        },
    };
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut mem: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        mem.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let ok_mem = K32GetProcessMemoryInfo(h, (&raw mut mem).cast(), mem.cb) != 0;

        let mut handle = 0u32;
        GetProcessHandleCount(h, &mut handle);

        let (mut cr, mut ex, mut kt, mut ut): (FILETIME, FILETIME, FILETIME, FILETIME) =
            (std::mem::zeroed(), std::mem::zeroed(), std::mem::zeroed(), std::mem::zeroed());
        let ok_cpu = GetProcessTimes(h, &mut cr, &mut ex, &mut kt, &mut ut) != 0;
        CloseHandle(h);
        if !ok_mem {
            return None;
        }
        let ft = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | (f.dwLowDateTime as u64);
        let cpu_100ns = if ok_cpu { ft(kt).saturating_add(ft(ut)) } else { 0 };
        let mb = |b: usize| ((b as f64 / 1_048_576.0) * 100.0).round() / 100.0;
        Some(HamOlcum {
            ozel_mb: mb(mem.PrivateUsage),
            calisma_mb: mb(mem.WorkingSetSize),
            tepe_mb: mb(mem.PeakWorkingSetSize),
            handle,
            sayfa_hatasi: mem.PageFaultCount,
            cpu_100ns,
        })
    }
}

#[cfg(windows)]
fn cekirdek_sayisi() -> f64 {
    use windows_sys::Win32::System::SystemInformation::{GetSystemInfo, SYSTEM_INFO};
    unsafe {
        let mut s: SYSTEM_INFO = std::mem::zeroed();
        GetSystemInfo(&mut s);
        (s.dwNumberOfProcessors.max(1)) as f64
    }
}

#[cfg(windows)]
pub fn surecleri_listele() -> Vec<SurecBilgi> {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS},
    };
    let mut liste = Vec::new();
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return liste;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snap, &mut e) != 0 {
            loop {
                let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                let ad = String::from_utf16_lossy(&e.szExeFile[..len]);
                let pid = e.th32ProcessID;
                if pid > 4 {
                    if let Some(m) = tek_olcum(pid) {
                        liste.push(SurecBilgi {
                            pid,
                            calisma_zamani: calisma_zamani_tahmin(&ad),
                            ad,
                            ozel_mb: m.ozel_mb,
                            calisma_mb: m.calisma_mb,
                            handle: m.handle,
                            thread: e.cntThreads,
                        });
                    }
                }
                if Process32NextW(snap, &mut e) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
    }
    liste.sort_by(|a, b| b.ozel_mb.total_cmp(&a.ozel_mb).then_with(|| a.ad.cmp(&b.ad)));
    liste
}

#[cfg(windows)]
fn thread_sayisi(pid: u32) -> u32 {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS},
    };
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE || snap.is_null() {
            return 0;
        }
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut sonuc = 0u32;
        if Process32FirstW(snap, &mut e) != 0 {
            loop {
                if e.th32ProcessID == pid {
                    sonuc = e.cntThreads;
                    break;
                }
                if Process32NextW(snap, &mut e) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
        sonuc
    }
}

async fn izle(b: &Baglam, i: IzleIstek) -> Sonuc {
    let aralik = Duration::from_millis(i.aralik_ms.clamp(250, 5000));
    let azami = Duration::from_secs(i.sure_sn.clamp(5, 600));
    let cekirdek = cekirdek_sayisi();
    let ilk = tek_olcum(i.pid).ok_or_else(|| Hata::yeni("surec", format!("PID {} okunamadı. Süreç kapanmış ya da yönetici izni istiyor olabilir.", i.pid)))?;
    let surec_adi = if i.ad.is_empty() { format!("PID {}", i.pid) } else { format!("{} ({})", i.ad, i.pid) };

    let bas = Instant::now();
    let mut onceki_zaman = bas;
    let mut onceki_cpu = ilk.cpu_100ns;
    let mut ornekler: Vec<Ornek> = Vec::new();
    let mut kapandi = false;

    loop {
        let gecen = bas.elapsed();
        let Some(m) = tek_olcum(i.pid) else {
            kapandi = true;
            break;
        };
        let dt_sn = onceki_zaman.elapsed().as_secs_f64();
        let cpu = if dt_sn > 0.05 && m.cpu_100ns >= onceki_cpu {
            let d_cpu_sn = (m.cpu_100ns - onceki_cpu) as f64 / 10_000_000.0;
            ((d_cpu_sn / (dt_sn * cekirdek)) * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };
        onceki_zaman = Instant::now();
        onceki_cpu = m.cpu_100ns;

        let o = Ornek {
            sn: (gecen.as_secs_f64() * 10.0).round() / 10.0,
            ozel_mb: m.ozel_mb,
            calisma_mb: m.calisma_mb,
            tepe_mb: m.tepe_mb,
            cpu: (cpu * 10.0).round() / 10.0,
            handle: m.handle,
            thread: thread_sayisi(i.pid),
            sayfa_hatasi: m.sayfa_hatasi,
        };
        b.bildir(json!({ "ornek": o }));
        ornekler.push(o);

        if gecen >= azami {
            break;
        }
        tokio::select! {
            _ = b.iptal.cancelled() => break,
            _ = tokio::time::sleep(aralik) => {}
        }
    }

    let analiz = egilim_cozumle(&surec_adi, &ornekler);
    Ok(json!({
        "pid": i.pid,
        "hedef": surec_adi,
        "kapandi": kapandi,
        "ornekler": ornekler,
        "ozet": analiz.ozet,
        "ram_egim_mb_dk": analiz.ram_egim_mb_dk,
        "gc_dusus": analiz.gc_dusus,
        "handle_artis": analiz.handle_artis,
        "tepe_ram_mb": analiz.tepe_ram_mb,
        "ort_cpu": analiz.ort_cpu,
        "bulgular": analiz.bulgular,
        "sure": bas.elapsed().as_millis(),
    }))
}

struct Analiz {
    ozet: String,
    ram_egim_mb_dk: f64,
    gc_dusus: usize,
    handle_artis: i64,
    tepe_ram_mb: f64,
    ort_cpu: f64,
    bulgular: Vec<Bulgu>,
}

fn egilim_cozumle(hedef: &str, ornekler: &[Ornek]) -> Analiz {
    let mut bulgular = Vec::new();
    if ornekler.is_empty() {
        return Analiz { ozet: "Örnek alınamadı".into(), ram_egim_mb_dk: 0.0, gc_dusus: 0, handle_artis: 0, tepe_ram_mb: 0.0, ort_cpu: 0.0, bulgular };
    }
    let tepe_ram_mb = ornekler.iter().map(|o| o.ozel_mb).fold(0.0f64, f64::max);
    let ort_cpu = ornekler.iter().skip(1).map(|o| o.cpu).sum::<f64>() / (ornekler.len().saturating_sub(1).max(1)) as f64;
    let ort_cpu = (ort_cpu * 10.0).round() / 10.0;

    // Doğrusal regresyon: RAM (MB) vs zaman (saniye) -> MB/dakika eğimi
    let n = ornekler.len() as f64;
    let mean_x = ornekler.iter().map(|o| o.sn).sum::<f64>() / n;
    let mean_y = ornekler.iter().map(|o| o.ozel_mb).sum::<f64>() / n;
    let mut num = 0.0;
    let mut den = 0.0;
    for o in ornekler {
        let dx = o.sn - mean_x;
        num += dx * (o.ozel_mb - mean_y);
        den += dx * dx;
    }
    let egim_mb_sn = if den > 1e-6 { num / den } else { 0.0 };
    let ram_egim_mb_dk = ((egim_mb_sn * 60.0) * 100.0).round() / 100.0;

    // GC testere düşüş sayısı (ardışık örneklerde >= 1.5 MB düşüş)
    let mut gc_dusus = 0usize;
    for w in ornekler.windows(2) {
        if w[0].ozel_mb - w[1].ozel_mb >= 1.5 {
            gc_dusus += 1;
        }
    }

    let net_ram = ornekler.last().unwrap().ozel_mb - ornekler.first().unwrap().ozel_mb;
    let handle_artis = ornekler.last().unwrap().handle as i64 - ornekler.first().unwrap().handle as i64;
    let toplam_sn = ornekler.last().unwrap().sn;

    if ornekler.len() >= 8 && toplam_sn >= 5.0 && ram_egim_mb_dk >= 12.0 && net_ram >= 4.0 && gc_dusus == 0 {
        bulgular.push(RT_RAM_LEAK.bulgu(
            hedef,
            format!("+{:.1} MB/dk eğim (başlangıç {:.1} MB -> son {:.1} MB, GC geri kazanımı: 0)", ram_egim_mb_dk, ornekler.first().unwrap().ozel_mb, ornekler.last().unwrap().ozel_mb),
        ).canli_rol());
    }
    if tepe_ram_mb >= 1024.0 {
        bulgular.push(RT_RAM_HIGH.bulgu(hedef, format!("Tepe özel bellek: {:.1} MB", tepe_ram_mb)).canli_rol());
    }
    if ornekler.len() >= 8 && handle_artis >= 40 {
        bulgular.push(RT_HANDLE_LEAK.bulgu(
            hedef,
            format!("Handle sayısı {} -> {} (+{} artış)", ornekler.first().unwrap().handle, ornekler.last().unwrap().handle, handle_artis),
        ).canli_rol());
    }
    if ornekler.len() >= 6 && ort_cpu >= 80.0 {
        bulgular.push(RT_CPU_SUSTAINED.bulgu(hedef, format!("Ortalama CPU: %{:.1}", ort_cpu)).canli_rol());
    }

    let durum = if !bulgular.is_empty() {
        format!("{} bulgu · Tepe {:.1} MB · Ort CPU %{:.1}", bulgular.len(), tepe_ram_mb, ort_cpu)
    } else if gc_dusus > 0 {
        format!("Sağlıklı GC testeresi ({gc_dusus} temizlik) · Tepe {:.1} MB · Ort CPU %{:.1}", tepe_ram_mb, ort_cpu)
    } else {
        format!("Kararlı · Tepe {:.1} MB · Eğim {:+.1} MB/dk · Ort CPU %{:.1}", tepe_ram_mb, ram_egim_mb_dk, ort_cpu)
    };

    Analiz { ozet: durum, ram_egim_mb_dk, gc_dusus, handle_artis, tepe_ram_mb, ort_cpu, bulgular }
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn sizinti_ve_gc_testeresi_ayirt_edilir() {
        // Sürekli artan RAM -> sızıntı bulgusu üretmeli
        let sizinti: Vec<Ornek> = (0..12)
            .map(|i| Ornek { sn: i as f64, ozel_mb: 100.0 + i as f64 * 2.0, calisma_mb: 120.0, tepe_mb: 140.0, cpu: 15.0, handle: 100 + i * 5, thread: 8, sayfa_hatasi: 10 })
            .collect();
        let a = egilim_cozumle("app.exe (1)", &sizinti);
        assert!(a.bulgular.iter().any(|b| b.kural == "rt-ram-leak-slope"));
        assert!(a.bulgular.iter().any(|b| b.kural == "rt-handle-leak"));

        // Yükselip düşen testere -> sağlıklı GC
        let testere: Vec<Ornek> = [80.0, 84.0, 88.0, 81.0, 85.0, 89.0, 82.0, 86.0, 90.0, 81.5]
            .iter()
            .enumerate()
            .map(|(i, &mb)| Ornek { sn: i as f64, ozel_mb: mb, calisma_mb: mb + 10.0, tepe_mb: 100.0, cpu: 12.0, handle: 120, thread: 8, sayfa_hatasi: 5 })
            .collect();
        let b = egilim_cozumle("api.exe (2)", &testere);
        assert_eq!(b.gc_dusus, 3);
        assert!(b.bulgular.is_empty());
    }
}
