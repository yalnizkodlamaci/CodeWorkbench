//! Adres çözme ve bağlanma. Her bağlantı `izin` denetiminden geçer, her evrenin süresi ayrı ölçülür.

use crate::{hata::{Hata, Sonuc}, modul::Baglam, tls};
use std::{io, net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr}, time::Duration};
use tokio::{io::{AsyncRead, AsyncWrite}, net::TcpStream, task::JoinSet, time::Instant};
use url::{Host, Url};

pub trait Akis: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Akis for T {}

pub struct Baglanti {
    pub akis: Box<dyn Akis>,
    #[allow(dead_code)]
    pub ip: SocketAddr,
    pub dns: Duration,
    pub tcp: Duration,
    pub tls: Duration,
}

pub fn adres_oku(metin: &str) -> Sonuc<Url> {
    let metin = metin.trim();
    if metin.is_empty() {
        return Err(Hata::yeni("adres", "Önce bir adres yaz. Örnek: http://localhost:3000/api"));
    }
    let tam = if metin.contains("://") { metin.to_string() } else { format!("http://{metin}") };
    let u = Url::parse(&tam).map_err(|_| Hata::yeni("adres", "Adres okunamadı. Örnek: http://localhost:3000/api"))?;
    if !matches!(u.scheme(), "http" | "https") {
        return Err(Hata::yeni("adres", "Adres http:// ya da https:// ile başlamalı."));
    }
    Ok(u)
}

pub fn kisa(u: &Url) -> String {
    match u.port() {
        Some(p) => format!("{}:{p}", u.host_str().unwrap_or("")),
        None => u.host_str().unwrap_or("").into(),
    }
}

pub async fn coz(u: &Url) -> Sonuc<Vec<SocketAddr>> {
    let kapi = u.port_or_known_default().unwrap_or(80);
    let mut l: Vec<SocketAddr> = match u.host() {
        Some(Host::Ipv4(ip)) => vec![(ip, kapi).into()],
        Some(Host::Ipv6(ip)) => vec![(ip, kapi).into()],
        Some(Host::Domain(ad)) => tokio::net::lookup_host((ad, kapi)).await.map(Iterator::collect).unwrap_or_default(),
        None => vec![],
    };
    for a in &mut l {
        if a.ip().is_unspecified() {
            a.set_ip(if a.is_ipv4() { IpAddr::V4(Ipv4Addr::LOCALHOST) } else { IpAddr::V6(Ipv6Addr::LOCALHOST) });
        }
    }
    if l.is_empty() {
        return Err(Hata::yeni("ad", format!("{} adı bulunamadı.", u.host_str().unwrap_or(""))));
    }
    Ok(l)
}

pub async fn ac(b: &Baglam, u: &Url, sertifika_sart: bool) -> Sonuc<Baglanti> {
    let bas = Instant::now();
    let adresler = coz(u).await?;
    let host = u.host_str().unwrap_or("");
    b.cekirdek.izin.denetle(host, &adresler.iter().map(SocketAddr::ip).collect::<Vec<_>>())?;
    let dns = bas.elapsed();
    let bas = Instant::now();
    let (tcp_akisi, ip) = tcp(adresler).await.map_err(|e| baglanti_hatasi(&e, u))?;
    let tcp = bas.elapsed();
    if u.scheme() != "https" {
        return Ok(Baglanti { akis: Box::new(tcp_akisi), ip, dns, tcp, tls: Duration::ZERO });
    }
    let bas = Instant::now();
    let sart = sertifika_sart && !crate::izin::yerel(&ip.ip());
    let akis = tls::sar(tcp_akisi, host, sart).await?;
    Ok(Baglanti { akis: Box::new(akis), ip, dns, tcp, tls: bas.elapsed() })
}

pub async fn tcp(adresler: Vec<SocketAddr>) -> io::Result<(TcpStream, SocketAddr)> {
    let mut kalan = adresler.into_iter();
    let mut deneme = JoinSet::new();
    let mut son = io::Error::from(io::ErrorKind::AddrNotAvailable);
    loop {
        if let Some(a) = kalan.next() {
            deneme.spawn(async move { tek_tcp(a).await.map(|s| (s, a)) });
        }
        let sonuc = if kalan.len() > 0 {
            match tokio::time::timeout(Duration::from_millis(60), deneme.join_next()).await {
                Ok(r) => r,
                Err(_) => continue,
            }
        } else {
            deneme.join_next().await
        };
        match sonuc {
            Some(Ok(Ok(x))) => return Ok(x),
            Some(Ok(Err(e))) => son = e,
            Some(Err(_)) => {}
            None => return Err(son),
        }
    }
}

async fn tek_tcp(a: SocketAddr) -> io::Result<TcpStream> {
    let s = if a.is_ipv4() { tokio::net::TcpSocket::new_v4()? } else { tokio::net::TcpSocket::new_v6()? };
    #[cfg(windows)]
    if a.ip().is_loopback() {
        hemen_vazgec(&s);
    }
    let akis = s.connect(a).await?;
    let _ = akis.set_nodelay(true);
    Ok(akis)
}

#[cfg(windows)]
fn hemen_vazgec(s: &tokio::net::TcpSocket) {
    use std::os::windows::io::AsRawSocket;
    use windows_sys::Win32::Networking::WinSock::WSAIoctl;
    const SIO_TCP_INITIAL_RTO: u32 = 0x9800_0011;
    #[repr(C)]
    struct Ayar {
        sure: u16,
        tekrar: u8,
    }
    let ayar = Ayar { sure: 0xFFFF, tekrar: 0xFE };
    let mut yazilan = 0u32;
    unsafe {
        WSAIoctl(
            s.as_raw_socket() as usize,
            SIO_TCP_INITIAL_RTO,
            (&raw const ayar).cast(),
            size_of::<Ayar>() as u32,
            std::ptr::null_mut(),
            0,
            &mut yazilan,
            std::ptr::null_mut(),
            None,
        );
    }
}

fn baglanti_hatasi(e: &io::Error, u: &Url) -> Hata {
    let k = kisa(u);
    use io::ErrorKind::*;
    match e.kind() {
        ConnectionRefused => Hata::yeni("kapali", format!("{k} bağlantıyı kabul etmedi. Sunucu açık mı?")),
        TimedOut => zaman_asimi(u),
        HostUnreachable | NetworkUnreachable | AddrNotAvailable => Hata::yeni("erisim", format!("{k} adresine erişilemedi.")),
        ConnectionReset | ConnectionAborted => Hata::yeni("koptu", format!("{k} bağlantıyı açar açmaz kesti.")),
        _ => Hata::yeni("ag", format!("{k} adresine bağlanılamadı: {e}")),
    }
}

pub fn zaman_asimi(u: &Url) -> Hata {
    Hata::yeni("zaman", format!("{} verilen sürede yanıt vermedi.", kisa(u)))
}
