#[derive(Debug, Clone, Default)]
pub struct NetworkConfig {
    pub loopback_if: String,
    pub ethernet_if: String,
    pub address: String,
    pub netmask: String,
    pub gateway: String,
}

pub fn load(path: &str) -> Result<NetworkConfig, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("chitin-net: read {path}: {e}"))?;
    let mut cfg = NetworkConfig::default();
    let mut section = "";
    for line in text.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = &line[1..line.len() - 1];
            continue;
        }
        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        let val = val.trim().trim_matches('"');
        match (section, key) {
            ("loopback", "interface") => cfg.loopback_if = val.to_string(),
            ("ethernet", "interface") => cfg.ethernet_if = val.to_string(),
            ("ethernet", "address") => cfg.address = val.to_string(),
            ("ethernet", "netmask") => cfg.netmask = val.to_string(),
            ("ethernet", "gateway") => cfg.gateway = val.to_string(),
            _ => {}
        }
    }
    if cfg.loopback_if.is_empty() {
        cfg.loopback_if = "lo".into();
    }
    Ok(cfg)
}