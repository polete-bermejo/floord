use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::Ok;
use serde::{Deserialize, Serialize};

use crate::Cli;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Configuration {
    pub organizer: Option<Organizer>,
    pub cleanup: Option<Cleanup>,
    pub daemon: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Organizer {
    pub inbox: Option<PathBuf>,
    pub delay: u64,
    pub notify: bool,
    pub ignore: Option<Ignore>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Ignore {
    pub extension: Option<Vec<String>>,
    pub directories: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Cleanup {
    pub paths: Vec<PathBuf>,
    pub span: u64,
    pub grace: u64,
    pub notify: bool,
    pub allow_deletion: bool,
    pub ignore: Option<Ignore>,
}

impl Configuration {
    pub fn from_config_path(config_path: &Path) -> anyhow::Result<Self> {
        let content = fs::read(config_path)?;
        let config: Configuration = toml::from_slice(&content)?;
        Ok(config)
    }

    pub fn from_cli(cli: Cli) -> Self {
        Configuration {
            organizer: if cli.organizer {
                Some(Organizer {
                    inbox: cli.inbox,
                    delay: cli.delay,
                    notify: cli.notify,
                    ignore: None,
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
                    ignore: None,
                })
            } else {
                None
            },
            daemon: cli.daemon,
        }
    }
}
