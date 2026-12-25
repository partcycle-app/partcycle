//! TLS for the connections the app makes over HTTP.

use std::sync::Arc;

/// TLS for outgoing connections: aws-lc-rs, which offers the post-quantum
/// hybrid key exchange X25519MLKEM768 first, and the webpki root store.
pub fn client_config() -> anyhow::Result<rustls::ClientConfig> {
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    Ok(rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::aws_lc_rs::default_provider(),
    ))
    .with_safe_default_protocol_versions()?
    .with_root_certificates(roots)
    .with_no_client_auth())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tls_prefers_post_quantum_key_exchange() {
        let config = client_config().unwrap();
        let first = config.crypto_provider().kx_groups[0].name();
        assert_eq!(first, rustls::NamedGroup::X25519MLKEM768);
    }
}
