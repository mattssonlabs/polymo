use ureq::{
    Agent,
    tls::{RootCerts, TlsConfig},
};

/// Sends requests with the certificates of the system. A status like 404 isn't an error.
pub fn agent() -> Agent {
    let tls = TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build();
    Agent::config_builder().tls_config(tls).http_status_as_error(false).build().into()
}
