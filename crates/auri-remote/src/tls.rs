//! TLS as NVDA's Remote Access uses it. A client checks a server's
//! certificate against the system's authorities and its name; one that
//! does not pass is still taken when its SHA-256 fingerprint is one the user
//! trusts for that server (asked once, then kept), or when the connection is
//! one without checks (a server hosted on a computer, whose certificate is
//! its own). The fingerprint of what the server showed is kept either way,
//! for the question to the user.
//!
//! A server hosted here has a certificate of its own, made once and kept:
//! NVDA makes one too, as nobody signs it.

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{verify_tls12_signature, verify_tls13_signature, CryptoProvider};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, Error as TlsError, RootCertStore, SignatureScheme};
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// The fingerprint NVDA shows and keeps: SHA-256 of the certificate, in lower-case hex.
pub fn fingerprint(der: &[u8]) -> String {
    Sha256::digest(der).iter().map(|b| format!("{b:02x}")).collect()
}

fn provider() -> Arc<CryptoProvider> {
    Arc::new(rustls::crypto::aws_lc_rs::default_provider())
}

/// The system's certificate authorities, read once.
fn roots() -> Arc<RootCertStore> {
    static ROOTS: OnceLock<Arc<RootCertStore>> = OnceLock::new();
    ROOTS
        .get_or_init(|| {
            let mut store = RootCertStore::empty();
            let found = rustls_native_certs::load_native_certs();
            for cert in found.certs {
                let _ = store.add(cert);
            }
            Arc::new(store)
        })
        .clone()
}

/// How a client checks the server it connects to.
#[derive(Clone, Debug, Default)]
pub struct Trust {
    /// The fingerprint the user trusts for this server, if any.
    pub fingerprint: Option<String>,
    /// No checks: a server hosted on a computer (the link says `insecure`).
    /// With a fingerprint, only that certificate is taken.
    pub insecure: bool,
}

/// What the server showed: the fingerprint of its certificate, set during the handshake.
pub type Seen = Arc<Mutex<Option<String>>>;

#[derive(Debug)]
struct Verifier {
    trust: Trust,
    seen: Seen,
    authorities: Option<Arc<dyn ServerCertVerifier>>,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for Verifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        let shown = fingerprint(end_entity.as_ref());
        *self.seen.lock().unwrap_or_else(PoisonError::into_inner) = Some(shown.clone());
        match &self.trust.fingerprint {
            Some(trusted) if *trusted == shown => return Ok(ServerCertVerified::assertion()),
            // Only that certificate, and it is not this one.
            Some(_) if self.trust.insecure => return Err(TlsError::General("not the certificate trusted for this server".into())),
            None if self.trust.insecure => return Ok(ServerCertVerified::assertion()),
            _ => {}
        }
        match &self.authorities {
            Some(authorities) => authorities.verify_server_cert(end_entity, intermediates, server_name, ocsp, now),
            None => Err(TlsError::General("no certificate authorities on this system".into())),
        }
    }

    fn verify_tls12_signature(&self, message: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, TlsError> {
        verify_tls12_signature(message, cert, dss, &self.provider.signature_verification_algorithms)
    }

    fn verify_tls13_signature(&self, message: &[u8], cert: &CertificateDer<'_>, dss: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, TlsError> {
        verify_tls13_signature(message, cert, dss, &self.provider.signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider.signature_verification_algorithms.supported_schemes()
    }
}

/// The configuration of a client that checks as `trust` says, and the
/// place where the fingerprint of what the server showed is put.
pub fn client_config(trust: Trust) -> Result<(Arc<rustls::ClientConfig>, Seen), TlsError> {
    let provider = provider();
    let roots = roots();
    let authorities: Option<Arc<dyn ServerCertVerifier>> = if roots.is_empty() {
        None
    } else {
        rustls::client::WebPkiServerVerifier::builder_with_provider(roots, provider.clone())
            .build()
            .ok()
            .map(|v| v as Arc<dyn ServerCertVerifier>)
    };
    let seen: Seen = Arc::default();
    let verifier = Arc::new(Verifier { trust, seen: seen.clone(), authorities, provider: provider.clone() });
    let config = rustls::ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13, &rustls::version::TLS12])?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_no_client_auth();
    Ok((Arc::new(config), seen))
}

/// The name a client gives the server it connects to. A host that is no
/// name a certificate can hold is checked by its fingerprint only.
pub fn server_name(host: &str) -> ServerName<'static> {
    ServerName::try_from(host.to_string()).unwrap_or_else(|_| ServerName::try_from("localhost").expect("a valid name"))
}

/// A certificate and its private key, as PEM text, for a server hosted here.
#[derive(Clone, Debug)]
pub struct Identity {
    pub certificate_pem: String,
    pub key_pem: String,
}

impl Identity {
    /// Make one. It names the computer as "localhost": clients connect to
    /// it without checks, or by its fingerprint.
    pub fn generate() -> Result<Identity, rcgen::Error> {
        let mut params = rcgen::CertificateParams::new(vec!["localhost".to_string()])?;
        params.distinguished_name.push(rcgen::DnType::CommonName, "Auri Remote Access relay");
        let key = rcgen::KeyPair::generate()?;
        let cert = params.self_signed(&key)?;
        Ok(Identity { certificate_pem: cert.pem(), key_pem: key.serialize_pem() })
    }

    fn certificate_der(&self) -> Option<CertificateDer<'static>> {
        let block = pem_body(&self.certificate_pem, "CERTIFICATE")?;
        Some(CertificateDer::from(block))
    }

    /// Its fingerprint, as a client shows it.
    pub fn fingerprint(&self) -> Option<String> {
        self.certificate_der().map(|der| fingerprint(der.as_ref()))
    }

    /// The configuration of a server that shows this certificate.
    pub fn server_config(&self) -> Result<Arc<rustls::ServerConfig>, TlsError> {
        let cert = self.certificate_der().ok_or_else(|| TlsError::General("no certificate".into()))?;
        let key = pem_body(&self.key_pem, "PRIVATE KEY").ok_or_else(|| TlsError::General("no private key".into()))?;
        let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key));
        let config = rustls::ServerConfig::builder_with_provider(provider())
            .with_protocol_versions(&[&rustls::version::TLS13, &rustls::version::TLS12])?
            .with_no_client_auth()
            .with_single_cert(vec![cert], key)?;
        Ok(Arc::new(config))
    }
}

/// The bytes of the first PEM block of `label` in `text`.
fn pem_body(text: &str, label: &str) -> Option<Vec<u8>> {
    let begin = format!("-----BEGIN {label}-----");
    let end = format!("-----END {label}-----");
    let start = text.find(&begin)? + begin.len();
    let stop = start + text[start..].find(&end)?;
    base64_decode(&text[start..stop])
}

fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut acc = 0u32;
    let mut bits = 0;
    for c in text.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            b'\r' | b'\n' | b' ' | b'\t' => continue,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fingerprint_is_sha256_in_lower_case_hex() {
        assert_eq!(fingerprint(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn an_identity_made_here_can_serve_and_says_its_fingerprint() {
        let identity = Identity::generate().unwrap();
        let print = identity.fingerprint().unwrap();
        assert_eq!(print.len(), 64);
        assert!(identity.server_config().is_ok());
        assert_eq!(base64_decode("TWFu").unwrap(), b"Man");
    }
}
