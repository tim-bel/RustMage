//! Environment-driven configuration for `mage-server`.

use std::path::PathBuf;

pub const DEFAULT_BIND: &str = "0.0.0.0";
pub const DEFAULT_PORT: u16 = 2060;
pub const DEFAULT_DATA_DIR: &str = "data/sets";
pub const DEFAULT_IMAGE_CACHE_DIR: &str = "data/images";
pub const DEFAULT_STATIC_DIR: &str = "client/dist";

/// Runtime server configuration loaded from environment variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerConfig {
    /// Interface to bind (`MAGE_BIND`, default `"0.0.0.0"`).
    pub bind: String,
    /// Port to listen on (`MAGE_PORT`, fallback `PORT`, default `2060`).
    pub port: u16,
    /// Optional explicit bind address override (`MAGE_BIND_ADDR`).
    pub bind_addr_override: Option<String>,
    /// Card DSL catalog directory (`MAGE_DATA_DIR`, default `"data/sets"`).
    pub data_dir: PathBuf,
    /// On-disk Scryfall card image cache directory (`MAGE_IMAGE_CACHE_DIR`, default `"data/images"`).
    pub image_cache_dir: PathBuf,
    /// Static frontend build directory for single-port serving (`MAGE_STATIC_DIR`, default `"client/dist"`).
    pub static_dir: PathBuf,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind: DEFAULT_BIND.to_string(),
            port: DEFAULT_PORT,
            bind_addr_override: None,
            data_dir: PathBuf::from(DEFAULT_DATA_DIR),
            image_cache_dir: PathBuf::from(DEFAULT_IMAGE_CACHE_DIR),
            static_dir: PathBuf::from(DEFAULT_STATIC_DIR),
        }
    }
}

impl ServerConfig {
    /// Loads server configuration from process environment variables.
    pub fn from_env() -> Self {
        Self::from_lookup(|key| std::env::var(key).ok())
    }

    /// Loads server configuration from an injectable lookup function (useful for unit tests).
    pub fn from_lookup<F>(get: F) -> Self
    where
        F: Fn(&str) -> Option<String>,
    {
        let bind = get("MAGE_BIND")
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_BIND.to_string());

        let port = get("MAGE_PORT")
            .or_else(|| get("PORT"))
            .and_then(|s| s.trim().parse::<u16>().ok())
            .unwrap_or(DEFAULT_PORT);

        let bind_addr_override = get("MAGE_BIND_ADDR").filter(|s| !s.trim().is_empty());

        let data_dir = get("MAGE_DATA_DIR")
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_DATA_DIR));

        let image_cache_dir = get("MAGE_IMAGE_CACHE_DIR")
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_IMAGE_CACHE_DIR));

        let static_dir = get("MAGE_STATIC_DIR")
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(DEFAULT_STATIC_DIR));

        Self {
            bind,
            port,
            bind_addr_override,
            data_dir,
            image_cache_dir,
            static_dir,
        }
    }

    /// Returns the socket address string to bind (e.g. `"0.0.0.0:2060"`).
    pub fn socket_addr(&self) -> String {
        if let Some(explicit) = &self.bind_addr_override {
            explicit.clone()
        } else {
            format!("{}:{}", self.bind, self.port)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn defaults_to_port_2060_and_expected_dirs() {
        let cfg = ServerConfig::from_lookup(|_| None);
        assert_eq!(cfg.bind, "0.0.0.0");
        assert_eq!(cfg.port, 2060);
        assert_eq!(cfg.socket_addr(), "0.0.0.0:2060");
        assert_eq!(cfg.data_dir, PathBuf::from("data/sets"));
        assert_eq!(cfg.image_cache_dir, PathBuf::from("data/images"));
        assert_eq!(cfg.static_dir, PathBuf::from("client/dist"));
    }

    #[test]
    fn respects_mage_port_and_port_fallback() {
        let mut env = HashMap::new();
        env.insert("PORT", "3000");
        env.insert("MAGE_BIND", "127.0.0.1");
        let cfg = ServerConfig::from_lookup(|k| env.get(k).map(|v| (*v).to_string()));
        assert_eq!(cfg.socket_addr(), "127.0.0.1:3000");

        env.insert("MAGE_PORT", "2065");
        let cfg2 = ServerConfig::from_lookup(|k| env.get(k).map(|v| (*v).to_string()));
        assert_eq!(cfg2.socket_addr(), "127.0.0.1:2065");
    }
}
