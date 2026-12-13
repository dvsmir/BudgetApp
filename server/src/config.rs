//! Settings from environment variables.

use std::net::IpAddr;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    /// Folder for the database, the generated certificate and backups.
    pub data_dir: PathBuf,
    pub port: u16,
    /// Folder with the built web app.
    pub web_dir: PathBuf,
    /// Host names and IP addresses that the generated certificate covers.
    pub tls_names: Vec<String>,
    /// Certificate and key files provided by the operator.
    pub tls_files: Option<(PathBuf, PathBuf)>,
}

impl Config {
    pub fn from_env() -> Result<Self> {
        Self::load(|key| std::env::var(key).ok())
    }

    pub fn load(get: impl Fn(&str) -> Option<String>) -> Result<Self> {
        let get = |key: &str| {
            get(key)
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };

        let port = match get("BUDGET_PORT") {
            Some(v) => v
                .parse()
                .ok()
                .filter(|p| *p != 0)
                .with_context(|| format!("BUDGET_PORT is not a port number: {v}"))?,
            None => 8443,
        };

        let mut tls_names: Vec<String> = get("BUDGET_TLS_NAMES")
            .unwrap_or_else(|| "localhost".into())
            .split(',')
            .map(|name| name.trim().to_lowercase())
            .filter(|name| !name.is_empty())
            .collect();
        tls_names.sort();
        tls_names.dedup();
        if tls_names.is_empty() {
            bail!("BUDGET_TLS_NAMES has no host name or IP address");
        }
        for name in &tls_names {
            if !is_host(name) {
                bail!("BUDGET_TLS_NAMES has an invalid host name or IP address: {name}");
            }
        }

        let tls_files = match (get("BUDGET_TLS_CERT"), get("BUDGET_TLS_KEY")) {
            (Some(cert), Some(key)) => Some((cert.into(), key.into())),
            (None, None) => None,
            _ => bail!("BUDGET_TLS_CERT and BUDGET_TLS_KEY must be set together"),
        };

        Ok(Self {
            data_dir: get("BUDGET_DATA_DIR")
                .unwrap_or_else(|| "data".into())
                .into(),
            port,
            web_dir: get("BUDGET_WEB_DIR")
                .unwrap_or_else(|| "web/dist".into())
                .into(),
            tls_names,
            tls_files,
        })
    }
}

fn is_host(name: &str) -> bool {
    name.parse::<IpAddr>().is_ok()
        || name.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(vars: &[(&str, &str)]) -> Result<Config> {
        Config::load(|key| {
            vars.iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.to_string())
        })
    }

    #[test]
    fn defaults() {
        let config = load(&[]).unwrap();
        assert_eq!(config.port, 8443);
        assert_eq!(config.tls_names, ["localhost"]);
        assert_eq!(config.tls_files, None);
    }

    #[test]
    fn reads_all_settings() {
        let config = load(&[
            ("BUDGET_DATA_DIR", "/data"),
            ("BUDGET_PORT", "9000"),
            ("BUDGET_WEB_DIR", "/app/web"),
            ("BUDGET_TLS_NAMES", "Budget.lan, 192.168.1.10,budget.lan"),
            ("BUDGET_TLS_CERT", "/certs/c.pem"),
            ("BUDGET_TLS_KEY", "/certs/k.pem"),
        ])
        .unwrap();
        assert_eq!(config.data_dir, PathBuf::from("/data"));
        assert_eq!(config.port, 9000);
        assert_eq!(config.web_dir, PathBuf::from("/app/web"));
        assert_eq!(config.tls_names, ["192.168.1.10", "budget.lan"]);
        assert_eq!(
            config.tls_files,
            Some(("/certs/c.pem".into(), "/certs/k.pem".into()))
        );
    }

    #[test]
    fn rejects_wrong_settings() {
        for vars in [
            [("BUDGET_PORT", "0")],
            [("BUDGET_PORT", "https")],
            [("BUDGET_TLS_NAMES", "https://budget.lan")],
            [("BUDGET_TLS_NAMES", ",")],
            [("BUDGET_TLS_CERT", "/certs/c.pem")],
        ] {
            assert!(load(&vars).is_err(), "{vars:?}");
        }
    }
}
