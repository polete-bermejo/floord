use crate::services::reports::{FloordError, Outcome, Report};
use crate::services::service_utils::Action;
use crate::services::service_utils::{rename_and_notify, rename_destination};
use crate::{SECURE, SOON_DELETED};
use anyhow::{Result, anyhow};
use std::ffi::OsString;
use std::fs::{DirEntry, create_dir_all, remove_dir, remove_dir_all, remove_file};
use std::path::Path;
use std::time::{Duration, SystemTime};

pub fn cleanup_phase(
    folder_path: &Path,
    duration_old: &Duration,
    notify: bool,
    report: &mut Report,
    ignore_directories: bool,
    ignore_extension: &[OsString],
) -> Result<()> {
    for entry in folder_path.read_dir()? {
        let Ok(entry) = entry else {
            report.record(Outcome::Skipped);
            continue;
        };
        let path = entry.path();

        if path.is_dir() && ignore_directories {
            report.record(Outcome::Skipped);
            continue;
        }

        if let Some(extension) = path.extension()
            && ignore_extension.contains(&extension.to_ascii_lowercase())
        {
            report.record(Outcome::Skipped);
            continue;
        }

        match is_non_cleanup_folders(&path) {
            Ok(is) => {
                if is {
                    report.record(Outcome::Skipped);
                    continue;
                }
            }
            Err(error) => {
                report.fail(entry.path(), error);
            }
        }
        match cleanup_entry(folder_path, &path, duration_old, notify) {
            Ok(outcome) => report.record(outcome),
            Err(error) => report.fail(entry.path(), error),
        }
    }

    Ok(())
}

fn cleanup_entry(
    folder_path: &Path,
    path: &Path,
    duration_old: &Duration,
    notify: bool,
) -> Result<Outcome> {
    if must_skip_by_time(path, duration_old)? {
        return Ok(Outcome::Skipped);
    }
    create_dir_all(folder_path.join(SOON_DELETED))?;
    let soon_deleted = folder_path.join(SOON_DELETED);
    let file_name = path
        .file_name()
        .ok_or_else(|| anyhow!(FloordError::FileNameNotFound(path.to_path_buf())))?;
    let new_path = &rename_destination(soon_deleted.join(file_name));
    rename_and_notify(path, new_path, notify, &Action::Cleanup)?;

    Ok(Outcome::Cleaned)
}

fn must_skip_by_time(path: &Path, duration_old: &Duration) -> Result<bool> {
    let metadata = path.metadata()?;
    if metadata
        .accessed()
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|d| d < *duration_old)
    {
        return Ok(true);
    }

    if metadata
        .modified()
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|d| d < *duration_old)
    {
        return Ok(true);
    }
    Ok(false)
}

fn is_non_cleanup_folders(path: &Path) -> Result<bool> {
    let file_name = path
        .file_name()
        .ok_or_else(|| anyhow!(FloordError::FileNameNotFound(path.to_path_buf())))?;

    Ok(file_name == SOON_DELETED || file_name == SECURE)
}

pub fn deletion_phase(folder_path: &Path, limit: &Duration, report: &mut Report) -> Result<()> {
    if let Some(outcome) = soon_delete_not_exists(folder_path) {
        report.record(outcome);
        return Ok(());
    }

    let soon_deleted = folder_path.join(SOON_DELETED);

    let entries = soon_deleted.read_dir()?;
    for entry in entries {
        let Ok(entry) = entry else {
            report.record(Outcome::Skipped);
            continue;
        };
        match deletion_entry(&entry, limit) {
            Ok(outcome) => report.record(outcome),
            Err(error) => report.fail(entry.path(), error),
        }
    }

    Ok(())
}

fn soon_delete_not_exists(folder_path: &Path) -> Option<Outcome> {
    if !folder_path.join(SOON_DELETED).exists() {
        return Some(Outcome::Skipped);
    }
    None
}

fn deletion_entry(entry: &DirEntry, limit: &Duration) -> Result<Outcome> {
    let metadata = entry.metadata()?;

    let accessed = metadata.accessed();
    let modified = metadata.modified();

    if modified.is_err() && accessed.is_err() {
        return Err(anyhow!(FloordError::ModificationTimeNotFound(entry.path())));
    }

    let now = SystemTime::now();

    if let Ok(accessed) = accessed
        && let Some(output) = check_accessed_deletion(accessed, now, limit)
    {
        return Ok(output);
    }

    if let Ok(modified) = modified
        && let Some(output) = check_modified_deletion(modified, now, limit)
    {
        return Ok(output);
    }

    if remove_file(entry.path()).is_ok() || remove_dir_all(entry.path()).is_ok() {
        return Ok(Outcome::Deleted);
    }
    Err(anyhow!(FloordError::RemoveFailure(entry.path())))
}

fn check_accessed_deletion(
    accessed: SystemTime,
    now: SystemTime,
    limit: &Duration,
) -> Option<Outcome> {
    if let Ok(got) = now.duration_since(accessed)
        && got < *limit
    {
        return Some(Outcome::Skipped);
    }
    None
}

fn check_modified_deletion(
    modified: SystemTime,
    now: SystemTime,
    limit: &Duration,
) -> Option<Outcome> {
    if let Ok(got) = now.duration_since(modified)
        && got < *limit
    {
        return Some(Outcome::Skipped);
    }
    None
}

/// Removes the `SoonDeleted` folder if it is empty.
///
/// `remove_dir` only succeeds on an empty directory, so a folder that still
/// holds files is never touched and there is no check-then-remove race.
pub fn remove_empty_soon_deleted(folder_path: &Path) {
    let _ = remove_dir(folder_path.join(SOON_DELETED));
}

#[cfg(test)]
mod tests {
    use std::fs::{File, create_dir_all, read_dir, remove_file};
    use std::path::Path;
    use std::time::{Duration, SystemTime};

    use super::{
        check_accessed_deletion, check_modified_deletion, cleanup_entry, cleanup_phase,
        deletion_entry, is_non_cleanup_folders, must_skip_by_time, remove_empty_soon_deleted,
        soon_delete_not_exists,
    };
    use crate::services::reports::{Outcome, Report};
    use crate::{SECURE, SOON_DELETED};
    use tempfile::tempdir;

    fn single_entry(directory: &Path) -> std::fs::DirEntry {
        read_dir(directory).unwrap().next().unwrap().unwrap()
    }

    #[test]
    fn recognizes_reserved_folders_by_name() {
        assert!(is_non_cleanup_folders(Path::new("folder/SoonDeleted")).unwrap());
        assert!(is_non_cleanup_folders(Path::new("folder/Secure")).unwrap());
        assert!(!is_non_cleanup_folders(Path::new("folder/other")).unwrap());
        assert!(!is_non_cleanup_folders(Path::new("folder/SoonDeleted.txt")).unwrap());
    }

    #[test]
    fn reserved_folder_check_requires_a_file_name() {
        assert!(is_non_cleanup_folders(Path::new("")).is_err());
    }

    #[test]
    fn positive_duration_skips_recent_entries() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("recent");
        File::create(&file).unwrap();

        assert!(must_skip_by_time(&file, &Duration::from_secs(3600)).unwrap());
    }

    #[test]
    fn zero_duration_never_skips_recent_entries() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("recent");
        File::create(&file).unwrap();

        assert!(!must_skip_by_time(&file, &Duration::ZERO).unwrap());
    }

    #[test]
    fn missing_entry_makes_the_time_check_fail() {
        let dir = tempdir().unwrap();
        let missing = dir.path().join("missing");

        assert!(must_skip_by_time(&missing, &Duration::ZERO).is_err());
    }

    #[test]
    fn accessed_within_limit_is_skipped() {
        let now = SystemTime::now();
        let accessed = now - Duration::from_secs(5);

        let outcome = check_accessed_deletion(accessed, now, &Duration::from_secs(10));

        assert!(matches!(outcome, Some(Outcome::Skipped)));
    }

    #[test]
    fn accessed_older_than_limit_is_not_skipped() {
        let now = SystemTime::now();
        let accessed = now - Duration::from_secs(20);

        let outcome = check_accessed_deletion(accessed, now, &Duration::from_secs(10));

        assert!(outcome.is_none());
    }

    #[test]
    fn accessed_in_the_future_is_not_skipped() {
        let now = SystemTime::now();
        let accessed = now + Duration::from_secs(10);

        let outcome = check_accessed_deletion(accessed, now, &Duration::from_secs(10));

        assert!(outcome.is_none());
    }

    #[test]
    fn modified_within_limit_is_skipped() {
        let now = SystemTime::now();
        let modified = now - Duration::from_secs(5);

        let outcome = check_modified_deletion(modified, now, &Duration::from_secs(10));

        assert!(matches!(outcome, Some(Outcome::Skipped)));
    }

    #[test]
    fn modified_older_than_limit_is_not_skipped() {
        let now = SystemTime::now();
        let modified = now - Duration::from_secs(20);

        let outcome = check_modified_deletion(modified, now, &Duration::from_secs(10));

        assert!(outcome.is_none());
    }

    #[test]
    fn modified_in_the_future_is_not_skipped() {
        let now = SystemTime::now();
        let modified = now + Duration::from_secs(10);

        let outcome = check_modified_deletion(modified, now, &Duration::from_secs(10));

        assert!(outcome.is_none());
    }

    #[test]
    fn missing_soon_deleted_reports_a_skip() {
        let dir = tempdir().unwrap();

        let outcome = soon_delete_not_exists(dir.path());

        assert!(matches!(outcome, Some(Outcome::Skipped)));
    }

    #[test]
    fn existing_soon_deleted_does_not_report_a_skip() {
        let dir = tempdir().unwrap();
        create_dir_all(dir.path().join(SOON_DELETED)).unwrap();

        assert!(soon_delete_not_exists(dir.path()).is_none());
    }

    #[test]
    fn removes_soon_deleted_only_when_empty() {
        let dir = tempdir().unwrap();
        let soon_deleted = dir.path().join(SOON_DELETED);
        create_dir_all(&soon_deleted).unwrap();

        remove_empty_soon_deleted(dir.path());

        assert!(!soon_deleted.exists());
    }

    #[test]
    fn keeps_soon_deleted_when_it_has_entries() {
        let dir = tempdir().unwrap();
        let soon_deleted = dir.path().join(SOON_DELETED);
        create_dir_all(soon_deleted.join("keep")).unwrap();

        remove_empty_soon_deleted(dir.path());

        assert!(soon_deleted.exists());
    }

    #[test]
    fn cleanup_entry_moves_the_entry_into_soon_deleted() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("old.txt");
        File::create(&file).unwrap();

        let outcome = cleanup_entry(dir.path(), &file, &Duration::ZERO, false).unwrap();

        assert!(matches!(outcome, Outcome::Cleaned));
        assert!(!file.exists());
        assert!(dir.path().join(SOON_DELETED).join("old.txt").exists());
    }

    #[test]
    fn cleanup_entry_skips_recent_entries() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("recent.txt");
        File::create(&file).unwrap();

        let outcome = cleanup_entry(dir.path(), &file, &Duration::from_secs(3600), false).unwrap();

        assert!(matches!(outcome, Outcome::Skipped));
        assert!(file.exists());
        assert!(!dir.path().join(SOON_DELETED).exists());
    }

    #[test]
    fn cleanup_entry_numbers_name_collisions() {
        let dir = tempdir().unwrap();
        let soon_deleted = dir.path().join(SOON_DELETED);
        create_dir_all(&soon_deleted).unwrap();
        File::create(soon_deleted.join("old.txt")).unwrap();
        let file = dir.path().join("old.txt");
        File::create(&file).unwrap();

        let outcome = cleanup_entry(dir.path(), &file, &Duration::ZERO, false).unwrap();

        assert!(matches!(outcome, Outcome::Cleaned));
        assert!(soon_deleted.join("old (1).txt").exists());
    }

    #[test]
    fn cleanup_phase_cleans_entries_and_skips_reserved_folders() {
        let dir = tempdir().unwrap();
        let root = dir.path();
        create_dir_all(root.join(SECURE)).unwrap();
        File::create(root.join("old.txt")).unwrap();
        let mut report = Report::default();

        cleanup_phase(root, &Duration::ZERO, false, &mut report, false, &vec![]).unwrap();

        assert_eq!(report.cleaned, 1);
        assert_eq!(report.skipped, 1);
        assert!(root.join(SOON_DELETED).join("old.txt").exists());
        assert!(root.join(SECURE).exists());
    }

    #[test]
    fn deletion_entry_removes_files_past_the_limit() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("old");
        File::create(&file).unwrap();
        let entry = single_entry(dir.path());

        let outcome = deletion_entry(&entry, &Duration::ZERO).unwrap();

        assert!(matches!(outcome, Outcome::Deleted));
        assert!(!file.exists());
    }

    #[test]
    fn deletion_entry_skips_files_within_the_limit() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("recent");
        File::create(&file).unwrap();
        let entry = single_entry(dir.path());

        let outcome = deletion_entry(&entry, &Duration::from_secs(3600)).unwrap();

        assert!(matches!(outcome, Outcome::Skipped));
        assert!(file.exists());
    }

    #[test]
    fn deletion_entry_removes_directory_trees() {
        let dir = tempdir().unwrap();
        let nested = dir.path().join("nested");
        create_dir_all(nested.join("inner")).unwrap();
        File::create(nested.join("inner").join("file")).unwrap();
        let entry = single_entry(dir.path());

        let outcome = deletion_entry(&entry, &Duration::ZERO).unwrap();

        assert!(matches!(outcome, Outcome::Deleted));
        assert!(!nested.exists());
    }

    #[test]
    fn deletion_entry_fails_when_metadata_is_unavailable() {
        let dir = tempdir().unwrap();
        let file = dir.path().join("gone");
        File::create(&file).unwrap();
        let entry = single_entry(dir.path());
        remove_file(&file).unwrap();

        assert!(deletion_entry(&entry, &Duration::ZERO).is_err());
    }
}
