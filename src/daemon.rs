//! Daemon install/uninstall/status and plist/systemd unit generation.

use crate::config::Config;
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;

const LAUNCHD_LABEL: &str = "sh.burrow";
const LAUNCHD_PLIST_PATH: &str = "Library/LaunchAgents/sh.burrow.plist";

/// Path to the launchd plist (under $HOME).
pub fn launchd_plist_path() -> PathBuf {
    std::env::var("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(LAUNCHD_PLIST_PATH)
}

/// Path to the systemd user unit file.
pub fn systemd_unit_path() -> PathBuf {
    std::env::var("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(".config/systemd/user/burrow.service")
}

/// Generate launchd plist XML. binary_path and port must be substituted (e.g. from config).
pub fn generate_plist(binary_path: &str, port: u16) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{label}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{binary}</string>
        <string>serve</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <true/>
    <key>StandardOutPath</key>
    <string>{log_path}</string>
    <key>StandardErrorPath</key>
    <string>{log_path}</string>
    <key>EnvironmentVariables</key>
    <dict>
        <key>BURROW_PORT</key>
        <string>{port}</string>
    </dict>
</dict>
</plist>
"#,
        label = LAUNCHD_LABEL,
        binary = binary_path,
        log_path = Config::from_env().log_path.display(),
        port = port,
    )
}

/// Generate systemd user unit content.
pub fn generate_systemd_unit(binary_path: &str, port: u16) -> String {
    format!(
        r#"[Unit]
Description=Burrow HTTP-to-AMQP bridge daemon
After=network.target

[Service]
Type=simple
ExecStart={binary} serve
Restart=always
RestartSec=3
Environment=BURROW_PORT={port}

[Install]
WantedBy=default.target
"#,
        binary = binary_path,
        port = port,
    )
}

/// Install daemon: write plist or systemd unit and load/enable.
pub fn install() -> io::Result<()> {
    let config = Config::from_env();
    let binary = std::env::current_exe()
        .unwrap_or_else(|_| PathBuf::from("burrow"))
        .display()
        .to_string();

    #[cfg(target_os = "macos")]
    {
        let path = launchd_plist_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let plist = generate_plist(&binary, config.port);
        fs::write(&path, plist)?;
        std::process::Command::new("launchctl")
            .args(["load", path.to_str().unwrap_or("")])
            .status()?;
        println!("Installed launchd agent at {}", path.display());
    }

    #[cfg(target_os = "linux")]
    {
        let path = systemd_unit_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let unit = generate_systemd_unit(&binary, config.port);
        fs::write(&path, unit)?;
        std::process::Command::new("systemctl")
            .args(["--user", "enable", "--now", "burrow"])
            .status()?;
        println!("Installed systemd user unit at {}", path.display());
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = (config, binary);
        eprintln!("Daemon install is only supported on macOS (launchd) and Linux (systemd).");
    }

    Ok(())
}

/// Uninstall: unload/disable and remove daemon file.
pub fn uninstall() -> io::Result<()> {
    #[cfg(target_os = "macos")]
    {
        let path = launchd_plist_path();
        let _ = std::process::Command::new("launchctl")
            .args(["unload", path.to_str().unwrap_or("")])
            .status();
        if path.exists() {
            fs::remove_file(&path)?;
            println!("Removed {}", path.display());
        }
    }

    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("systemctl")
            .args(["--user", "disable", "--now", "burrow"])
            .status();
        let path = systemd_unit_path();
        if path.exists() {
            fs::remove_file(&path)?;
            println!("Removed {}", path.display());
        }
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        eprintln!("Daemon uninstall is only supported on macOS and Linux.");
    }

    Ok(())
}

/// Print status: running or not, port, AMQP connectivity (best-effort via HTTP to self).
pub fn status() -> io::Result<()> {
    let config = Config::from_env();
    let url = format!("http://127.0.0.1:{}/health", config.port);

    #[cfg(target_os = "macos")]
    {
        let path = launchd_plist_path();
        let loaded = std::process::Command::new("launchctl")
            .args(["list"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).contains(LAUNCHD_LABEL))
            .unwrap_or(false);
        writeln!(io::stdout(), "Daemon (launchd): {}", if loaded { "loaded" } else { "not loaded" })?;
        if path.exists() {
            writeln!(io::stdout(), "Plist: {}", path.display())?;
        }
    }

    #[cfg(target_os = "linux")]
    {
        let out = std::process::Command::new("systemctl")
            .args(["--user", "is-active", "burrow"])
            .output();
        let active = out
            .map(|o| o.status.success())
            .unwrap_or(false);
        writeln!(io::stdout(), "Daemon (systemd): {}", if active { "active" } else { "inactive" })?;
        writeln!(io::stdout(), "Unit: {}", systemd_unit_path().display())?;
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        writeln!(io::stdout(), "Daemon: not supported on this platform")?;
    }

    writeln!(io::stdout(), "Port: {}", config.port)?;
    writeln!(io::stdout(), "Health URL: {}", url)?;

    // Check if something is listening on the port
    if std::net::TcpStream::connect(format!("127.0.0.1:{}", config.port)).is_ok() {
        writeln!(io::stdout(), "Server: listening (check AMQP via: curl {})", url)?;
    } else {
        writeln!(io::stdout(), "Server: not reachable (is burrow serve running?)")?;
    }

    Ok(())
}
