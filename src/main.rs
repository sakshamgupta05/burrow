//! Burrow: HTTP-to-AMQP bridge daemon. CLI entrypoint and serve.

use burrow::{config, daemon, server};

use clap::{Parser, Subcommand};
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::Duration;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

#[derive(clap::Parser)]
#[command(name = "burrow", about = "HTTP-to-AMQP bridge daemon")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Install daemon (launchd on macOS, systemd on Linux) and load/enable it
    Install,
    /// Unload/disable daemon and remove daemon file
    Uninstall,
    /// Print running status, port, and AMQP connectivity
    Status,
    /// Tail ~/.burrow/burrow.log
    Logs,
    /// Start the HTTP server (used by daemon)
    Serve,
}

fn init_logging(log_path: &std::path::Path) {
    if let Some(parent) = log_path.parent() {
        std::fs::create_dir_all(parent).unwrap_or_else(|e| {
            eprintln!("Could not create log directory {}: {}", parent.display(), e);
            std::process::exit(1);
        });
    }
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
        .unwrap_or_else(|e| {
            eprintln!("Could not open log file {}: {}", log_path.display(), e);
            std::process::exit(1);
        });
    tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer().with_writer(std::sync::Mutex::new(file)))
        .init();
}

fn tail_logs(log_path: &Path) -> io::Result<()> {
    if !log_path.exists() {
        writeln!(io::stderr(), "Log file does not exist yet: {}", log_path.display())?;
        return Ok(());
    }
    let mut f = std::fs::File::open(log_path)?;
    let meta = f.metadata()?;
    let len = meta.len();
    const TAIL_LINES: usize = 20;
    const CHUNK: u64 = 4096;
    let start = len.saturating_sub(CHUNK * 4);
    f.seek(SeekFrom::Start(start))?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf)?;
    let s = String::from_utf8_lossy(&buf);
    let lines: Vec<&str> = s.lines().collect();
    let to_show = if lines.len() <= TAIL_LINES {
        lines.as_slice()
    } else {
        &lines[lines.len() - TAIL_LINES..]
    };
    for line in to_show {
        println!("{}", line);
    }
    drop(f);

    // Follow: poll for new content
    let mut last_len = len;
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let mut f = match std::fs::File::open(log_path) {
            Ok(f) => f,
            Err(_) => continue,
        };
        let meta = f.metadata()?;
        let new_len = meta.len();
        if new_len < last_len {
            last_len = 0;
        }
        if new_len > last_len {
            f.seek(SeekFrom::Start(last_len))?;
            let mut r = BufReader::new(f);
            let mut line = String::new();
            while r.read_line(&mut line)? > 0 {
                print!("{}", line);
                line.clear();
            }
            last_len = new_len;
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Install => {
            daemon::install()?;
        }
        Commands::Uninstall => {
            daemon::uninstall()?;
        }
        Commands::Status => {
            daemon::status()?;
        }
        Commands::Logs => {
            let config = config::Config::from_env();
            tail_logs(&config.log_path)?;
        }
        Commands::Serve => {
            let config = config::Config::from_env();
            init_logging(&config.log_path);

            let addr = std::net::SocketAddr::from(([0, 0, 0, 0], config.port));
            tracing::info!("Listening on {}", addr);
            let listener = tokio::net::TcpListener::bind(addr).await?;
            let app = server::app(config);
            axum::serve(listener, app).await?;
        }
    }

    Ok(())
}
