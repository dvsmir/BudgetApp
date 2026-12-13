//! The certificate for HTTPS: provided by the operator, or created and kept in the data folder.

use std::net::IpAddr;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result, anyhow, bail};
use rcgen::{
    BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, KeyPair,
    KeyUsagePurpose,
};
use rustls::ServerConfig;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use time::{Duration, OffsetDateTime};
use x509_parser::prelude::{FromDer, GeneralName, X509Certificate};

use crate::config::Config;

/// Apple devices reject manually trusted certificates that are valid for more than 825 days.
const VALID_FOR: Duration = Duration::days(800);
const RENEW_BEFORE: Duration = Duration::days(30);

pub fn server_config(config: &Config, now: OffsetDateTime) -> Result<Arc<ServerConfig>> {
    match &config.tls_files {
        Some((cert, key)) => provided(cert, key, now),
        None => generated(&config.data_dir.join("tls"), &config.tls_names, now),
    }
}

fn provided(cert: &Path, key: &Path, now: OffsetDateTime) -> Result<Arc<ServerConfig>> {
    let read = |path: &Path| {
        std::fs::read(path)
            .with_context(|| format!("cannot read the certificate file {}", path.display()))
    };
    let (cert_pem, key_pem) = (read(cert)?, read(key)?);
    let usable = || -> Result<_> {
        let details = Details::read(&cert_pem)?;
        if details.expires <= now {
            bail!("it expired on {}", details.expires.date());
        }
        build(&cert_pem, &key_pem)
    };
    usable().with_context(|| {
        format!(
            "cannot use the certificate {} with the key {}",
            cert.display(),
            key.display()
        )
    })
}

fn generated(dir: &Path, names: &[String], now: OffsetDateTime) -> Result<Arc<ServerConfig>> {
    let (cert, key) = (dir.join("cert.pem"), dir.join("key.pem"));

    let reuse = || -> Result<_> {
        let (cert_pem, key_pem) = (std::fs::read(&cert)?, std::fs::read(&key)?);
        let details = Details::read(&cert_pem)?;
        if details.names != names {
            bail!("the host names have changed");
        }
        if details.expires <= now + RENEW_BEFORE {
            bail!("it expires on {}", details.expires.date());
        }
        build(&cert_pem, &key_pem)
    };
    if cert.exists() {
        match reuse() {
            Ok(config) => return Ok(config),
            Err(reason) => tracing::warn!("creating a new certificate: {reason:#}"),
        }
    }

    let (cert_pem, key_pem) = create(names, now)?;
    let write = || -> Result<()> {
        std::fs::create_dir_all(dir)?;
        write_private(&key, &key_pem)?;
        std::fs::write(&cert, &cert_pem)?;
        Ok(())
    };
    write().with_context(|| format!("cannot save the certificate in {}", dir.display()))?;
    tracing::info!("created a certificate for {}", names.join(", "));
    build(cert_pem.as_bytes(), key_pem.as_bytes())
}

fn create(names: &[String], now: OffsetDateTime) -> Result<(String, String)> {
    let mut params = CertificateParams::new(names.to_vec())?;
    params
        .distinguished_name
        .push(DnType::CommonName, "Household budget");
    params.not_before = now - Duration::days(1);
    params.not_after = now + VALID_FOR;
    // Phones install only certificates that are marked as an authority.
    params.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    params.key_usages = vec![
        KeyUsagePurpose::DigitalSignature,
        KeyUsagePurpose::KeyCertSign,
    ];
    params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    let key = KeyPair::generate()?;
    let cert = params.self_signed(&key)?;
    Ok((cert.pem(), key.serialize_pem()))
}

fn build(cert_pem: &[u8], key_pem: &[u8]) -> Result<Arc<ServerConfig>> {
    let certs = CertificateDer::pem_slice_iter(cert_pem)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| anyhow!("the certificate is not valid PEM: {e}"))?;
    let key = PrivateKeyDer::from_pem_slice(key_pem)
        .map_err(|e| anyhow!("the key is not valid PEM: {e}"))?;
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let mut config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_no_client_auth()
        .with_single_cert(certs, key)?;
    config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
    Ok(Arc::new(config))
}

struct Details {
    names: Vec<String>,
    expires: OffsetDateTime,
}

impl Details {
    fn read(cert_pem: &[u8]) -> Result<Self> {
        let der = CertificateDer::from_pem_slice(cert_pem)
            .map_err(|e| anyhow!("the certificate is not valid PEM: {e}"))?;
        let (_, cert) = X509Certificate::from_der(&der)?;
        let mut names: Vec<String> = cert
            .subject_alternative_name()?
            .map(|san| san.value.general_names.iter().filter_map(host).collect())
            .unwrap_or_default();
        names.sort();
        Ok(Self {
            names,
            expires: cert.validity().not_after.to_datetime(),
        })
    }
}

fn host(name: &GeneralName) -> Option<String> {
    match name {
        GeneralName::DNSName(name) => Some(name.to_string()),
        GeneralName::IPAddress(bytes) => match bytes.len() {
            4 => <[u8; 4]>::try_from(*bytes)
                .ok()
                .map(|b| IpAddr::from(b).to_string()),
            16 => <[u8; 16]>::try_from(*bytes)
                .ok()
                .map(|b| IpAddr::from(b).to_string()),
            _ => None,
        },
        _ => None,
    }
}

fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: Duration = Duration::days(1);

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    /// Runs a start and returns the certificate that is then in the folder.
    fn start(dir: &Path, list: &[&str], now: OffsetDateTime) -> String {
        generated(dir, &names(list), now).unwrap();
        std::fs::read_to_string(dir.join("cert.pem")).unwrap()
    }

    #[test]
    fn first_start_covers_the_names_and_a_restart_reuses_it() {
        let dir = tempfile::tempdir().unwrap();
        let now = OffsetDateTime::now_utc();
        let first = start(dir.path(), &["192.168.1.10", "budget.lan"], now);

        let details = Details::read(first.as_bytes()).unwrap();
        assert_eq!(details.names, ["192.168.1.10", "budget.lan"]);
        assert!(details.expires < now + Duration::days(825));

        let second = start(dir.path(), &["192.168.1.10", "budget.lan"], now + DAY);
        assert_eq!(first, second);
    }

    #[test]
    fn changed_names_and_near_expiry_create_a_new_one() {
        let dir = tempfile::tempdir().unwrap();
        let now = OffsetDateTime::now_utc();
        let first = start(dir.path(), &["budget.lan"], now);
        let renamed = start(dir.path(), &["home.lan"], now);
        assert_ne!(first, renamed);

        let limit = now + VALID_FOR - RENEW_BEFORE;
        let kept = start(dir.path(), &["home.lan"], limit - DAY);
        assert_eq!(renamed, kept);
        let renewed = start(dir.path(), &["home.lan"], limit + DAY);
        assert_ne!(renamed, renewed);
    }

    #[test]
    fn a_damaged_key_is_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let now = OffsetDateTime::now_utc();
        let first = start(dir.path(), &["budget.lan"], now);
        std::fs::write(dir.path().join("key.pem"), "").unwrap();
        assert_ne!(first, start(dir.path(), &["budget.lan"], now));
    }

    #[test]
    fn provided_certificate() {
        let dir = tempfile::tempdir().unwrap();
        let now = OffsetDateTime::now_utc();
        let (cert, key) = (dir.path().join("my.pem"), dir.path().join("my.key"));
        let (cert_pem, key_pem) = create(&names(&["budget.lan"]), now).unwrap();
        std::fs::write(&cert, &cert_pem).unwrap();

        let error = format!("{:#}", provided(&cert, &key, now).unwrap_err());
        assert!(error.contains("my.key"), "{error}");

        std::fs::write(&key, &key_pem).unwrap();
        provided(&cert, &key, now).unwrap();
        // It is never replaced.
        assert_eq!(std::fs::read_to_string(&cert).unwrap(), cert_pem);

        let later = now + VALID_FOR + DAY;
        let error = format!("{:#}", provided(&cert, &key, later).unwrap_err());
        assert!(error.contains("expired"), "{error}");

        let (_, other_key) = create(&names(&["budget.lan"]), now).unwrap();
        std::fs::write(&key, other_key).unwrap();
        assert!(provided(&cert, &key, now).is_err());

        std::fs::write(&cert, "not a certificate").unwrap();
        assert!(provided(&cert, &key, now).is_err());
    }
}
