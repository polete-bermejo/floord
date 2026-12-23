use std::{
    ops::Deref,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError, RwLock},
    thread::{self, sleep},
    time::{Duration, SystemTime},
};

use dirs::{audio_dir, document_dir, download_dir, picture_dir, video_dir};
use floord::core::{cleanup_service, saving_service};
use log::{error, info, warn};

use crate::{
    Cli,
    config::{Cleanup, Configuration, Organizer},
};

pub const O_LOOP_INTERVAL: Duration = Duration::from_secs(5);
pub const C_LOOP_INTERVAL: Duration = Duration::from_mins(5);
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
            log_info(format!(
                "Organized: {} saved, {} skipped, {} failed",
                report.saved,
                report.skipped,
                report.failed.len()
            ));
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
            log_info(format!(
                "Cleaned: {} cleaned, {} deleted, {} skipped, {} failed",
                report.cleaned,
                report.deleted,
                report.skipped,
                report.failed.len()
            ));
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

static LAST_LOG: Mutex<Option<String>> = Mutex::new(None);

fn log_info(content: String) {
    if let Ok(mut last) = LAST_LOG.lock() {
        if let Some(last_content) = last.deref()
            && content != *last_content
        {
            info!("{}", content);
        };

        *last = Some(content.to_string())
    };
}
