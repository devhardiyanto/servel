//! Provider kripto rustls untuk seluruh proses. Dua provider tertaut (ring dan
//! aws-lc-rs dari tiberius), dan rustls panik bila tidak ada yang dipilih.

pub fn install() {
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        let _ = rustls::crypto::ring::default_provider().install_default();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn rustls_builder_works_with_two_providers_linked() {
        super::install();
        super::install();
        let config = rustls::ClientConfig::builder().with_root_certificates(rustls::RootCertStore::empty()).with_no_client_auth();
        assert!(!config.crypto_provider().cipher_suites.is_empty());
    }
}
