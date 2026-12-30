#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Code Workbench masaüstü kabuğu. Ortak ekranlar `../arayuz`, denetim modülleri `../moduller` içindedir.

#[macro_use]
mod bulgu;
mod acilis;
mod ag;
mod agac;
mod baglam;
mod bilgi_bankasi;
mod dosya;
mod guncelleme;
mod hata;
mod hatalar;
mod http;
mod izin;
mod kayit;
mod komut;
mod maske;
mod mcp;
mod modul;
mod rontgen;
mod surec;
mod tls;

mod moduller {
    include!(concat!(env!("OUT_DIR"), "/moduller.rs"));
}

use hata::{Hata, Sonuc};
use modul::{Baglam, Cekirdek, bilinmeyen, oku};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{path::PathBuf, sync::{Arc, atomic::{AtomicU32, Ordering}}, time::{SystemTime, UNIX_EPOCH}};
use tauri::{AppHandle, Manager, State, ipc::Channel};
use tauri_plugin_dialog::DialogExt;

const ACILIS: acilis::Tema = acilis::Tema {
    ad: "Code Workbench",
    resim: include_bytes!("acilis.png"),
    vurgu: 0x7A4DFF,
    yazi: 0xF2EEFF,
    soluk: 0x8F89B0,
    ray: 0x1D1640,
};

#[tauri::command]
async fn cagir(app: AppHandle, c: State<'_, Arc<Cekirdek>>, no: u32, modul: String, is: String, veri: Value, kanal: Channel<Value>) -> Sonuc<(u32, Value)> {
    if !matches!((modul.as_str(), is.as_str()), ("cekirdek", "acilis" | "acilis_bitti" | "kayitlar" | "moduller" | "surum")) {
        hatalar::adim(&format!("{modul}/{is}"));
    }
    let ileti = Arc::new(AtomicU32::new(0));
    let sayac = ileti.clone();
    let bildir = move |v| {
        sayac.fetch_add(1, Ordering::SeqCst);
        drop(kanal.send(v));
    };
    let sonuc = c
        .yurut(no, bildir, move |b| async move {
            if modul == "cekirdek" {
                cekirdek_isi(app, &is, veri, b).await
            } else {
                moduller::cagir(&modul, &is, veri, b).await
            }
        })
        .await?;
    Ok((ileti.load(Ordering::SeqCst), sonuc))
}

#[tauri::command]
fn durdur(c: State<'_, Arc<Cekirdek>>, no: u32) {
    c.durdur(no);
}

async fn cekirdek_isi(app: AppHandle, is: &str, veri: Value, b: Baglam) -> Sonuc {
    #[derive(Deserialize)]
    struct Yazilacak {
        ad: String,
        icerik: String,
    }
    match is {
        "moduller" => Ok(json!(moduller::LISTE)),
        "kurallar" => Ok(moduller::kurallar().into_iter().flat_map(|(modul, l)| l.into_iter().map(move |k| k.tanim(modul))).collect()),
        "izin_ver" => {
            b.cekirdek.izin.ver(&oku::<String>(veri)?);
            Ok(Value::Null)
        }
        "klasor_sec" => Ok(json!(sec(|t| app.dialog().file().pick_folder(t)).await?)),
        "dosya_sec" => Ok(json!(sec(|t| app.dialog().file().pick_file(t)).await?)),
        "dosya_yaz" => {
            let y: Yazilacak = oku(veri)?;
            let uzanti = y.ad.rsplit('.').next().unwrap_or("txt").to_string();
            let yol = sec(|t| app.dialog().file().set_file_name(&y.ad).add_filter(uzanti.to_uppercase(), &[&uzanti]).save_file(t)).await?;
            let Some(yol) = yol else { return Ok(Value::Null) };
            tokio::fs::write(&yol, y.icerik).await.map_err(|e| Hata::yeni("dosya", format!("Dosya yazılamadı: {e}")))?;
            Ok(json!(yol))
        }
        "exe_yolu" => Ok(json!(std::env::current_exe().ok().map(|p| p.display().to_string()).unwrap_or_else(|| "CodeWorkbench.exe".into()))),
        "kayitlar" => b.arkada(|b| Ok(Value::Array(b.cekirdek.kayit.hepsi()))).await,
        "kayit_ekle" => {
            let Value::Object(mut v) = veri else { return Err("Kayıt biçimi hatalı.".into()) };
            v.insert("zaman".into(), json!(SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)));
            let v = Value::Object(v);
            b.cekirdek.kayit.ekle(&v)?;
            Ok(v)
        }
        "kayit_sil" => b.cekirdek.kayit.sil().map(|()| Value::Null),
        "guncelleme_bekliyor" => Ok(json!(app.state::<guncelleme::Guncelleme>().bekliyor())),
        "guncelleme_hazirla" => Ok(json!(app.state::<guncelleme::Guncelleme>().hazirla(&app).await?)),
        "guncelle" => app.state::<guncelleme::Guncelleme>().kur_ve_ac(&app).await.map(|()| Value::Null),
        "acilis" => {
            let (metin, oran): (String, f32) = oku(veri)?;
            acilis::adim(metin, oran);
            Ok(Value::Null)
        }
        "acilis_bitti" => {
            b.arkada(|_| {
                acilis::dolsun();
                Ok(Value::Null)
            })
            .await?;
            goster(&app);
            Ok(Value::Null)
        }
        "surum" => Ok(json!(app.package_info().version.to_string())),
        "rontgen" => {
            let klasor: String = oku(veri)?;
            b.arkada(move |b| {
                let kok = dosya::klasor_ac(&klasor)?;
                Ok(json!(rontgen::rontgen_cikar(&b, &kok, true)?))
            })
            .await
        }
        "proje_kararlar" => {
            let klasor: String = oku(veri)?;
            b.arkada(move |_| {
                let kok = dosya::klasor_ac(&klasor)?;
                Ok(json!(baglam::ProjeBellek::yukle(&kok)))
            })
            .await
        }
        "proje_karar_ekle" => {
            #[derive(Deserialize)]
            struct KararIstek {
                klasor: String,
                kural: String,
                yer: String,
                satir: Option<usize>,
                gerekce: String,
            }
            let i: KararIstek = oku(veri)?;
            b.arkada(move |_| {
                let kok = dosya::klasor_ac(&i.klasor)?;
                let mut bellek = baglam::ProjeBellek::yukle(&kok);
                bellek
                    .karar_ekle(baglam::ProjeKarar {
                        kural: i.kural,
                        yer: i.yer,
                        satir: i.satir,
                        durum: "bilincli".into(),
                        gerekce: i.gerekce,
                        zaman: String::new(),
                    })
                    .and_then(|()| bellek.kaydet(&kok))
                    .map_err(|e| Hata::yeni("karar", e))?;
                Ok(json!(bellek))
            })
            .await
        }
        "proje_karar_sil" => {
            #[derive(Deserialize)]
            struct SilIstek {
                klasor: String,
                indeks: usize,
            }
            let i: SilIstek = oku(veri)?;
            b.arkada(move |_| {
                let kok = dosya::klasor_ac(&i.klasor)?;
                let mut bellek = baglam::ProjeBellek::yukle(&kok);
                if i.indeks < bellek.kararlar.len() {
                    bellek.kararlar.remove(i.indeks);
                    bellek.kaydet(&kok).map_err(|e| Hata::yeni("karar", e))?;
                }
                Ok(json!(bellek))
            })
            .await
        }
        _ => Err(bilinmeyen(is)),
    }
}

async fn sec(ac: impl FnOnce(Box<dyn FnOnce(Option<tauri_plugin_dialog::FilePath>) + Send>)) -> Sonuc<Option<PathBuf>> {
    let (yolla, al) = tokio::sync::oneshot::channel();
    ac(Box::new(move |y| drop(yolla.send(y))));
    let y = al.await.ok().flatten();
    y.map(|y| y.into_path().map_err(|e| Hata::yeni("dosya", e.to_string()))).transpose()
}

fn main() {
    if let Some(kod) = komut::calistir() {
        std::process::exit(kod);
    }
    let baglam = tauri::generate_context!();
    hatalar::kur("CodeWorkbench", &baglam.package_info().version.to_string());
    let deneme = std::env::var_os("CODE_WORKBENCH_DENEME").map(PathBuf::from);
    if deneme.is_none() && !acilis::zaten_acik(&baglam.config().identifier) {
        acilis::ac(&ACILIS, false);
        acilis::adim("Rust denetim çekirdeği başlatılıyor", 0.05);
    }
    tauri::Builder::default()
        .plugin(if deneme.is_some() { bos() } else { tauri_plugin_single_instance::init(|app, _, _| one_getir(app)) })
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            let klasor = match deneme {
                Some(k) => k,
                None => app.path().app_data_dir()?,
            };
            app.manage(guncelleme::Guncelleme::kur(&klasor));
            app.manage(Arc::new(Cekirdek::kur(&klasor)?));
            acilis::adim("Arayüz motoru açılıyor", 0.12);
            let kol = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(12));
                if kol.get_webview_window("main").is_some_and(|p| !p.is_visible().unwrap_or(true)) {
                    goster(&kol);
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![cagir, durdur, hatalar::hata_yaz, hatalar::hata_adim, hatalar::hata_nabiz])
        .build(baglam)
        .expect("uygulama açılamadı")
        .run(|_, o| {
            if let tauri::RunEvent::Exit = o {
                hatalar::kapandi();
            }
        });
}

fn goster(app: &AppHandle) {
    if let Some(p) = app.get_webview_window("main") {
        if std::env::var_os("CODE_WORKBENCH_DENEME").is_none() {
            let _ = p.maximize();
        }
        let _ = p.show();
        if std::env::var_os("CODE_WORKBENCH_DENEME").is_none() {
            let _ = p.set_focus();
        }
    }
    acilis::kapat();
}

fn bos() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("bos").build()
}

fn one_getir(app: &AppHandle) {
    if let Some(p) = app.get_webview_window("main") {
        let _ = p.unminimize();
        let _ = p.set_focus();
    }
}
