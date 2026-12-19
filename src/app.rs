use std::{
    path::{Path, PathBuf},
    sync::{Arc, PoisonError, RwLock},
    thread::{self, sleep},
    time::{Duration, SystemTime},
};

use dirs::{audio_dir, document_dir, download_dir, picture_dir, video_dir};
use floord::services::{cleanup_service, saving_service};
use log::{error, info, warn};

use crate::{
    Cli,
    config::{Cleanup, Configuration, Organizer},
};

const O_LOOP_INTERVAL: Duration = Duration::from_secs(5);
const C_LOOP_INTERVAL: Duration = Duration::from_mins(5);
const CONFIG_LOOP_INTERVAL: Duration = Duration::from_secs(5);

pub(crate) fn run(cli: Cli) -> anyhow::Result<()> {
    let config_path = cli.config.clone();
    let mut is_daemon = false;
    let configuration: Arc<RwLock<Configuration>> = match cli.config {
        Some(file_path) => {
            let config = Configuration::from_config_path(&file_path)?;
            is_daemon = config.daemon;
            Arc::new(RwLock::new(config))
        }
        None => Arc::new(RwLock::new(Configuration::from_cli(cli))),
    };

    let organizer = {
        let o_configuration = Arc::clone(&configuration);

        thread::spawn(move || run_organizer(&o_configuration))
    };

    let cleanup = {
        let c_configuration = Arc::clone(&configuration);

        thread::spawn(move || run_cleanup(&c_configuration))
    };

    // Read config file
    if let Some(path) = config_path
        && is_daemon
    {
        thread::spawn(move || {
            let mut last_modification = modification_time(&path);
            loop {
                let new_modification = modification_time(&path);

                if new_modification.is_some() && last_modification != new_modification {
                    last_modification = new_modification;
                    match Configuration::from_config_path(&path) {
                        Ok(config) => {
                            *configuration
                                .write()
                                .unwrap_or_else(PoisonError::into_inner) = config;
                            info!("Configuration applied");
                        }
                        Err(error) => {
                            warn!(
                                "Couldn't apply new configuration. Make sure it is well written: {error}"
                            );
                        }
                    }
                }
                sleep(CONFIG_LOOP_INTERVAL);
            }
        });
    }

    organizer.join().expect("organized crashed");
    cleanup.join().expect("cleanup crashed");
    Ok(())
}

fn modification_time(path: &Path) -> Option<SystemTime> {
    path.metadata().and_then(|m| m.modified()).ok()
}

fn run_organizer(configuration: &Arc<RwLock<Configuration>>) {
    let config = configuration
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();

    if !config.daemon {
        if let Some(organizer) = config.organizer.as_ref() {
            execute_organizer(organizer);
        }
        return;
    }

    loop {
        let config = configuration
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();

        if let Some(organizer) = config.organizer.as_ref() {
            execute_organizer(organizer);
        }
        sleep(O_LOOP_INTERVAL);
    }
}

fn execute_organizer(organizer: &Organizer) {
    let inbox_path = if let Some(inbox) = organizer.inbox.clone() {
        inbox
    } else if let Some(dir) = download_dir() {
        dir
    } else {
        warn!("Default path not found (default: Downloads folder)");
        return;
    };

    if !inbox_path.is_dir() {
        error!("Inbox path does not exist nor is a directory");
        return;
    }

    let delay = Duration::new(organizer.delay, 0);

    let mut ignore_extension: Option<Vec<String>> = None;
    let mut ignore_directories: Option<bool> = None;

    if let Some(ignore) = &organizer.ignore {
        ignore_directories = ignore.directories;
        ignore_extension = ignore.extension.clone();
    }

    match saving_service(
        &inbox_path,
        &delay,
        organizer.notify,
        &ignore_extension,
        &ignore_directories,
    ) {
        Ok(report) => {
            info!(
                "Organized: {} saved, {} skipped, {} failed",
                report.saved,
                report.skipped,
                report.failed.len()
            );
            for failure in &report.failed {
                error!(
                    "failure in: {}, error: {}",
                    failure.path.display(),
                    failure.error
                );
            }
        }
        Err(e) => error!("organizer fatal error: {e}"),
    }
}

fn run_cleanup(configuration: &Arc<RwLock<Configuration>>) {
    let config = configuration
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();

    if !config.daemon {
        if let Some(cleanup) = config.cleanup.as_ref() {
            execute_cleanup(cleanup);
        }
        return;
    }

    loop {
        let config = configuration
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();

        if let Some(cleanup) = config.cleanup.as_ref() {
            execute_cleanup(cleanup);
        }
        sleep(C_LOOP_INTERVAL);
    }
}

fn execute_cleanup(cleanup: &Cleanup) {
    let mut paths = cleanup.paths.clone();
    if paths.is_empty() {
        if let Some(got) = document_dir() {
            paths.push(got);
        }
        if let Some(got) = audio_dir() {
            paths.push(got);
        }
        if let Some(got) = video_dir() {
            paths.push(got);
        }
        if let Some(got) = picture_dir() {
            paths.push(got);
        }
    }
    if paths.is_empty() {
        error!("Paths empty, couldn't get any default path for cleanup service");
        return;
    }
    let paths = paths.iter().map(PathBuf::as_path).collect();
    let span = Duration::from_hours(24 * cleanup.span);
    let grace = Duration::from_hours(24 * cleanup.grace);

    let mut ignore_extension: Option<Vec<String>> = None;
    let mut ignore_directories: Option<bool> = None;

    if let Some(ignore) = &cleanup.ignore {
        ignore_directories = ignore.directories;
        ignore_extension = ignore.extension.clone();
    }

    match cleanup_service(
        &paths,
        &span,
        &grace,
        cleanup.allow_deletion,
        cleanup.notify,
        &ignore_extension,
        &ignore_directories,
    ) {
        Ok(report) => {
            info!(
                "Cleaned: {} cleaned, {} deleted, {} skipped, {} failed",
                report.cleaned,
                report.deleted,
                report.skipped,
                report.failed.len()
            );
            for failure in &report.failed {
                error!(
                    "failure in: {}, error: {}",
                    failure.path.display(),
                    failure.error
                );
            }
        }
        Err(e) => error!("cleanup fatal error: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::time::Duration;

    use clap::Parser;

    use super::{C_LOOP_INTERVAL, Cli, O_LOOP_INTERVAL};
    use crate::config::Configuration;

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
