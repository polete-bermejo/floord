use anyhow::anyhow;
use clap::{CommandFactory, FromArgMatches, Parser};
use floord::AUMID;
use log::error;
use serde::Deserialize;
use std::path::PathBuf;
mod app;
mod config;

#[derive(Parser, Deserialize)]
#[command(version, about, long_about = None, group(
        clap::ArgGroup::new("services")
            .args(["organizer", "cleanup", "config"])
            .required(true)
            .multiple(true)
    ))]
#[allow(clippy::struct_excessive_bools)]
struct Cli {
    /// Enables the inbox organizer function
    #[arg(long, help_heading = "Inbox organizer", default_value_t = false)]
    organizer: bool,

    /// Directory used as inbox [default: Downloads]
    #[arg(long, help_heading = "Inbox organizer", requires = "organizer")]
    inbox: Option<PathBuf>,

    /// Amount of time in seconds that floord waits for a file to be moved
    /// (watches the modified value)
    #[arg(
        long,
        help_heading = "Inbox organizer",
        requires = "organizer",
        default_value_t = 300
    )]
    delay: u64,

    /// Enables the cleanup function
    #[arg(long, help_heading = "Cleanup", default_value_t = false)]
    cleanup: bool,

    /// Paths to execute cleanup
    #[arg(long, help_heading = "Cleanup", requires = "cleanup")]
    paths: Vec<PathBuf>,

    /// Time in days until a file goes to the `SoonDeleted` folder
    #[arg(
        long,
        help_heading = "Cleanup",
        requires = "cleanup",
        default_value_t = 30
    )]
    span: u64,

    /// Time in days until a file gets permanently DELETED from the `SoonDeleted` folder
    #[arg(
        long,
        help_heading = "Cleanup",
        requires = "cleanup",
        default_value_t = 7
    )]
    grace: u64,

    /// Allow daemon to execute deletion actions over the `SoonDeleted` folders according to the grace and span times
    #[arg(
        long,
        help_heading = "Cleanup",
        requires = "cleanup",
        default_value_t = false
    )]
    allow_deletion: bool,

    /// Executes in loop/daemon-mode.
    /// Needed for the execution as a service
    #[arg(long, help_heading = "Daemon", default_value_t = false)]
    daemon: bool,

    /// Enable notifications
    #[arg(long, help_heading = "Daemon", default_value_t = false)]
    notify: bool,

    /// Path to configuration file
    #[arg(long, help_heading = "Configuration", conflicts_with_all ([
        "organizer",
        "inbox",
        "delay",
        "cleanup",
        "span",
        "grace",
        "allow_deletion",
        "notify",
        "paths",
        "daemon"
    ]))]
    config: Option<PathBuf>,
}
#[cfg(target_os = "windows")]
fn register_app_windows(aumid: &str, app_name: &str) -> anyhow::Result<()> {
    use uuid::Uuid;

    let clsid = Uuid::new_v5(&Uuid::NAMESPACE_OID, aumid.as_bytes()).to_string();

    if let Err(e) = register_app_for_toast::register(aumid, &clsid, Some(app_name)) {
        eprintln!("Error in Floord register: {e}");
    }
    
    Ok(())
}

fn main() -> anyhow::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let mut cmd = Cli::command();
    if let Some(dir) = dirs::config_dir() {
        cmd = cmd.about(format!(
            "Floor daemon - File organizer and cleaner.\n\
             Modify its values in '{}' and reload.",
            dir.join("floord/config.toml").display()
        ));
    }
    let Ok(arguments) = Cli::from_arg_matches(&cmd.get_matches()) else {
        error!("Couldn't get arguments");
        return Err(anyhow!("Couldn't get arguments"));
    };
    app::run(arguments)?;

    #[cfg(target_os = "windows")]
    register_app_windows(AUMID, env!("CARGO_CRATE_NAME"))?;
    
    Ok(())
}
