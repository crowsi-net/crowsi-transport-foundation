use super::{TlsProfile, legacy, provider};
use rustls::crypto::CryptoProvider;
use rustls_pki_types::SignatureVerificationAlgorithm;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::sync::Arc;

fn identifiers(algorithm: &dyn SignatureVerificationAlgorithm) -> Value {
    json!([
        hex::encode(algorithm.public_key_alg_id().as_ref()),
        hex::encode(algorithm.signature_alg_id().as_ref()),
    ])
}

#[test]
fn legacy_provider_matches_rustls_0_23_47_ring_policy() {
    let provider = legacy::build();
    let algorithms = provider.signature_verification_algorithms;
    let snapshot = json!({
        "chains": algorithms.all.iter().map(|a| identifiers(*a)).collect::<Vec<_>>(),
        "groups": provider.kx_groups.iter().map(|g| format!("{:?}", g.name())).collect::<Vec<_>>(),
        "mapping": algorithms.mapping.iter().map(|(scheme, candidates)| {
            json!([format!("{scheme:?}"), candidates.iter().map(|a| identifiers(*a)).collect::<Vec<_>>()])
        }).collect::<Vec<_>>(),
        "suites": provider.cipher_suites.iter().map(|s| format!("{:?}", s.suite())).collect::<Vec<_>>(),
    });
    // SHA-256 of the serialized policy of the unmodified rustls 0.23.47 Ring
    // provider: includes ordered suites, groups and exact DER identifier pairs.
    let actual = hex::encode(Sha256::digest(snapshot.to_string().as_bytes()));
    assert_eq!(
        actual, "b55d4db791672308d9e19407f9cfb6d7a8d34a1a7e473f520a9a62164554962e",
        "legacy provider policy changed: {snapshot}"
    );
}

#[test]
fn preinstalled_process_provider_remains_selected_for_legacy_only() {
    let mut supplied = legacy::build();
    supplied.kx_groups.reverse();
    supplied.install_default().expect("fresh process default");
    let original = CryptoProvider::get_default().expect("installed provider");
    let legacy = provider(TlsProfile::LegacyCompatible).expect("legacy provider");
    assert!(Arc::ptr_eq(original, &legacy));
    #[cfg(feature = "post-quantum-tls")]
    {
        let hybrid = provider(TlsProfile::HybridRequired).expect("hybrid provider");
        assert_eq!(hybrid.kx_groups.len(), 1);
        assert_eq!(
            hybrid.kx_groups[0].name(),
            rustls::NamedGroup::X25519MLKEM768
        );
        assert!(!Arc::ptr_eq(original, &hybrid));
        assert!(Arc::ptr_eq(
            original,
            CryptoProvider::get_default().expect("unchanged")
        ));
    }
}
