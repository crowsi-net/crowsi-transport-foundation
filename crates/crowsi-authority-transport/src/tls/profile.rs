use rustls::{NamedGroup, SupportedProtocolVersion, crypto::CryptoProvider};
use std::sync::{Arc, Once};

use crate::TransportError;

#[path = "legacy.rs"]
mod legacy;
#[cfg(test)]
#[path = "legacy_tests.rs"]
mod legacy_tests;

/// Explicit per-endpoint TLS key agreement policy. Does not change certificate
/// or envelope signature algorithms.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[non_exhaustive]
pub enum TlsProfile {
    /// Preserve the current classical TLS 1.2/1.3 compatibility policy.
    #[default]
    LegacyCompatible,
    /// Require RFC 10024 X25519MLKEM768 over TLS 1.3 with no classical fallback.
    /// Configuration fails unless the `post-quantum-tls` feature is enabled.
    HybridRequired,
}

impl TlsProfile {
    pub(crate) fn verify_group(self, group: Option<NamedGroup>) -> Result<(), TransportError> {
        if self == Self::HybridRequired && group != Some(NamedGroup::X25519MLKEM768) {
            return Err(TransportError::Peer);
        }
        Ok(())
    }
}

static LEGACY_PROVIDER: Once = Once::new();

pub(super) fn provider(profile: TlsProfile) -> Result<Arc<CryptoProvider>, TransportError> {
    match profile {
        TlsProfile::LegacyCompatible => {
            LEGACY_PROVIDER.call_once(|| {
                let _ = legacy::build().install_default();
            });
            CryptoProvider::get_default()
                .map(Arc::clone)
                .ok_or(TransportError::Config)
        }
        TlsProfile::HybridRequired => {
            #[cfg(feature = "post-quantum-tls")]
            {
                use rustls::crypto::aws_lc_rs::{default_provider, kx_group::X25519MLKEM768};
                let mut provider = default_provider();
                provider.kx_groups = vec![X25519MLKEM768];
                Ok(Arc::new(provider))
            }
            #[cfg(not(feature = "post-quantum-tls"))]
            {
                Err(TransportError::Config)
            }
        }
    }
}

pub(super) fn versions(profile: TlsProfile) -> &'static [&'static SupportedProtocolVersion] {
    const TLS13_ONLY: &[&SupportedProtocolVersion] = &[&rustls::version::TLS13];
    match profile {
        TlsProfile::LegacyCompatible => rustls::DEFAULT_VERSIONS,
        TlsProfile::HybridRequired => TLS13_ONLY,
    }
}

#[cfg(all(test, not(feature = "post-quantum-tls")))]
mod tests {
    use super::{TlsProfile, TransportError, provider};

    #[test]
    fn required_hybrid_without_provider_fails_closed() {
        assert!(matches!(
            provider(TlsProfile::HybridRequired),
            Err(TransportError::Config)
        ));
    }
}
