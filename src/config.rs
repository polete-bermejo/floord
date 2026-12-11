use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::Ok;
use serde::{Deserialize, Serialize};

use crate::Args;

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Configuration {
    pub(crate) organizer: Option<Organizer>,
    pub(crate) cleanup: Option<Cleanup>,
    pub(crate) daemon: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Organizer {
    pub(crate) inbox: Option<PathBuf>,
    pub(crate) delay: u64,
    pub(crate) notify: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Cleanup {
    pub(crate) paths: Vec<PathBuf>,
    pub(crate) span: u64,
    pub(crate) grace: u64,
    pub(crate) notify: bool,
    pub(crate) allow_deletion: bool,
}

impl Configuration {
    pub(crate) fn from_config_path(config_path: &Path) -> anyhow::Result<Self> {
        let content = fs::read(config_path)?;
        let config: Configuration = toml::from_slice(&content)?;
        Ok(config)
    }

    pub(crate) fn from_cli(cli: Args) -> Self {
        Configuration {
            organizer: if cli.organizer {
                Some(Organizer {
                    inbox: cli.inbox,
                    delay: cli.delay,
                    notify: cli.notify,
                })
            } else {
                None
            },
            cleanup: if cli.cleanup {
                Some(Cleanup {
                    paths: cli.paths,
                    span: cli.span,
                    grace: cli.grace,
                    notify: cli.notify,
                    allow_deletion: cli.allow_deletion,
                })
            } else {
                None
            },
            daemon: cli.daemon,
        }
    }
}
