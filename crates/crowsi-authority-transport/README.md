# crowsi-authority-transport

Exchange signed, bounded authority messages over an explicitly trusted mTLS connection.

## What you can do

- Validate peer and signed-message context.
- Carry device/authority metadata without exporting custody values.

## Current scope

Trust roots, certificates and endpoints are registered by the operator. Transport success does not authorize the payload operation.

Package distribution is not activated by this documentation. Use the owning product workspace and declared dependency versions. Registry availability is a separate release gate.

## Getting started

Install Rust 1.97 or newer. Run from the owning product workspace:

```sh
cargo test --locked -p crowsi-authority-transport
```

## Documentation and source

[Usage guide](docs/getting-started.md)

[Detailed documentation](docs) · [Implementation and public interfaces](src) · [Verification cases](tests) · [Contributing](CONTRIBUTING.md) · [Security reporting](SECURITY.md) · [License](LICENSE) · [Attribution notices](NOTICE)

## Product responsibility

This component is maintained in [crowsi-net/crowsi-transport-foundation](https://github.com/crowsi-net/crowsi-transport-foundation). Use the [product README](../../README.md) for composition, use cases and trust boundaries.

## TLS dependency security

The published 0.2.0 release set the rustls minimum to 0.23.46 for
RUSTSEC-2026-0346, 0347, 0348 and 0349. Published archives are immutable.
The 0.2.1 source adds optional hybrid key agreement; it does not change
the signed envelope, pinned identity, certificate checks, or authorization.
Check crates.io for distribution availability and the owner repository for
consumer acceptance evidence.

Compatible serde_json/zeroize patch/minor releases are allowed by the library
requirements; the owner lock retains the verified current resolution. Consumers
with existing exact compatible contracts can resolve one shared implementation
without duplicate types or forced downgrade. Rustls has a fixed minimum of
0.23.46 and may take later compatible security patches. Frozen locks and the
unchanged vulnerability gate verify actual selected bytes.

The published 0.1.0 exposed Ed25519 Dalek 2 signing keys; the current source
exposes Dalek 3 keys. This public Rust type boundary requires a 0.2.0 release,
not an overwritten or misleading 0.1.x security patch. Managed consumers adopt
the current key type directly. The signed wire format and peer authorization
remain unchanged; no legacy decoder or key-conversion fallback is added.

## Opt-in hybrid TLS key agreement

The `post-quantum-tls` Cargo feature makes the explicit `TlsProfile::HybridRequired`
policy available. Passing it to both endpoint constructors requires TLS 1.3 with
`X25519MLKEM768` ([RFC 10024](https://www.rfc-editor.org/rfc/rfc10024.html)).
Mixed hybrid-required and legacy-only endpoints fail to connect; there is no
classical fallback under this policy. Existing constructors continue to select
the legacy TLS policy. Certificate authentication, peer pins and envelope
signatures are unchanged; this does not provide post-quantum authentication.

Enable the feature in a tested build and configure both endpoints at once. Do
not activate it in a deployment until its target platforms and network path have
been tested. Package-local CI does not establish deployment readiness.

### Legacy provider policy

The legacy profile uses Ring and the established TLS 1.2/1.3 cipher, group and
signature preferences. Its existing P-256/SHA-384 and P-384/SHA-256 verification
pairs remain for certificate-chain and TLS 1.2 interoperability only; no new
signature algorithms are allowed. An application-installed Rustls process
provider still takes precedence for the legacy profile. The deliberate hybrid
profile never installs or consults that process default.
