use anyhow::anyhow;
use clap::{CommandFactory, FromArgMatches, Parser};
use log::error;
use serde::Deserialize;
use std::path::PathBuf;

#[cfg(target_os = "windows")]
use floord::AUMID;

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

    #[cfg(target_os = "windows")]
    register_app_windows(AUMID, env!("CARGO_CRATE_NAME"))?;

    app::run(arguments)?;

    Ok(())
}

#[cfg(test)]
mod binary_tests {
    use super::*;

    use std::time::Duration;

    use crate::{
        app::{C_LOOP_INTERVAL, O_LOOP_INTERVAL},
        config::Configuration,
    };

    fn parse(arguments: &[&str]) -> Result<Cli, clap::Error> {
        let mut argv = vec!["floord"];
        argv.extend_from_slice(arguments);
        Cli::try_parse_from(argv)
    }

    #[test]
    fn loop_intervals_match_the_documented_values() {
        assert_eq!(O_LOOP_INTERVAL, Duration::from_secs(5));
        assert_eq!(C_LOOP_INTERVAL, Duration::from_mins(5));
    }

    #[test]
    fn organizer_defaults() {
        let args = parse(&["--organizer"]).unwrap();

        assert!(args.organizer);
        assert!(!args.cleanup);
        assert_eq!(args.delay, 300);
        assert!(args.inbox.is_none());
        assert!(args.paths.is_empty());
        assert_eq!(args.span, 30);
        assert_eq!(args.grace, 7);
        assert!(!args.allow_deletion);
        assert!(!args.daemon);
        assert!(!args.notify);
        assert!(args.config.is_none());
    }

    #[test]
    fn cleanup_defaults() {
        let args = parse(&["--cleanup"]).unwrap();

        assert!(args.cleanup);
        assert!(!args.organizer);
        assert!(args.paths.is_empty());
        assert_eq!(args.span, 30);
        assert_eq!(args.grace, 7);
        assert!(!args.allow_deletion);
    }

    #[test]
    fn config_solo_is_valid() {
        let args = parse(&["--config", "file.toml"]).unwrap();

        assert_eq!(args.config, Some(PathBuf::from("file.toml")));
        assert!(!args.organizer);
        assert!(!args.cleanup);
    }

    #[test]
    fn services_can_be_combined() {
        let args = parse(&["--organizer", "--cleanup"]).unwrap();

        assert!(args.organizer);
        assert!(args.cleanup);
    }

    #[test]
    fn no_service_is_rejected() {
        assert!(parse(&[]).is_err());
    }

    #[test]
    fn each_service_flag_requires_its_service() {
        let invalid = [
            &["--inbox", "dir"][..],
            &["--delay", "1"][..],
            &["--paths", "dir"][..],
            &["--span", "1"][..],
            &["--grace", "1"][..],
            &["--allow-deletion"][..],
        ];

        for arguments in invalid {
            assert!(
                parse(arguments).is_err(),
                "expected failure for arguments: {arguments:?}"
            );
        }
    }

    #[test]
    fn config_conflicts_with_every_other_flag() {
        let invalid = [
            &["--config", "file.toml", "--daemon"][..],
            &["--config", "file.toml", "--notify"][..],
            &["--config", "file.toml", "--organizer"][..],
            &["--config", "file.toml", "--inbox", "dir"][..],
            &["--config", "file.toml", "--delay", "1"][..],
            &["--config", "file.toml", "--cleanup"][..],
            &["--config", "file.toml", "--paths", "dir"][..],
            &["--config", "file.toml", "--span", "1"][..],
            &["--config", "file.toml", "--grace", "1"][..],
            &["--config", "file.toml", "--allow-deletion"][..],
        ];

        for arguments in invalid {
            assert!(
                parse(arguments).is_err(),
                "expected failure for arguments: {arguments:?}"
            );
        }
    }

    #[test]
    fn accepts_daemon_and_notify_flags() {
        let args = parse(&["--cleanup", "--daemon", "--notify"]).unwrap();

        assert!(args.daemon);
        assert!(args.notify);
    }

    #[test]
    fn accepts_zero_values() {
        let args = parse(&[
            "--cleanup",
            "--span",
            "0",
            "--grace",
            "0",
            "--allow-deletion",
        ])
        .unwrap();

        assert_eq!(args.span, 0);
        assert_eq!(args.grace, 0);
        assert!(args.allow_deletion);
    }

    #[test]
    fn rejects_invalid_numeric_values() {
        assert!(parse(&["--organizer", "--delay", "nope"]).is_err());
        assert!(parse(&["--organizer", "--delay", "-1"]).is_err());
        assert!(parse(&["--cleanup", "--span", "nope"]).is_err());
        assert!(parse(&["--cleanup", "--grace", "nope"]).is_err());
    }

    #[test]
    fn collects_multiple_cleanup_paths() {
        let args = parse(&[
            "--cleanup",
            "--paths",
            "one",
            "--paths",
            "two",
            "--paths",
            "three",
        ])
        .unwrap();

        assert_eq!(
            args.paths,
            vec![
                PathBuf::from("one"),
                PathBuf::from("two"),
                PathBuf::from("three")
            ]
        );
    }

    #[test]
    fn config_template_deserializes_into_configuration() {
        let configuration: Configuration =
            toml::from_str(include_str!("../config_template.toml")).unwrap();

        assert!(!configuration.daemon);

        let organizer = configuration.organizer.expect("organizer section missing");
        assert!(organizer.inbox.is_none());
        assert_eq!(organizer.delay, 300);
        assert!(organizer.notify);

        let cleanup = configuration.cleanup.expect("cleanup section missing");
        assert!(cleanup.paths.is_empty());
        assert_eq!(cleanup.span, 30);
        assert_eq!(cleanup.grace, 7);
        assert!(cleanup.notify);
        assert!(!cleanup.allow_deletion);
    }
}
