//! Çoklu API Yük & Stres Testi + Eşzamanlı Hedef Süreç RAM/CPU İzleyici.

use crate::{
    ag,
    bulgu::{Bulgu, Kural},
    hata::{Hata, Sonuc},
    http::{self, Istek},
    modul::{Baglam, bilinmeyen, oku},
    moduller::canli_profil,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    sync::{Arc, Mutex, atomic::{AtomicUsize, Ordering}},
    time::Instant,
};

kural!(API_P99_SLOW, "api-p99-latency-high", "API", "SRE", 7.8,
    "Yük altında yüksek p99 uç gecikmesi (> 500 ms)",
    "İsteklerin en yavaş %1'lik dilimi (p99) 500 ms eşiğini aştı. Veritabanı kilidi, N+1 sorgu, senkron I/O veya GC duraklaması kuyruk gecikmesine neden oluyor.",
    "Yavaş uç noktalarda SQL indekslerini, SQLite WAL / bağlantı havuzunu, önbellekleme ve asenkron iş akışını iyileştir.");

kural!(API_ERROR_RATE, "api-error-rate-high", "API", "SRE", 8.8,
    "Yük testinde yüksek hata oranı (> %1)",
    "Eşzamanlı trafik altında isteklerin %1'inden fazlası başarısız oldu (5xx veya bağlantı hatası). Sistem gerçek trafik patlamasına dayanamıyor.",
    "Bağlantı havuzu sınırlarını, veritabanı kilit sürelerini (busy_timeout) ve sunucu concurrency limitlerini gözden geçir.");

kural!(API_5XX_FAILURE, "api-5xx-server-error", "API", "MS-WAF", 9.0,
    "Yük altında sunucu 5xx (Internal Server Error) döndürdü",
    "Eşzamanlı isteklerde sunucu işlenmeyen istisna veya kaynak tükenmesi sebebiyle 5xx hata kodu üretti.",
    "Sunucu loglarındaki 5xx yığın izini (stack trace) incele; yarış koşulu (race condition), JSON dosya çakışması veya DB kilit hatasını gider.");

kural!(API_RAM_SPIKE, "api-ram-spike-load", "MEM", "DOTNET-GC", 7.6,
    "API yük testi sırasında sunucu belleği keskin biçimde şişti (+40 MB üstü)",
    "Seçilen yerel sunucu sürecinin özel belleği yük patlamasında yüksek artış gösterdi ve test sonunda geri inmedi; istek başına büyük nesne/önbellek sızıntısı olabilir.",
    "İstek gövdelerini stream ile işle, geçici tamponları `ArrayPool`/kısıtlı havuzla yönet ve bellek içi önbelleklere boyut sınırı koy.");

kural!(API_NO_RATE_LIMIT, "api-no-rate-limit-burst", "API", "MS-WAF", 5.2,
    "Yoğun patlama testinde hiç hız sınırlaması (HTTP 429) görülmedi",
    "100+ hızlı eşzamanlı isteğe rağmen sunucu hiçbir 429 (Too Many Requests) veya hız koruma başlığı döndürmedi; ani trafik patlamaları arka ucu boğabilir.",
    "Özellikle yazma ve ağır okuma uç noktalarına token-bucket / sliding-window rate limiter ve backpressure ekle.");

pub fn kurallar() -> Vec<&'static Kural> {
    vec![&API_P99_SLOW, &API_ERROR_RATE, &API_5XX_FAILURE, &API_RAM_SPIKE, &API_NO_RATE_LIMIT]
}

#[derive(Deserialize, Clone)]
struct HedefGirdi {
    #[serde(default)]
    ad: String,
    #[serde(default = "varsayilan_get")]
    yontem: String,
    url: String,
    #[serde(default)]
    basliklar: Vec<(String, String)>,
    #[serde(default)]
    govde: String,
    #[serde(default = "varsayilan_agirlik")]
    agirlik: usize,
}
fn varsayilan_get() -> String { "GET".into() }
fn varsayilan_agirlik() -> usize { 1 }

#[derive(Deserialize)]
struct YukIstek {
    hedefler: Vec<HedefGirdi>,
    #[serde(default = "varsayilan_toplam")]
    toplam_istek: usize,
    #[serde(default = "varsayilan_es")]
    eszamanli: usize,
    #[serde(default = "varsayilan_zaman")]
    zaman_asimi_ms: u64,
    #[serde(default)]
    pid: Option<u32>,
}
fn varsayilan_toplam() -> usize { 200 }
fn varsayilan_es() -> usize { 16 }
fn varsayilan_zaman() -> u64 { 8000 }

#[derive(Default)]
struct UcSayac {
    ad: String,
    yontem: String,
    url: String,
    sureler_ms: Vec<f64>,
    kod_2xx: usize,
    kod_3xx: usize,
    kod_4xx: usize,
    kod_429: usize,
    kod_5xx: usize,
    ag_hatasi: usize,
    zaman_asimi: usize,
}

#[derive(Serialize)]
struct UcSonuc {
    ad: String,
    yontem: String,
    url: String,
    istek: usize,
    rps: f64,
    ort_ms: f64,
    p50_ms: f64,
    p95_ms: f64,
    p99_ms: f64,
    max_ms: f64,
    kod_2xx: usize,
    kod_4xx: usize,
    kod_429: usize,
    kod_5xx: usize,
    hata: usize,
}

pub async fn cagir(is: &str, veri: Value, b: Baglam) -> Sonuc {
    match is {
        "calistir" => {
            let i: YukIstek = oku(veri)?;
            calistir(&b, i).await
        }
        "surecler" => {
            b.arkada(|_| Ok(json!(canli_profil::surecleri_listele()))).await
        }
        _ => Err(bilinmeyen(is)),
    }
}

fn yuzdelik(sirali: &[f64], p: f64) -> f64 {
    if sirali.is_empty() {
        return 0.0;
    }
    let idx = ((sirali.len() - 1) as f64 * p).round() as usize;
    (sirali[idx.min(sirali.len() - 1)] * 10.0).round() / 10.0
}

async fn calistir(b: &Baglam, i: YukIstek) -> Sonuc {
    if i.hedefler.is_empty() {
        return Err(Hata::yeni("veri", "En az bir API adresi ekle."));
    }
    let toplam = i.toplam_istek.clamp(1, 10_000);
    let eszamanli = i.eszamanli.clamp(1, 200).min(toplam);
    let zaman_asimi = i.zaman_asimi_ms.clamp(500, 60_000);

    // Tüm adresleri baştan doğrula ve izin denetimi yap (dış adres varsa tek seferde sorulur)
    let mut hazir: Vec<(usize, Istek)> = Vec::new();
    let mut sayaclar: Vec<UcSayac> = Vec::new();
    for (idx, h) in i.hedefler.iter().enumerate() {
        let u = ag::adres_oku(&h.url)?;
        let adresler = ag::coz(&u).await?;
        let host = u.host_str().unwrap_or("");
        b.cekirdek.izin.denetle(host, &adresler.iter().map(std::net::SocketAddr::ip).collect::<Vec<_>>())?;

        let mut istek = Istek::al(u).yontemle(&h.yontem.to_uppercase()).surede_ms(zaman_asimi).yonlendirmesiz();
        istek.basliklar = h.basliklar.clone();
        if !h.govde.is_empty() {
            istek.govde = h.govde.as_bytes().to_vec();
            if !istek.basliklar.iter().any(|(a, _)| a.eq_ignore_ascii_case("content-type")) {
                istek.basliklar.push(("Content-Type".into(), "application/json".into()));
            }
        }
        let agirlik = h.agirlik.clamp(1, 20);
        for _ in 0..agirlik {
            hazir.push((idx, istek.clone()));
        }
        sayaclar.push(UcSayac {
            ad: if h.ad.trim().is_empty() { format!("{} {}", h.yontem.to_uppercase(), h.url) } else { h.ad.trim().into() },
            yontem: h.yontem.to_uppercase(),
            url: h.url.clone(),
            ..UcSayac::default()
        });
    }

    let pid_bas = i.pid.and_then(canli_profil::tek_olcum).map(|m| m.ozel_mb);
    let pid_tepe = Arc::new(Mutex::new(pid_bas.unwrap_or(0.0)));
    let sayaclar = Arc::new(Mutex::new(sayaclar));
    let hazir = Arc::new(hazir);
    let sira = Arc::new(AtomicUsize::new(0));
    let biten = Arc::new(AtomicUsize::new(0));
    let hata_say = Arc::new(AtomicUsize::new(0));

    let bas = Instant::now();

    // İlerleme ve opsiyonel PID bellek gözcüsü
    let b_iz = b.clone();
    let biten_iz = biten.clone();
    let hata_iz = hata_say.clone();
    let tepe_iz = pid_tepe.clone();
    let pid_opt = i.pid;
    let gozcu = tokio::spawn(async move {
        let mut int = tokio::time::interval(std::time::Duration::from_millis(160));
        loop {
            int.tick().await;
            let tam = biten_iz.load(Ordering::Relaxed);
            let sn = bas.elapsed().as_secs_f64().max(0.05);
            let ram = pid_opt.and_then(canli_profil::tek_olcum).map(|m| {
                let mut t = tepe_iz.lock().unwrap();
                if m.ozel_mb > *t { *t = m.ozel_mb; }
                m.ozel_mb
            });
            b_iz.bildir(json!({
                "tamamlanan": tam,
                "toplam": toplam,
                "rps": ((tam as f64 / sn) * 10.0).round() / 10.0,
                "hata": hata_iz.load(Ordering::Relaxed),
                "ram_mb": ram,
            }));
            if tam >= toplam || b_iz.durdu() {
                break;
            }
        }
    });

    // Eşzamanlı işçiler
    let mut set = tokio::task::JoinSet::new();
    for _ in 0..eszamanli {
        let b_w = b.clone();
        let hazir_w = hazir.clone();
        let say_w = sayaclar.clone();
        let sira_w = sira.clone();
        let biten_w = biten.clone();
        let hata_w = hata_say.clone();
        set.spawn(async move {
            loop {
                if b_w.durdu() {
                    break;
                }
                let no = sira_w.fetch_add(1, Ordering::Relaxed);
                if no >= toplam {
                    break;
                }
                let (uc_idx, ref istek) = hazir_w[no % hazir_w.len()];
                let t0 = Instant::now();
                let sonuc = http::gonder(&b_w, istek).await;
                let ms = t0.elapsed().as_secs_f64() * 1000.0;

                let mut g = say_w.lock().unwrap();
                let u = &mut g[uc_idx];
                match sonuc {
                    Ok(y) => {
                        u.sureler_ms.push(ms);
                        match y.durum {
                            200..=299 => u.kod_2xx += 1,
                            300..=399 => u.kod_3xx += 1,
                            429 => u.kod_429 += 1,
                            400..=499 => u.kod_4xx += 1,
                            500..=599 => { u.kod_5xx += 1; hata_w.fetch_add(1, Ordering::Relaxed); }
                            _ => {}
                        }
                    }
                    Err(e) if e.kod == "iptal" => break,
                    Err(e) if e.kod == "zaman" => {
                        u.zaman_asimi += 1;
                        hata_w.fetch_add(1, Ordering::Relaxed);
                    }
                    Err(_) => {
                        u.ag_hatasi += 1;
                        hata_w.fetch_add(1, Ordering::Relaxed);
                    }
                }
                biten_w.fetch_add(1, Ordering::Relaxed);
            }
        });
    }
    while set.join_next().await.is_some() {}
    gozcu.abort();

    let toplam_sn = bas.elapsed().as_secs_f64().max(0.001);
    let pid_son = i.pid.and_then(canli_profil::tek_olcum).map(|m| m.ozel_mb);
    let tepe_mb = *pid_tepe.lock().unwrap();

    let mut tum_sureler = Vec::new();
    let mut uc_sonuclar = Vec::new();
    let mut top_istek = 0usize;
    let mut top_5xx = 0usize;
    let mut top_429 = 0usize;
    let mut top_hata = 0usize;
    let mut bulgular: Vec<Bulgu> = Vec::new();

    {
        let mut g = sayaclar.lock().unwrap();
        for u in g.iter_mut() {
            u.sureler_ms.sort_by(f64::total_cmp);
            tum_sureler.extend_from_slice(&u.sureler_ms);
            let istek = u.kod_2xx + u.kod_3xx + u.kod_4xx + u.kod_429 + u.kod_5xx + u.ag_hatasi + u.zaman_asimi;
            let hata = u.kod_5xx + u.ag_hatasi + u.zaman_asimi;
            let ort = if u.sureler_ms.is_empty() { 0.0 } else { u.sureler_ms.iter().sum::<f64>() / u.sureler_ms.len() as f64 };
            let p50 = yuzdelik(&u.sureler_ms, 0.50);
            let p95 = yuzdelik(&u.sureler_ms, 0.95);
            let p99 = yuzdelik(&u.sureler_ms, 0.99);
            let max = u.sureler_ms.last().copied().unwrap_or(0.0);
            top_istek += istek;
            top_5xx += u.kod_5xx;
            top_429 += u.kod_429;
            top_hata += hata;

            if p99 > 500.0 {
                bulgular.push(API_P99_SLOW.bulgu(&u.url, format!("p99 = {:.1} ms, p95 = {:.1} ms, ort = {:.1} ms ({istek} istek)", p99, p95, ort)));
            }
            if u.kod_5xx > 0 {
                bulgular.push(API_5XX_FAILURE.bulgu(&u.url, format!("{} adet 5xx sunucu hatası ({istek} istek içinde)", u.kod_5xx)));
            }
            if istek >= 20 && (hata as f64 / istek as f64) > 0.01 && u.kod_5xx == 0 {
                bulgular.push(API_ERROR_RATE.bulgu(&u.url, format!("Hata oranı %{:.1} ({} ağ hatası, {} zaman aşımı)", (hata as f64 / istek as f64) * 100.0, u.ag_hatasi, u.zaman_asimi)));
            }

            uc_sonuclar.push(UcSonuc {
                ad: u.ad.clone(),
                yontem: u.yontem.clone(),
                url: u.url.clone(),
                istek,
                rps: ((istek as f64 / toplam_sn) * 10.0).round() / 10.0,
                ort_ms: (ort * 10.0).round() / 10.0,
                p50_ms: p50,
                p95_ms: p95,
                p99_ms: p99,
                max_ms: (max * 10.0).round() / 10.0,
                kod_2xx: u.kod_2xx,
                kod_4xx: u.kod_4xx,
                kod_429: u.kod_429,
                kod_5xx: u.kod_5xx,
                hata,
            });
        }
    }

    tum_sureler.sort_by(f64::total_cmp);
    let genel_rps = ((top_istek as f64 / toplam_sn) * 10.0).round() / 10.0;
    let genel_p50 = yuzdelik(&tum_sureler, 0.50);
    let genel_p95 = yuzdelik(&tum_sureler, 0.95);
    let genel_p99 = yuzdelik(&tum_sureler, 0.99);
    let hata_orani = if top_istek == 0 { 0.0 } else { ((top_hata as f64 / top_istek as f64) * 1000.0).round() / 10.0 };

    if top_istek >= 100 && top_429 == 0 && top_hata == 0 {
        let ana_url = i.hedefler[0].url.clone();
        bulgular.push(API_NO_RATE_LIMIT.bulgu(ana_url, format!("{top_istek} eşzamanlı istek ({eszamanli} işçi) hiç 429 hız sınırı olmadan geçti")).canli_rol());
    }

    if let (Some(bas_mb), Some(son_mb)) = (pid_bas, pid_son) {
        let tepe = tepe_mb.max(bas_mb).max(son_mb);
        if tepe - bas_mb >= 40.0 {
            bulgular.push(API_RAM_SPIKE.bulgu(
                format!("PID {}", i.pid.unwrap()),
                format!("Yük testi öncesi {:.1} MB -> tepe {:.1} MB -> sonrası {:.1} MB (+{:.1} MB sıçrama)", bas_mb, tepe, son_mb, tepe - bas_mb),
            ).canli_rol());
        }
    }

    let ozet = format!("{top_istek} istek · {genel_rps} RPS · p95 {genel_p95} ms · p99 {genel_p99} ms · Hata %{hata_orani}");
    Ok(json!({
        "hedef": if i.hedefler.len() == 1 { i.hedefler[0].url.clone() } else { format!("{} API uç noktası ({})", i.hedefler.len(), i.hedefler[0].url) },
        "ozet": ozet,
        "toplam_istek": top_istek,
        "rps": genel_rps,
        "p50_ms": genel_p50,
        "p95_ms": genel_p95,
        "p99_ms": genel_p99,
        "hata_orani": hata_orani,
        "kod_5xx": top_5xx,
        "kod_429": top_429,
        "pid_ram": pid_bas.map(|bas_m| json!({ "bas": bas_m, "tepe": tepe_mb.max(bas_m), "son": pid_son.unwrap_or(bas_m) })),
        "uclar": uc_sonuclar,
        "bulgular": bulgular,
        "sure": bas.elapsed().as_millis(),
    }))
}

#[cfg(test)]
mod testler {
    use super::*;
    use tokio::{io::{AsyncReadExt, AsyncWriteExt}, net::TcpListener};

    #[tokio::test]
    async fn coklu_api_yuk_testi_calisir() {
        let d = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = d.local_addr().unwrap().port();
        tokio::spawn(async move {
            while let Ok((mut s, _)) = d.accept().await {
                tokio::spawn(async move {
                    let mut buf = [0u8; 1024];
                    let n = s.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let resp = if req.contains("/fail") {
                        "HTTP/1.1 500 Err\r\nContent-Length: 3\r\n\r\nerr"
                    } else {
                        "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok"
                    };
                    let _ = s.write_all(resp.as_bytes()).await;
                });
            }
        });
        let b = Baglam::deneme();
        let s = calistir(&b, YukIstek {
            hedefler: vec![
                HedefGirdi { ad: "Sağlık".into(), yontem: "GET".into(), url: format!("http://127.0.0.1:{port}/health"), basliklar: vec![], govde: String::new(), agirlik: 2 },
                HedefGirdi { ad: "Hatalı".into(), yontem: "GET".into(), url: format!("http://127.0.0.1:{port}/fail"), basliklar: vec![], govde: String::new(), agirlik: 1 },
            ],
            toplam_istek: 18,
            eszamanli: 4,
            zaman_asimi_ms: 4000,
            pid: None,
        }).await.unwrap();
        assert_eq!(s["toplam_istek"], 18);
        assert!(s["kod_5xx"].as_u64().unwrap() > 0);
        assert!(s["bulgular"].as_array().unwrap().iter().any(|x| x["kural"] == "api-5xx-server-error"));
    }
}
