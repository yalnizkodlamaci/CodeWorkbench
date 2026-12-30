//! HTTPS yük testleri için sade TLS sarmalayıcı (Windows güven deposunu kullanır).

use crate::hata::{Hata, Sonuc};
use rustls::{
    ClientConfig, DigitallySignedStruct, Error, SignatureScheme,
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto::CryptoProvider,
    pki_types::{CertificateDer, ServerName, UnixTime},
};
use rustls_platform_verifier::Verifier;
use std::sync::{Arc, OnceLock};
use tokio::net::TcpStream;
use tokio_rustls::{TlsConnector, client::TlsStream};

#[derive(Debug)]
struct GevsekDenetci {
    asil: Arc<Verifier>,
    sart: bool,
}

impl ServerCertVerifier for GevsekDenetci {
    fn verify_server_cert(&self, uc: &CertificateDer<'_>, ara: &[CertificateDer<'_>], ad: &ServerName<'_>, ocsp: &[u8], simdi: UnixTime) -> Result<ServerCertVerified, Error> {
        self.asil.verify_server_cert(uc, ara, ad, ocsp, simdi).or_else(|e| {
            if self.sart { Err(e) } else { Ok(ServerCertVerified::assertion()) }
        })
    }
    fn verify_tls12_signature(&self, m: &[u8], c: &CertificateDer<'_>, i: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        self.asil.verify_tls12_signature(m, c, i)
    }
    fn verify_tls13_signature(&self, m: &[u8], c: &CertificateDer<'_>, i: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        self.asil.verify_tls13_signature(m, c, i)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.asil.supported_verify_schemes()
    }
}

#[allow(deprecated)]
fn saglayici() -> Arc<CryptoProvider> {
    static S: OnceLock<Arc<CryptoProvider>> = OnceLock::new();
    S.get_or_init(|| Arc::new(rustls::crypto::ring::default_provider())).clone()
}

fn windows_denetimi() -> Sonuc<Arc<Verifier>> {
    static V: OnceLock<Arc<Verifier>> = OnceLock::new();
    if let Some(v) = V.get() {
        return Ok(v.clone());
    }
    let v = Arc::new(Verifier::new(saglayici()).map_err(|e| Hata::yeni("tls", format!("Sertifika deposu açılamadı: {e}")))?);
    Ok(V.get_or_init(|| v).clone())
}

pub async fn sar(akis: TcpStream, host: &str, sart: bool) -> Sonuc<TlsStream<TcpStream>> {
    let denetci = Arc::new(GevsekDenetci { asil: windows_denetimi()?, sart });
    let mut ayar = ClientConfig::builder_with_provider(saglayici())
        .with_safe_default_protocol_versions()
        .map_err(|e| Hata::yeni("tls", e.to_string()))?
        .dangerous()
        .with_custom_certificate_verifier(denetci)
        .with_no_client_auth();
    ayar.alpn_protocols = vec![b"http/1.1".to_vec()];
    let ad = host.trim_start_matches('[').trim_end_matches(']').to_string();
    let ad = ServerName::try_from(ad).map_err(|_| Hata::yeni("tls", "Bu adres TLS için geçerli değil."))?;
    TlsConnector::from(Arc::new(ayar))
        .connect(ad, akis)
        .await
        .map_err(|e| Hata::yeni("tls", format!("HTTPS bağlantısı kurulamadı: {e}")))
}
