use crate::support::{
    Echo, Replay, TestPeerStatus, authority, certificate, now, peer, root,
    server_certificate_sha256,
};
use crowsi_authority_transport::{
    AuthorityClient, AuthorityServer, ClientCredential, ServerCredential, SystemClock, TlsProfile,
    TransportError,
};
use ed25519_dalek::SigningKey;
use std::{collections::BTreeSet, fs, net::TcpListener, sync::Mutex, thread, time::Duration};

#[test]
fn required_hybrid_exchanges_signed_payload_and_never_downgrades() {
    use TlsProfile::{HybridRequired as Hybrid, LegacyCompatible as Legacy};
    for (client, server, expect_success) in [
        (Hybrid, Hybrid, true),
        (Hybrid, Legacy, false),
        (Legacy, Hybrid, false),
    ] {
        let (client_result, server_result) = exchange(client, server);
        if expect_success {
            // Both sides require the actual negotiated group to be X25519MLKEM768
            // before the signed application exchange can complete.
            assert_eq!(
                client_result.expect("hybrid exchange"),
                b"device-a:metadata"
            );
            server_result.expect("hybrid server exchange");
        } else {
            assert!(matches!(client_result, Err(TransportError::Peer)));
            assert!(server_result.is_err());
        }
    }
}

fn exchange(
    client_profile: TlsProfile,
    server_profile: TlsProfile,
) -> (Result<Vec<u8>, TransportError>, Result<(), TransportError>) {
    let root = root();
    let ca = authority(&root);
    let server_cert = certificate(&root, "authority", Some("authority.test"));
    let client_cert = certificate(&root, "device-a", None);
    let response = SigningKey::from_bytes(&[9; 32]);
    let request = SigningKey::from_bytes(&[7; 32]);
    let timeout = Duration::from_secs(3);
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address").to_string();
    let server = AuthorityServer::new_with_peer_status_and_tls_profile(
        "crowsi://authority",
        1,
        ServerCredential {
            certificate_der: server_cert.cert.clone(),
            private_key_der: server_cert.key.clone().into(),
            client_trust_anchors_der: vec![ca.cert.clone()],
            response_key_id: "response-1".into(),
            response_signing_key: response.clone(),
        },
        vec![peer("device-a", &client_cert, &request, "request-a")],
        TestPeerStatus,
        Echo,
        Replay(Mutex::new(BTreeSet::new())),
        timeout,
        SystemClock,
        server_profile,
    )
    .expect("server");
    let client = AuthorityClient::with_clock_and_tls_profile(
        address,
        "authority.test",
        "crowsi://authority",
        "device-a",
        "response-1",
        hex::encode(response.verifying_key().to_bytes()),
        ClientCredential {
            certificate_der: client_cert.cert,
            private_key_der: client_cert.key.into(),
            server_trust_anchor_der: ca.cert,
            expected_server_certificate_sha256: server_certificate_sha256(&server_cert),
            request_key_id: "request-a".into(),
            request_signing_key: request,
        },
        timeout,
        SystemClock,
        client_profile,
    )
    .expect("client");
    let task = thread::spawn(move || server.serve_n(&listener, 1));
    let client_result = client.exchange("snapshot", b"metadata", &"a".repeat(64), now());
    let server_result = task.join().expect("server thread");
    fs::remove_dir_all(root).expect("cleanup");
    (client_result, server_result)
}
