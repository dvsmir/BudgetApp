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
    /// The name with which other devices find the computer, such as "homepc.local".
    pub computer: Option<String>,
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
            .unwrap_or_default()
            .split(',')
            .map(|name| name.trim().to_lowercase())
            .filter(|name| !name.is_empty())
            .collect();
        for name in &tls_names {
            if !is_host(name) {
                bail!("BUDGET_TLS_NAMES has an invalid host name or IP address: {name}");
            }
        }
        // Docker sets it from `--hostname`.
        let own_names = get("HOSTNAME").map(|name| computer_names(&name));
        let computer = own_names.as_ref().and_then(|names| names.last().cloned());
        tls_names.extend(own_names.unwrap_or_default());
        tls_names.push("localhost".into());
        tls_names.sort();
        tls_names.dedup();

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
            computer,
            tls_files,
        })
    }
}

/// The names of the computer in its network, last the one that most devices find. None when the
/// container only has the random name that it got by itself, which changes with each upgrade.
fn computer_names(name: &str) -> Vec<String> {
    let name = name.to_lowercase();
    let random = name.len() == 12 && name.chars().all(|c| c.is_ascii_hexdigit());
    if random || name == "localhost" || name.parse::<IpAddr>().is_ok() {
        return vec![];
    }
    let first = name.split('.').next().unwrap_or_default().to_owned();
    if !is_host(&name) {
        tracing::warn!("the name of the computer cannot be in a certificate: {name}");
        return vec![];
    }
    let local = format!("{first}.local");
    vec![name, first, local]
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
        assert_eq!(config.computer, None);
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
        assert_eq!(
            config.tls_names,
            ["192.168.1.10", "budget.lan", "localhost"]
        );
        assert_eq!(
            config.tls_files,
            Some(("/certs/c.pem".into(), "/certs/k.pem".into()))
        );
    }

    #[test]
    fn covers_the_name_of_the_computer() {
        let names = |vars: &[(&str, &str)]| {
            let config = load(vars).unwrap();
            (config.tls_names.join(" "), config.computer)
        };
        let local = Some("homepc.local".to_owned());
        assert_eq!(
            names(&[("HOSTNAME", "HOMEPC")]),
            ("homepc homepc.local localhost".into(), local.clone())
        );
        // As macOS says it, and with the domain of a network.
        assert_eq!(
            names(&[("HOSTNAME", "homepc.local")]),
            ("homepc homepc.local localhost".into(), local.clone())
        );
        assert_eq!(
            names(&[("HOSTNAME", "homepc.example.lan")]),
            (
                "homepc homepc.example.lan homepc.local localhost".into(),
                local.clone()
            )
        );
        assert_eq!(
            names(&[
                ("HOSTNAME", "homepc"),
                ("BUDGET_TLS_NAMES", "a.example.com")
            ]),
            ("a.example.com homepc homepc.local localhost".into(), local)
        );
        // The random name of a container, and names that a certificate cannot have.
        for name in ["b79382206a19", "localhost", "home_pc", "192.168.1.10"] {
            assert_eq!(names(&[("HOSTNAME", name)]), ("localhost".into(), None));
        }
    }

    #[test]
    fn rejects_wrong_settings() {
        for vars in [
            [("BUDGET_PORT", "0")],
            [("BUDGET_PORT", "https")],
            [("BUDGET_TLS_NAMES", "https://budget.lan")],
            [("BUDGET_TLS_CERT", "/certs/c.pem")],
        ] {
            assert!(load(&vars).is_err(), "{vars:?}");
        }
    }
}
