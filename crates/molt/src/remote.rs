//! Static HTTPS repository: `index.json` plus `.molt` files (SPEC §10.7).

use std::env;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use ureq::tls::{parse_pem, PemItem, RootCerts, TlsConfig};

use crate::manifest::{is_plain, key_value};
use crate::registry;

const CONFIG: &str = "etc/chitin/molt.toml";
const MAX_INDEX: u64 = 16 << 20;
const MAX_PACKAGE: u64 = 1 << 30;

#[derive(Debug, Clone, PartialEq)]
pub struct Version {
    pub version: String,
    pub channel: String,
    pub artifact: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Package {
    pub name: String,
    pub default: String,
    pub versions: Vec<Version>,
}

impl Package {
    pub fn default_version(&self) -> &Version {
        // parse_index guarantees that the default is listed.
        self.versions.iter().find(|v| v.version == self.default).unwrap_or(&self.versions[0])
    }
}

/// `{"packages": [{"name", "default", "versions": [{"version", "channel", "artifact"}]}]}`
pub fn parse_index(data: &[u8]) -> Result<Vec<Package>, String> {
    let json: Value = serde_json::from_slice(data).map_err(|e| format!("index.json: {e}"))?;
    let text = |v: &Value, key: &str| -> Result<String, String> {
        let s = v[key].as_str().ok_or_else(|| format!("index.json: missing '{key}'"))?;
        if key != "artifact" && !is_plain(s) {
            return Err(format!("index.json: invalid {key} '{}'", s.escape_default()));
        }
        Ok(s.to_string())
    };
    let items = |v: &Value, key: &str| -> Result<Vec<Value>, String> {
        v[key].as_array().cloned().ok_or_else(|| format!("index.json: missing '{key}' list"))
    };
    let mut out = Vec::new();
    for p in items(&json, "packages")? {
        let mut versions = Vec::new();
        for v in items(&p, "versions")? {
            versions.push(Version {
                version: text(&v, "version")?,
                channel: text(&v, "channel")?,
                artifact: text(&v, "artifact")?,
            });
        }
        let (name, default) = (text(&p, "name")?, text(&p, "default")?);
        if !versions.iter().any(|v| v.version == default) {
            return Err(format!("index.json: {name}: default {default} is not in its versions"));
        }
        out.push(Package { name, default, versions });
    }
    Ok(out)
}

pub struct Repo {
    base: String,
    agent: ureq::Agent,
    root: PathBuf,
}

impl Repo {
    pub fn open(root: &Path) -> Result<Repo, String> {
        let text = fs::read_to_string(root.join(CONFIG)).unwrap_or_default();
        let get = |key| text.lines().filter_map(key_value).find(|(k, _)| *k == key).map(|(_, v)| v.to_string());
        let base = env::var("CHITIN_MOLT_REPO")
            .ok()
            .or_else(|| get("repo"))
            .filter(|url| !url.is_empty())
            .ok_or(format!("no repository set; add repo = \"https://…\" to /{CONFIG}"))?;
        if !base.starts_with("https://") {
            return Err(format!("repository must use https://, got '{base}'"));
        }
        let roots = match get("ca") {
            None => RootCerts::WebPki,
            Some(path) => {
                let pem = fs::read(&path).map_err(|e| format!("ca {path}: {e}"))?;
                let certs: Vec<_> = parse_pem(&pem)
                    .filter_map(|item| match item {
                        Ok(PemItem::Certificate(c)) => Some(c),
                        _ => None,
                    })
                    .collect();
                if certs.is_empty() {
                    return Err(format!("ca {path}: no certificate found"));
                }
                RootCerts::from(certs)
            }
        };
        let tls = TlsConfig::builder()
            .unversioned_rustls_crypto_provider(Arc::new(rustls_rustcrypto::provider()))
            .root_certs(roots)
            .build();
        let agent = ureq::Agent::config_builder()
            .https_only(true)
            .tls_config(tls)
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .build()
            .into();
        Ok(Repo { base: base.trim_end_matches('/').to_string(), agent, root: root.to_path_buf() })
    }

    /// Artifact paths are relative to the repository URL unless they are full URLs.
    fn url(&self, path: &str) -> String {
        if path.contains("://") {
            path.to_string()
        } else {
            format!("{}/{}", self.base, path.trim_start_matches('/'))
        }
    }

    fn get(&self, url: &str, limit: u64) -> Result<impl Read, String> {
        let response = self.agent.get(url).call().map_err(|e| format!("{url}: {e}"))?;
        Ok(response.into_body().into_with_config().limit(limit).reader())
    }

    pub fn sync(&self) -> Result<Vec<Package>, String> {
        let url = self.url("index.json");
        let mut data = Vec::new();
        self.get(&url, MAX_INDEX)?.read_to_end(&mut data).map_err(|e| format!("{url}: {e}"))?;
        let packages = parse_index(&data)?;
        fs::create_dir_all(registry::dir(&self.root)).map_err(|e| format!("registry: {e}"))?;
        registry::write_atomic(&index_path(&self.root), &data)?;
        Ok(packages)
    }

    /// Download into the cache. Published versions do not change, so a cached file is reused.
    pub fn fetch(&self, name: &str, v: &Version) -> Result<PathBuf, String> {
        let dir = registry::dir(&self.root).join("cache");
        fs::create_dir_all(&dir).map_err(|e| format!("cache: {e}"))?;
        let path = dir.join(format!("{name}-{}.molt", v.version));
        if path.is_file() {
            return Ok(path);
        }
        let url = self.url(&v.artifact);
        let part = path.with_extension("part");
        let save = || -> io::Result<()> {
            let mut body = self.get(&url, MAX_PACKAGE).map_err(io::Error::other)?;
            let mut file = File::create(&part)?;
            io::copy(&mut body, &mut file)?;
            file.sync_all()?;
            fs::rename(&part, &path)
        };
        save().map_err(|e| {
            let _ = fs::remove_file(&part);
            format!("download {name}: {e}")
        })?;
        Ok(path)
    }
}

fn index_path(root: &Path) -> PathBuf {
    registry::dir(root).join("index.json")
}

/// Index saved by the last `molt sync`; empty when there was none.
pub fn cached_index(root: &Path) -> Result<Vec<Package>, String> {
    match fs::read(index_path(root)) {
        Ok(data) => parse_index(&data),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("index.json: {e}")),
    }
}
