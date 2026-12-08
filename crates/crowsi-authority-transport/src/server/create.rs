use super::{
    AuthorityBackend, AuthorityServer, Clock, PeerStatusGuard, ReplayGuard, ServerCredential,
    peer_config, peer_gate,
};
use crate::{PeerBinding, TlsProfile, TransportError, validation};
use std::{sync::Arc, time::Duration};

impl<B: AuthorityBackend, R: ReplayGuard> AuthorityServer<B, R> {
    /// Creates a server with mandatory current peer-status authorization.
    ///
    /// # Errors
    /// Rejects invalid configuration, duplicate peers, keys, or TLS credentials.
    #[allow(clippy::too_many_arguments)]
    pub fn new_with_peer_status(
        audience: impl Into<String>,
        authority_epoch: u64,
        credential: ServerCredential,
        peers: Vec<(PeerBinding, Vec<u8>)>,
        peer_status: impl PeerStatusGuard + 'static,
        backend: B,
        replay: R,
        timeout: Duration,
        clock: impl Clock + 'static,
    ) -> Result<Self, TransportError> {
        Self::new_with_peer_status_and_tls_profile(
            audience,
            authority_epoch,
            credential,
            peers,
            peer_status,
            backend,
            replay,
            timeout,
            clock,
            TlsProfile::default(),
        )
    }

    /// Creates a guarded server with an explicit TLS key-agreement policy.
    ///
    /// # Errors
    /// Rejects invalid bounds, peers, credentials, or unsupported TLS policy.
    #[allow(clippy::too_many_arguments)]
    pub fn new_with_peer_status_and_tls_profile(
        audience: impl Into<String>,
        authority_epoch: u64,
        credential: ServerCredential,
        peers: Vec<(PeerBinding, Vec<u8>)>,
        peer_status: impl PeerStatusGuard + 'static,
        backend: B,
        replay: R,
        timeout: Duration,
        clock: impl Clock + 'static,
        tls_profile: TlsProfile,
    ) -> Result<Self, TransportError> {
        let audience = audience.into();
        if authority_epoch == 0
            || peers.is_empty()
            || timeout.is_zero()
            || timeout > Duration::from_secs(30)
            || !validation::text(&audience, 256)
            || !peer_config::valid(&peers)
        {
            return Err(TransportError::Config);
        }
        let tls = crate::tls::server(
            &credential.certificate_der,
            &credential.private_key_der,
            &credential.client_trust_anchors_der,
            tls_profile,
        )?;
        Ok(Self {
            audience,
            authority_epoch,
            peers,
            backend,
            replay,
            credential,
            tls,
            tls_profile,
            timeout,
            clock: Arc::new(clock),
            peer_gate: peer_gate::PeerGate::new(),
            peer_status: Arc::new(peer_status),
        })
    }

    /// Fail-closed source-compatibility cut set for pre-status callers.
    ///
    /// This constructor never starts an unguarded server. Migrate to
    /// [`Self::new_with_peer_status`] with a durable production guard.
    ///
    /// # Errors
    /// Always returns [`TransportError::Config`].
    #[deprecated(
        since = "0.1.0",
        note = "fail-closed migration cut set; use new_with_peer_status"
    )]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        audience: impl Into<String>,
        authority_epoch: u64,
        credential: ServerCredential,
        peers: Vec<(PeerBinding, Vec<u8>)>,
        backend: B,
        replay: R,
        timeout: Duration,
        clock: impl Clock + 'static,
    ) -> Result<Self, TransportError> {
        drop((
            audience.into(),
            authority_epoch,
            credential,
            peers,
            backend,
            replay,
            timeout,
            clock,
        ));
        Err(TransportError::Config)
    }
}
