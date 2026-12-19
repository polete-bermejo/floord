use crate::UNKNOWN;
use crate::services::reports::{Outcome, Report};
use crate::services::savings::save;
use anyhow::Result;
use std::ffi::OsString;
use std::fs::{DirEntry, remove_dir};
use std::path::Path;
use std::str::FromStr;
use std::time::{Duration, SystemTime};

/// Initialize the service
pub fn service(
    inbox_dir: &Path,
    seconds: &Duration,
    notify: bool,
    report: &mut Report,
    ignore_directories: bool,
    ignore_extension: Vec<String>,
) -> Result<()> {
    let read_dir = inbox_dir.read_dir()?;

    let ignore_extension: Vec<OsString> = ignore_extension
        .iter()
        .flat_map(|i| OsString::from_str(&i.to_lowercase()))
        .collect();

    for entry in read_dir {
        let Ok(dir_entry) = entry else { continue };
        if dir_entry.path().is_dir() && ignore_directories {
            report.record(Outcome::Skipped);
            continue;
        }
        if dir_entry
            .path()
            .extension()
            .is_some_and(|i| ignore_extension.contains(&i.to_ascii_lowercase()))
        {
            report.record(Outcome::Skipped);
            continue;
        }
        match manage_entry(&dir_entry, inbox_dir, seconds, notify) {
            Ok(a) => report.record(a),
            Err(e) => report.fail(dir_entry.path(), e),
        }
    }

    remove_empty_unknown(inbox_dir);
    Ok(())
}

/// Removes the Unknown folder if it is empty.
///
/// `remove_dir` only succeeds on an empty directory, so a folder that still
/// holds files is never touched and there is no check-then-remove race.
fn remove_empty_unknown(inbox_dir: &Path) {
    let _ = remove_dir(inbox_dir.join(UNKNOWN));
}

/// Filters and manages the file-entry in the folder
fn manage_entry(
    dir_entry: &DirEntry,
    inbox_dir: &Path,
    delay_in_seconds: &Duration,
    notify: bool,
) -> Result<Outcome> {
    let metadata = dir_entry.metadata()?;
    let current_time = SystemTime::now();

    // We only need modified info
    if metadata
        .modified()
        .ok()
        .and_then(|t| current_time.duration_since(t).ok())
        .is_some_and(|d| d < *delay_in_seconds)
    {
        return Ok(Outcome::Skipped);
    }

    if dir_entry.path() == inbox_dir.join(UNKNOWN) {
        return Ok(Outcome::Skipped);
    }

    save(dir_entry, inbox_dir, notify)?;
    Ok(Outcome::Saved)
}

#[cfg(test)]
mod tests {
    use std::fs::{File, create_dir_all, read_dir, remove_file};

    use super::*;
    use tempfile::tempdir;

    fn single_entry(directory: &Path) -> std::fs::DirEntry {
        read_dir(directory).unwrap().next().unwrap().unwrap()
    }

    #[test]
    fn removes_the_unknown_folder_only_when_empty() {
        let dir = tempdir().unwrap();
        let unknown = dir.path().join(UNKNOWN);
        create_dir_all(&unknown).unwrap();

        remove_empty_unknown(dir.path());

        assert!(!unknown.exists());
    }

    #[test]
    fn keeps_the_unknown_folder_when_it_has_entries() {
        let dir = tempdir().unwrap();
        let unknown = dir.path().join(UNKNOWN);
        create_dir_all(unknown.join("keep")).unwrap();

        remove_empty_unknown(dir.path());

        assert!(unknown.exists());
    }

    #[test]
    fn skips_recent_entries() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("recent.unknownext");
        File::create(&file).unwrap();
        let entry = single_entry(dir.path());

        let outcome = manage_entry(&entry, dir.path(), &Duration::from_secs(3600), false).unwrap();

        assert!(matches!(outcome, Outcome::Skipped));
        assert!(file.exists());
        assert!(!dir.path().join(UNKNOWN).exists());
    }

    #[test]
    fn skips_the_unknown_folder_itself() {
        let dir = tempdir().unwrap();
        let unknown = dir.path().join(UNKNOWN);
        create_dir_all(&unknown).unwrap();
        let entry = single_entry(dir.path());

        let outcome = manage_entry(&entry, dir.path(), &Duration::ZERO, false).unwrap();

        assert!(matches!(outcome, Outcome::Skipped));
        assert!(unknown.exists());
    }

    #[test]
    fn saves_unknown_entries_into_the_unknown_folder() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("sample.unknownext");
        File::create(&file).unwrap();
        let entry = single_entry(dir.path());

        let outcome = manage_entry(&entry, dir.path(), &Duration::ZERO, false).unwrap();

        assert!(matches!(outcome, Outcome::Saved));
        assert!(!file.exists());
        assert!(dir.path().join(UNKNOWN).join("sample.unknownext").exists());
    }

    #[test]
    fn fails_when_metadata_is_unavailable() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("gone");
        File::create(&file).unwrap();
        let entry = single_entry(dir.path());
        remove_file(&file).unwrap();

        assert!(manage_entry(&entry, dir.path(), &Duration::ZERO, false).is_err());
    }

    #[test]
    fn correct_ignore_extensions() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        File::create(root.join("output.ext")).unwrap();
        let mut report = Report::default();

        service(
            root,
            &Duration::ZERO,
            false,
            &mut report,
            false,
            vec![String::from("ext")],
        )
        .unwrap();

        assert_eq!(report.skipped, 1);
        assert_eq!(report.saved, 0);
        assert_eq!(report.deleted, 0);

        let mut report = Report::default();

        service(root, &Duration::ZERO, false, &mut report, false, vec![]).unwrap();

        assert_eq!(report.skipped, 0, "Report: {report:?}");
        assert_eq!(report.saved, 1, "Report: {report:?}");
        assert_eq!(report.deleted, 0, "Report: {report:?}");
    }

    #[test]
    fn correct_ignore_directories() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        create_dir_all(root.join("directory")).unwrap();
        let mut report = Report::default();

        service(root, &Duration::ZERO, false, &mut report, true, vec![]).unwrap();

        assert_eq!(report.skipped, 1, "Report: {report:?}");
        assert_eq!(report.saved, 0, "Report: {report:?}");
        assert_eq!(report.deleted, 0, "Report: {report:?}");

        let mut report = Report::default();

        service(root, &Duration::ZERO, false, &mut report, false, vec![]).unwrap();

        assert_eq!(report.skipped, 0, "Report: {report:?}");
        assert_eq!(report.saved, 1, "Report: {report:?}");
        assert_eq!(report.deleted, 0, "Report: {report:?}");
    }
}
