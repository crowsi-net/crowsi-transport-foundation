use rustls::{ClientConfig, RootCertStore, ServerConfig, server::WebPkiClientVerifier};
use rustls_pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use std::sync::Arc;

use crate::TransportError;

mod profile;
pub use profile::TlsProfile;
use profile::{provider, versions};

pub(crate) fn client(
    cert: &[u8],
    key: &[u8],
    server: &[u8],
    profile: TlsProfile,
) -> Result<Arc<ClientConfig>, TransportError> {
    let provider = provider(profile)?;
    let mut roots = RootCertStore::empty();
    roots
        .add(CertificateDer::from(server.to_vec()))
        .map_err(|_| TransportError::Config)?;
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.to_vec()));
    ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(versions(profile))
        .map_err(|_| TransportError::Config)?
        .with_root_certificates(roots)
        .with_client_auth_cert(vec![CertificateDer::from(cert.to_vec())], key)
        .map(Arc::new)
        .map_err(|_| TransportError::Config)
}

pub(crate) fn server(
    cert: &[u8],
    key: &[u8],
    clients: &[Vec<u8>],
    profile: TlsProfile,
) -> Result<Arc<ServerConfig>, TransportError> {
    let provider = provider(profile)?;
    let mut roots = RootCertStore::empty();
    for value in clients {
        roots
            .add(CertificateDer::from(value.clone()))
            .map_err(|_| TransportError::Config)?;
    }
    let verifier =
        WebPkiClientVerifier::builder_with_provider(Arc::new(roots), Arc::clone(&provider))
            .build()
            .map_err(|_| TransportError::Config)?;
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.to_vec()));
    ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(versions(profile))
        .map_err(|_| TransportError::Config)?
        .with_client_cert_verifier(verifier)
        .with_single_cert(vec![CertificateDer::from(cert.to_vec())], key)
        .map(Arc::new)
        .map_err(|_| TransportError::Config)
}
