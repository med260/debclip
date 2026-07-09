pub mod clipboard;
pub mod config;
pub mod daemon;
pub mod db;
pub mod hotkey;
pub mod ui;

use clap::{Parser, Subcommand};
use config::ConfigManager;
use db::ClipboardDB;

#[derive(Parser)]
#[command(
    name = "debclip",
    version = "2.0.0",
    about = "Clipboard history manager"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Start the clipboard history daemon (background service)
    Daemon,
    /// Show clipboard history popup window
    Show,
    /// Run first-time setup wizard
    Setup {
        /// Force re-registration even if already registered
        #[arg(short, long)]
        force: bool,
    },
    /// Clear all clipboard history
    Clear,
    /// Show debclip status
    Status,
}

fn main() {
    let _ = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).try_init();
    let cli = Cli::parse();

    match &cli.command {
        Commands::Daemon => cmd_daemon(),
        Commands::Show => cmd_show(),
        Commands::Setup { force } => cmd_setup(*force),
        Commands::Clear => cmd_clear(),
        Commands::Status => cmd_status(),
    }
}

fn cmd_daemon() {
    let mut daemon = match daemon::ClipboardDaemon::new() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{RED}Error starting daemon:{RESET} {e:#}");
            std::process::exit(1);
        }
    };
    if let Err(e) = daemon.run() {
        eprintln!("{RED}Daemon error:{RESET} {e:#}");
        std::process::exit(1);
    }
}

fn cmd_show() {
    ui::run_ui();
}

fn cmd_setup(force: bool) {
    let mut config = match ConfigManager::new() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{RED}Error loading config:{RESET} {e:#}");
            std::process::exit(1);
        }
    };

    if config.get().hotkey.registered && !force {
        println!("{GREEN}Hotkey already registered.{RESET}");
        println!("  Use {CYAN}debclip setup --force{RESET} to re-register.");
        return;
    }

    match hotkey::register_hotkey() {
        Ok((success, msg)) => {
            if success {
                println!("{GREEN}{msg}{RESET}");
                if let Err(e) = config.mark_hotkey_registered() {
                    eprintln!(
                        "{YELLOW}Warning: failed to mark hotkey registered in config: {e}{RESET}"
                    );
                }
            } else {
                println!("{YELLOW}{msg}{RESET}");
            }
        }
        Err(e) => {
            eprintln!("{RED}Hotkey registration failed:{RESET} {e:#}");
            std::process::exit(1);
        }
    }
}

fn cmd_clear() {
    let config = match ConfigManager::new() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{RED}Error loading config:{RESET} {e:#}");
            std::process::exit(1);
        }
    };

    let db = match ClipboardDB::new(config.get().max_history) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{RED}Error opening database:{RESET} {e:#}");
            std::process::exit(1);
        }
    };

    let count = db.count().unwrap_or(0);
    match db.clear_all() {
        Ok(()) => println!("{GREEN}Cleared {count} entries from clipboard history.{RESET}"),
        Err(e) => eprintln!("{RED}Error clearing database:{RESET} {e:#}"),
    }
}

fn cmd_status() {
    let config = match ConfigManager::new() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{RED}Error loading config:{RESET} {e:#}");
            std::process::exit(1);
        }
    };

    let cfg = config.get();
    let db = match ClipboardDB::new(cfg.max_history) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{RED}Error opening database:{RESET} {e:#}");
            std::process::exit(1);
        }
    };

    let count = db.count().unwrap_or(0);
    let hotkey_status = if cfg.hotkey.registered {
        format!("{GREEN}Registered{RESET} ({})", cfg.hotkey.binding)
    } else {
        format!("{YELLOW}Not registered{RESET}")
    };

    let daemon_status = if is_daemon_running() {
        format!("{GREEN}Running{RESET}")
    } else {
        format!("{YELLOW}Not running{RESET}")
    };

    println!("┌─ {CYAN}DebClip Status{RESET} ─────────────────");
    println!("│ Version:   2.0.0");
    println!("│ Backend:   {}", current_backend());
    println!("│ Daemon:    {daemon_status}");
    println!("│ Hotkey:    {hotkey_status}");
    println!("│ History:   {count} entries (max {})", cfg.max_history);
    println!("│ Config:    {}", config.path().display());
    println!("└──────────────────────────────");
    println!(" {CYAN}github.com/med260{RESET}");
}

fn current_backend() -> String {
    let session = std::env::var("XDG_SESSION_TYPE").unwrap_or_default();
    if session == "wayland" {
        "Wayland".into()
    } else if session == "x11" || session.is_empty() {
        "X11".into()
    } else {
        session
    }
}

fn is_daemon_running() -> bool {
    // Check for PID file
    let pid_path = dirs::runtime_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("/tmp"))
        .join("debclip.pid");

    if let Ok(pid_str) = std::fs::read_to_string(&pid_path) {
        if let Ok(pid) = pid_str.trim().parse::<i32>() {
            // Check if process exists
            return std::path::Path::new(&format!("/proc/{pid}")).exists();
        }
    }
    false
}

const RED: &str = "\x1b[31m";
const GREEN: &str = "\x1b[32m";
const YELLOW: &str = "\x1b[33m";
const CYAN: &str = "\x1b[36m";
const RESET: &str = "\x1b[0m";
