use std::{collections::HashSet, hash::Hash, path::PathBuf};

use thiserror::Error;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub saved: usize,
    pub cleaned: usize,
    pub deleted: usize,
    pub skipped: usize,
    pub failed: HashSet<Failure>,
}

#[derive(Debug)]
pub struct Failure {
    pub path: PathBuf,
    pub error: anyhow::Error,
}

#[derive(Clone, Copy)]
pub enum Outcome {
    Saved,
    Cleaned,
    Deleted,
    Skipped,
}

#[derive(Error, Debug)]
pub enum FloordError {
    #[error("Couldn't get file name: {0}")]
    FileNameNotFound(PathBuf),

    #[error("Couldn't get last modification time: {0}")]
    ModificationTimeNotFound(PathBuf),

    #[error("Couldn't remove: {0}")]
    RemoveFailure(PathBuf),
}

impl PartialEq for Failure {
    fn eq(&self, other: &Self) -> bool {
        self.path == other.path
    }
}
impl Eq for Failure {}
impl Hash for Failure {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.path.hash(state);
    }
}

impl Report {
    pub(crate) fn record(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::Saved => self.saved += 1,
            Outcome::Cleaned => self.cleaned += 1,
            Outcome::Deleted => self.deleted += 1,
            Outcome::Skipped => self.skipped += 1,
        }
    }

    pub(crate) fn fail(&mut self, path: PathBuf, error: anyhow::Error) {
        self.failed.insert(Failure { path, error });
    }

    //pub(crate) fn add(&mut self, report: Report) {
    //    self.saved += report.saved;
    //    self.cleaned += report.cleaned;
    //    self.deleted += report.deleted;
    //    self.skipped += report.skipped;
    //    for fail in report.failed {
    //        self.failed.insert(fail);
    //    }
    //}
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::path::PathBuf;

    use super::{Failure, FloordError, Outcome, Report};

    fn path(name: &str) -> PathBuf {
        PathBuf::from(name)
    }

    #[test]
    fn default_report_has_zero_counters() {
        let report = Report::default();

        assert_eq!(report.saved, 0);
        assert_eq!(report.cleaned, 0);
        assert_eq!(report.deleted, 0);
        assert_eq!(report.skipped, 0);
        assert!(report.failed.is_empty());
    }

    #[test]
    fn record_updates_only_the_matching_counter() {
        let mut report = Report::default();

        report.record(Outcome::Saved);
        report.record(Outcome::Saved);
        report.record(Outcome::Cleaned);
        report.record(Outcome::Deleted);
        report.record(Outcome::Deleted);
        report.record(Outcome::Deleted);
        report.record(Outcome::Skipped);

        assert_eq!(report.saved, 2);
        assert_eq!(report.cleaned, 1);
        assert_eq!(report.deleted, 3);
        assert_eq!(report.skipped, 1);
        assert!(report.failed.is_empty());
    }

    #[test]
    fn fail_keeps_one_failure_per_path() {
        let mut report = Report::default();

        report.fail(path("a"), anyhow::anyhow!("first"));
        report.fail(path("a"), anyhow::anyhow!("second"));
        report.fail(path("b"), anyhow::anyhow!("third"));

        assert_eq!(report.failed.len(), 2);
        assert!(
            report
                .failed
                .iter()
                .any(|failure| failure.path == path("a"))
        );
        assert!(
            report
                .failed
                .iter()
                .any(|failure| failure.path == path("b"))
        );
    }

    #[test]
    fn failures_compare_only_by_path() {
        let first = Failure {
            path: path("a"),
            error: anyhow::anyhow!("first"),
        };
        let same_path = Failure {
            path: path("a"),
            error: anyhow::anyhow!("second"),
        };
        let other_path = Failure {
            path: path("b"),
            error: anyhow::anyhow!("first"),
        };

        assert_eq!(first, same_path);
        assert_ne!(first, other_path);
    }

    #[test]
    fn failures_hash_only_by_path() {
        let mut failures = HashSet::new();
        failures.insert(Failure {
            path: path("a"),
            error: anyhow::anyhow!("first"),
        });
        failures.insert(Failure {
            path: path("a"),
            error: anyhow::anyhow!("second"),
        });
        failures.insert(Failure {
            path: path("b"),
            error: anyhow::anyhow!("third"),
        });

        assert_eq!(failures.len(), 2);
    }

    #[test]
    fn floord_errors_have_descriptive_messages() {
        assert_eq!(
            FloordError::FileNameNotFound(path("a")).to_string(),
            "Couldn't get file name: a"
        );
        assert_eq!(
            FloordError::ModificationTimeNotFound(path("b")).to_string(),
            "Couldn't get last modification time: b"
        );
        assert_eq!(
            FloordError::RemoveFailure(path("c")).to_string(),
            "Couldn't remove: c"
        );
    }
}
