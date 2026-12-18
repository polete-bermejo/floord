use crate::services::cleanups::{cleanup_phase, deletion_phase, remove_empty_soon_deleted};
use crate::services::reports::Report;
use anyhow::Result;
use std::ffi::OsString;
use std::ops::Add;
use std::path::Path;
use std::str::FromStr;
use std::time::Duration;

#[allow(clippy::too_many_arguments)]
pub fn service(
    paths: &Vec<&Path>,
    duration_old: &Duration,
    duration_grace: &Duration,
    allow_deletion: bool,
    notify: bool,
    report: &mut Report,
    ignore_directories: bool,
    ignore_extension: Vec<String>,
) -> Result<()> {
    let limit = duration_old.add(*duration_grace);

    let ignore_extension: Vec<OsString> = ignore_extension
        .iter()
        .flat_map(|i| OsString::from_str(&i.to_lowercase()))
        .collect();

    for folder in paths {
        cleanup_phase(
            folder,
            duration_old,
            notify,
            report,
            ignore_directories,
            &ignore_extension,
        )?;

        if allow_deletion {
            deletion_phase(folder, &limit, report)?;
        }
        remove_empty_soon_deleted(folder);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs::{File, create_dir_all, write};
    use std::time::Duration;

    use super::service;
    use crate::SOON_DELETED;
    use crate::services::reports::Report;
    use tempfile::tempdir;

    #[test]
    fn empty_path_list_keeps_the_report_untouched() {
        let mut report = Report {
            saved: 2,
            ..Report::default()
        };

        service(
            &vec![],
            &Duration::ZERO,
            &Duration::ZERO,
            true,
            false,
            &mut report,
            false,
            vec![],
        )
        .unwrap();

        assert_eq!(report.saved, 2);
        assert_eq!(report.cleaned, 0);
        assert_eq!(report.skipped, 0);
    }

    #[test]
    fn processes_every_given_folder() {
        let dir = tempdir().unwrap();
        let first = dir.path().join("first");
        let second = dir.path().join("second");
        create_dir_all(first.join("old")).unwrap();
        create_dir_all(second.join("old")).unwrap();
        let mut report = Report::default();

        service(
            &vec![first.as_path(), second.as_path()],
            &Duration::ZERO,
            &Duration::ZERO,
            false,
            false,
            &mut report,
            false,
            vec![],
        )
        .unwrap();

        assert_eq!(report.cleaned, 2);
        assert!(first.join(SOON_DELETED).join("old").exists());
        assert!(second.join(SOON_DELETED).join("old").exists());
    }

    #[test]
    fn propagates_errors_from_unreadable_folders() {
        let dir = tempdir().unwrap();
        let missing = dir.path().join("missing");
        let mut report = Report::default();

        let result = service(
            &vec![missing.as_path()],
            &Duration::ZERO,
            &Duration::ZERO,
            false,
            false,
            &mut report,
            false,
            vec![],
        );

        assert!(result.is_err());
    }

    #[test]
    fn deletion_disabled_keeps_soon_deleted_entries() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let soon_deleted = root.join(SOON_DELETED);
        create_dir_all(&soon_deleted).unwrap();
        write(soon_deleted.join("old"), "data").unwrap();
        let mut report = Report::default();

        service(
            &vec![root],
            &Duration::ZERO,
            &Duration::ZERO,
            false,
            false,
            &mut report,
            false,
            vec![],
        )
        .unwrap();

        assert_eq!(report.skipped, 1);
        assert_eq!(report.deleted, 0);
        assert!(soon_deleted.join("old").exists());
    }

    #[test]
    fn deletion_enabled_removes_soon_deleted_entries() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        let soon_deleted = root.join(SOON_DELETED);
        create_dir_all(&soon_deleted).unwrap();
        write(soon_deleted.join("old"), "data").unwrap();
        let mut report = Report::default();

        service(
            &vec![root],
            &Duration::ZERO,
            &Duration::ZERO,
            true,
            false,
            &mut report,
            false,
            vec![],
        )
        .unwrap();

        assert_eq!(report.skipped, 1);
        assert_eq!(report.deleted, 1);
        assert!(!soon_deleted.exists());
    }

    #[test]
    fn correct_ignore_extensions() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        File::create(root.join("output.ext")).unwrap();
        let mut report = Report::default();

        service(
            &vec![root],
            &Duration::ZERO,
            &Duration::ZERO,
            false,
            false,
            &mut report,
            false,
            vec![String::from("ext")],
        )
        .unwrap();

        assert_eq!(report.skipped, 1);
        assert_eq!(report.cleaned, 0);
        assert_eq!(report.deleted, 0);

        let mut report = Report::default();

        service(
            &vec![root],
            &Duration::ZERO,
            &Duration::ZERO,
            false,
            false,
            &mut report,
            false,
            vec![],
        )
        .unwrap();

        assert_eq!(report.skipped, 0, "Report: {report:?}");
        assert_eq!(report.cleaned, 1, "Report: {report:?}");
        assert_eq!(report.deleted, 0, "Report: {report:?}");
    }

    #[test]
    fn correct_ignore_directories() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        create_dir_all(root.join("directory")).unwrap();
        let mut report = Report::default();

        service(
            &vec![root],
            &Duration::ZERO,
            &Duration::ZERO,
            false,
            false,
            &mut report,
            true,
            vec![],
        )
        .unwrap();

        assert_eq!(report.skipped, 1, "Report: {report:?}");
        assert_eq!(report.cleaned, 0, "Report: {report:?}");
        assert_eq!(report.deleted, 0, "Report: {report:?}");

        let mut report = Report::default();

        service(
            &vec![root],
            &Duration::ZERO,
            &Duration::ZERO,
            false,
            false,
            &mut report,
            false,
            vec![],
        )
        .unwrap();

        assert_eq!(report.skipped, 0, "Report: {report:?}");
        assert_eq!(report.cleaned, 1, "Report: {report:?}");
        assert_eq!(report.deleted, 0, "Report: {report:?}");
    }
}
