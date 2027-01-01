use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Config {
    #[serde(default = "default_max_history")]
    pub max_history: usize,
    #[serde(default = "default_poll_interval_ms")]
    pub poll_interval_ms: u64,
    #[serde(default)]
    pub ignore_patterns: Vec<String>,
}

fn default_max_history() -> usize {
    500
}

fn default_poll_interval_ms() -> u64 {
    500
}

impl Default for Config {
    fn default() -> Self {
        Self {
            max_history: default_max_history(),
            poll_interval_ms: default_poll_interval_ms(),
            ignore_patterns: Vec::new(),
        }
    }
}

pub fn load_config_from_path(path: &str) -> Config {
    match std::fs::read_to_string(path) {
        Ok(contents) => toml::from_str(&contents).unwrap_or_else(|e| {
            eprintln!("clippy: invalid config at {path}: {e} — using defaults");
            Config::default()
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Config::default(),
        Err(e) => {
            eprintln!("clippy: could not read config at {path}: {e} — using defaults");
            Config::default()
        }
    }
}

pub fn load_config() -> Config {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    load_config_from_path(&format!("{home}/.config/clippy/config.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn test_load_config_missing_file_returns_defaults() {
        let cfg = load_config_from_path("/tmp/clippy_nonexistent_config_xyz.toml");
        assert_eq!(cfg.max_history, 500);
        assert_eq!(cfg.poll_interval_ms, 500);
        assert!(cfg.ignore_patterns.is_empty());
    }

    #[test]
    fn test_load_config_malformed_returns_defaults() {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        writeln!(f, "this is not valid toml !!!@@##").unwrap();
        let cfg = load_config_from_path(f.path().to_str().unwrap());
        assert_eq!(cfg.max_history, 500); // falls back to defaults, does not exit
    }

    #[test]
    fn test_load_config_partial_override() {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        writeln!(f, "max_history = 100").unwrap();
        let cfg = load_config_from_path(f.path().to_str().unwrap());
        assert_eq!(cfg.max_history, 100);
        assert_eq!(cfg.poll_interval_ms, 500);
    }
}
