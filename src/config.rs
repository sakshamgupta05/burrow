//! Configuration from environment variables with defaults.

use std::path::PathBuf;

/// Application configuration loaded from environment variables.
#[derive(Debug, Clone)]
pub struct Config {
    /// AMQP connection URL (e.g. amqp://guest:guest@localhost:5672/%2f)
    pub amqp_url: String,
    /// HTTP server port
    pub port: u16,
    /// Log file path (default: ~/.burrow/burrow.log)
    pub log_path: PathBuf,
}

impl Config {
    /// Load config from environment variables with defaults.
    pub fn from_env() -> Self {
        let amqp_url = std::env::var("BURROW_AMQP_URL")
            .unwrap_or_else(|_| "amqp://guest:guest@localhost:5672/%2f".to_string());

        let port = std::env::var("BURROW_PORT")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(3672);

        let log_path = std::env::var("BURROW_LOG").map(PathBuf::from).unwrap_or_else(|_| {
            #[cfg(unix)]
            {
                std::env::var("HOME")
                    .ok()
                    .map(PathBuf::from)
                    .map(|h| h.join(".burrow").join("burrow.log"))
                    .unwrap_or_else(|| PathBuf::from("burrow.log"))
            }
            #[cfg(not(unix))]
            {
                PathBuf::from("burrow.log")
            }
        });

        Self {
            amqp_url,
            port,
            log_path,
        }
    }
}

impl Default for Config {
    fn default() -> Self {
        Self::from_env()
    }
}
