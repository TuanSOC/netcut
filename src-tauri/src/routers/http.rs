use std::{
    net::Ipv4Addr,
    sync::{Arc, Mutex, Once},
    time::Duration,
};

use reqwest::{redirect::Policy, Client, Response, StatusCode, Url};
use rustls::{
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto::{ring, verify_tls12_signature, verify_tls13_signature, CryptoProvider},
    pki_types::{CertificateDer, ServerName, UnixTime},
    ClientConfig, DigitallySignedStruct, SignatureScheme,
};
use sha2::{Digest, Sha256};

use super::Connection;
use crate::utils::{
    error::{AppError, AppResult},
    subnet,
};

/// Accepts `http(s)://<private IPv4>[:port]` and nothing else, so credentials
/// can never be sent to a host outside the local network.
pub fn parse_base_url(input: &str) -> AppResult<String> {
    let bad = || AppError::InvalidInput("router address must look like https://192.168.1.1".into());
    let url = Url::parse(input.trim()).map_err(|_| bad())?;
    let plain = url.path() == "/" && url.query().is_none() && url.fragment().is_none() && url.username().is_empty();
    if !matches!(url.scheme(), "http" | "https") || !plain || url.password().is_some() {
        return Err(bad());
    }
    let ip: Ipv4Addr = url.host_str().and_then(|h| h.parse().ok()).ok_or_else(bad)?;
    subnet::parse_cidr(&ip.to_string())?;
    Ok(url.origin().ascii_serialization())
}

/// Routers use self-signed certificates, so instead of a certificate authority
/// the exact certificate the administrator approved is trusted.
#[derive(Debug)]
struct Pinned {
    expected: Option<String>,
    seen: Mutex<Option<String>>,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(
        &self,
        cert: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let hash: String = Sha256::digest(cert.as_ref()).iter().map(|b| format!("{b:02X}")).collect();
        let ok = self.expected.as_ref().is_none_or(|e| *e == hash);
        *self.seen.lock().unwrap_or_else(|e| e.into_inner()) = Some(hash);
        if ok {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::General(CHANGED.into()))
        }
    }
    // The router must still prove that it holds the certificate's key.
    fn verify_tls12_signature(
        &self,
        m: &[u8],
        c: &CertificateDer<'_>,
        d: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(m, c, d, &self.provider.signature_verification_algorithms)
    }
    fn verify_tls13_signature(
        &self,
        m: &[u8],
        c: &CertificateDer<'_>,
        d: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(m, c, d, &self.provider.signature_verification_algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider.signature_verification_algorithms.supported_schemes()
    }
}

/// `ring` builds without extra tools. Its lack of post-quantum key exchange does
/// not matter for a connection that never leaves the LAN.
#[allow(deprecated)]
fn crypto() -> CryptoProvider {
    ring::default_provider()
}

const CHANGED: &str = "certificate changed";

fn client(expected: Option<String>) -> AppResult<(Client, Arc<Pinned>)> {
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        let _ = crypto().install_default();
    });
    let pinned = Arc::new(Pinned { expected, seen: Mutex::default(), provider: Arc::new(crypto()) });
    let tls = ClientConfig::builder_with_provider(Arc::new(crypto()))
        .with_safe_default_protocol_versions()
        .map_err(|e| AppError::Internal(e.to_string()))?
        .dangerous()
        .with_custom_certificate_verifier(pinned.clone())
        .with_no_client_auth();
    let client = Client::builder()
        .tls_backend_preconfigured(tls)
        .redirect(Policy::none())
        .no_proxy()
        .cookie_store(true)
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| AppError::Internal(e.to_string()))?;
    Ok((client, pinned))
}

/// Client for a configured router. HTTPS without an approved certificate is refused.
pub fn pinned_client(c: &Connection) -> AppResult<Client> {
    if c.base_url.starts_with("https:") && c.cert_sha256.is_none() {
        return Err(AppError::RouterCertificate);
    }
    Ok(client(c.cert_sha256.clone())?.0)
}

/// Fetches the certificate fingerprint for approval. Sends no credentials.
pub async fn fingerprint(base_url: &str) -> AppResult<Option<String>> {
    let (client, pinned) = client(None)?;
    client.get(base_url).send().await.map_err(net)?;
    let seen = pinned.seen.lock().unwrap_or_else(|e| e.into_inner()).clone();
    Ok(seen)
}

pub fn net(e: reqwest::Error) -> AppError {
    let e = e.without_url();
    let mut text = e.to_string();
    let mut source = std::error::Error::source(&e);
    while let Some(s) = source {
        text = s.to_string();
        source = s.source();
    }
    if text.contains(CHANGED) {
        AppError::RouterCertificate
    } else {
        AppError::RouterUnreachable(text)
    }
}

/// Maps sign-in failures and errors; returns the body otherwise.
pub async fn check(r: Response) -> AppResult<Response> {
    let status = r.status();
    if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
        return Err(AppError::RouterAuth);
    }
    if status.is_success() {
        return Ok(r);
    }
    let body: String = r.text().await.unwrap_or_default().chars().take(200).collect();
    Err(AppError::Router(format!("HTTP {} {}", status.as_u16(), body.trim())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_private_plain_addresses() {
        assert_eq!(parse_base_url(" https://192.168.1.1/ ").unwrap(), "https://192.168.1.1");
        assert_eq!(parse_base_url("http://10.0.0.1:8080").unwrap(), "http://10.0.0.1:8080");
        for bad in [
            "192.168.1.1",
            "ftp://192.168.1.1",
            "https://router.lan",
            "https://8.8.8.8",
            "https://127.0.0.1",
            "https://a:b@192.168.1.1",
            "https://192.168.1.1/x",
            "https://192.168.1.1?x=1",
            "https://192.168.1.1@8.8.8.8",
        ] {
            assert!(parse_base_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn https_needs_an_approved_certificate() {
        let c = Connection {
            kind: super::super::RouterKind::Mikrotik,
            base_url: "https://192.168.1.1".into(),
            username: String::new(),
            password: String::new(),
            site: String::new(),
            cert_sha256: None,
        };
        assert_eq!(pinned_client(&c).unwrap_err().code(), "router_certificate");
    }

    #[test]
    fn pin_rejects_another_certificate() {
        let check = |expected: Option<&str>| {
            let v =
                Pinned { expected: expected.map(String::from), seen: Mutex::default(), provider: Arc::new(crypto()) };
            let ok = v
                .verify_server_cert(
                    &CertificateDer::from(vec![1, 2, 3]),
                    &[],
                    &ServerName::try_from("192.168.1.1").unwrap(),
                    &[],
                    UnixTime::now(),
                )
                .is_ok();
            let seen = v.seen.lock().unwrap().clone().unwrap();
            (ok, seen)
        };
        let (_, hash) = check(None);
        assert!(check(Some(&hash)).0);
        assert!(!check(Some("00")).0);
    }
}
