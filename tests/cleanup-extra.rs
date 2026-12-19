use std::fs::{File, create_dir, create_dir_all, read_to_string, write};
use std::time::Duration;

use floord::{
    SECURE, SOON_DELETED,
    services::{cleanup_service, reports::Report},
};
use tempfile::tempdir_in;

const FILE: &str = "FILE";
const DIR: &str = "DIR";

// ------------------------------------------------------------------------------------------------
//      Cleanup service behavior
// ------------------------------------------------------------------------------------------------

#[test]
fn empty_path_list_returns_empty_report() {
    let report = cleanup_service(
        &vec![],
        &Duration::ZERO,
        &Duration::ZERO,
        true,
        false,
        &None,
        &None,
    )
    .unwrap();

    assert_eq!(report, Report::default());
}

#[test]
fn nonexistent_path_returns_error() {
    let tmp = tempdir_in(".").unwrap();
    let missing = tmp.path().join("missing");

    let result = cleanup_service(
        &vec![missing.as_path()],
        &Duration::ZERO,
        &Duration::ZERO,
        false,
        false,
        &None,
        &None,
    );

    assert!(result.is_err());
}

#[test]
fn file_path_returns_error() {
    let tmp = tempdir_in(".").unwrap();
    let file = tmp.path().join(FILE);
    File::create(&file).unwrap();

    let result = cleanup_service(
        &vec![file.as_path()],
        &Duration::ZERO,
        &Duration::ZERO,
        false,
        false,
        &None,
        &None,
    );

    assert!(result.is_err());
}

#[test]
fn cleans_multiple_paths_in_a_single_run() {
    let tmp = tempdir_in(".").unwrap();
    let first = tmp.path().join("first");
    let second = tmp.path().join("second");
    create_dir_all(first.join(DIR)).unwrap();
    create_dir_all(second.join(DIR)).unwrap();

    let report = cleanup_service(
        &vec![first.as_path(), second.as_path()],
        &Duration::ZERO,
        &Duration::ZERO,
        false,
        false,
        &None,
        &None,
    )
    .unwrap();

    assert_eq!(
        report,
        Report {
            cleaned: 2,
            ..Report::default()
        }
    );
    assert!(first.join(SOON_DELETED).join(DIR).exists());
    assert!(second.join(SOON_DELETED).join(DIR).exists());
}

#[test]
fn secure_folder_and_its_contents_are_ignored() {
    let tmp = tempdir_in(".").unwrap();
    let root = tmp.path();
    let secure = root.join(SECURE);
    create_dir_all(secure.join(DIR)).unwrap();
    create_dir(root.join(DIR)).unwrap();

    let report = cleanup_service(
        &vec![root],
        &Duration::ZERO,
        &Duration::ZERO,
        false,
        false,
        &None,
        &None,
    )
    .unwrap();

    assert_eq!(report.cleaned, 1);
    assert_eq!(report.skipped, 1);
    assert!(secure.join(DIR).exists());
    assert!(root.join(SOON_DELETED).join(DIR).exists());
}

#[test]
fn soon_deleted_folder_is_skipped_without_deletion() {
    let tmp = tempdir_in(".").unwrap();
    let root = tmp.path();
    let nested = root.join(SOON_DELETED).join(DIR);
    create_dir_all(&nested).unwrap();

    let report = cleanup_service(
        &vec![root],
        &Duration::ZERO,
        &Duration::ZERO,
        false,
        false,
        &None,
        &None,
    )
    .unwrap();

    assert_eq!(report.skipped, 1);
    assert!(nested.exists());
}

#[test]
fn cleans_every_entry_in_the_folder() {
    let tmp = tempdir_in(".").unwrap();
    let root = tmp.path();
    for name in ["a", "b", "c"] {
        create_dir(root.join(name)).unwrap();
    }

    let report = cleanup_service(
        &vec![root],
        &Duration::ZERO,
        &Duration::ZERO,
        false,
        false,
        &None,
        &None,
    )
    .unwrap();

    assert_eq!(
        report,
        Report {
            cleaned: 3,
            ..Report::default()
        }
    );
    for name in ["a", "b", "c"] {
        assert!(root.join(SOON_DELETED).join(name).exists());
    }
}

#[test]
fn moves_nested_directory_tree_into_soon_deleted() {
    let tmp = tempdir_in(".").unwrap();
    let root = tmp.path();
    let inner = root.join("nested").join("inner");
    create_dir_all(&inner).unwrap();
    write(inner.join(FILE), "content").unwrap();

    let report = cleanup_service(
        &vec![root],
        &Duration::ZERO,
        &Duration::ZERO,
        false,
        false,
        &None,
        &None,
    )
    .unwrap();

    assert_eq!(report.cleaned, 1);
    let moved = root
        .join(SOON_DELETED)
        .join("nested")
        .join("inner")
        .join(FILE);
    assert!(moved.exists());
    assert_eq!(read_to_string(moved).unwrap(), "content");
}

#[test]
fn cleanup_preserves_file_contents() {
    let tmp = tempdir_in(".").unwrap();
    let root = tmp.path();
    write(root.join(FILE), "hello").unwrap();

    cleanup_service(
        &vec![root],
        &Duration::ZERO,
        &Duration::ZERO,
        false,
        false,
        &None,
        &None,
    )
    .unwrap();

    let moved = root.join(SOON_DELETED).join(FILE);
    assert_eq!(read_to_string(moved).unwrap(), "hello");
}

// ------------------------------------------------------------------------------------------------
//      Cleanup name collisions
// ------------------------------------------------------------------------------------------------

#[test]
fn file_name_collisions_get_numbered_with_extension() {
    let tmp = tempdir_in(".").unwrap();
    let root = tmp.path();
    let source = root.join("report.txt");

    write(&source, "one").unwrap();
    cleanup_service(
        &vec![root],
        &Duration::ZERO,
        &Duration::ZERO,
        false,
        false,
        &None,
        &None,
    )
    .unwrap();

    write(&source, "two").unwrap();
    cleanup_service(
        &vec![root],
        &Duration::ZERO,
        &Duration::ZERO,
        false,
        false,
        &None,
        &None,
    )
    .unwrap();

    let soon_deleted = root.join(SOON_DELETED);
    assert_eq!(
        read_to_string(soon_deleted.join("report.txt")).unwrap(),
        "one"
    );
    assert_eq!(
        read_to_string(soon_deleted.join("report (1).txt")).unwrap(),
        "two"
    );
}

#[test]
fn collisions_with_numbered_file_names_continue_the_sequence() {
    let tmp = tempdir_in(".").unwrap();
    let root = tmp.path();
    let source = root.join("report(2).txt");

    write(&source, "one").unwrap();
    cleanup_service(
        &vec![root],
        &Duration::ZERO,
        &Duration::ZERO,
        false,
        false,
        &None,
        &None,
    )
    .unwrap();

    write(&source, "two").unwrap();
    cleanup_service(
        &vec![root],
        &Duration::ZERO,
        &Duration::ZERO,
        false,
        false,
        &None,
        &None,
    )
    .unwrap();

    let soon_deleted = root.join(SOON_DELETED);
    assert!(soon_deleted.join("report(2).txt").exists());
    assert!(soon_deleted.join("report (3).txt").exists());
}

// ------------------------------------------------------------------------------------------------
//      Deletion service behavior
// ------------------------------------------------------------------------------------------------

#[test]
fn deletion_disabled_keeps_soon_deleted_files() {
    let tmp = tempdir_in(".").unwrap();
    let root = tmp.path();
    create_dir_all(root.join(SOON_DELETED)).unwrap();
    let probe = root.join(SOON_DELETED).join(FILE);
    write(&probe, "data").unwrap();

    let report = cleanup_service(
        &vec![root],
        &Duration::ZERO,
        &Duration::ZERO,
        false,
        false,
        &None,
        &None,
    )
    .unwrap();

    assert_eq!(report.skipped, 1);
    assert_eq!(report.deleted, 0);
    assert!(probe.exists());
}

#[test]
fn deletion_enabled_removes_soon_deleted_files() {
    let tmp = tempdir_in(".").unwrap();
    let root = tmp.path();
    create_dir_all(root.join(SOON_DELETED)).unwrap();
    let probe = root.join(SOON_DELETED).join(FILE);
    write(&probe, "data").unwrap();

    let report = cleanup_service(
        &vec![root],
        &Duration::ZERO,
        &Duration::ZERO,
        true,
        false,
        &None,
        &None,
    )
    .unwrap();

    assert_eq!(report.skipped, 1);
    assert_eq!(report.deleted, 1);
    assert!(!probe.exists());
    assert!(!root.join(SOON_DELETED).exists());
}

#[test]
fn deletion_removes_directory_trees() {
    let tmp = tempdir_in(".").unwrap();
    let root = tmp.path();
    let nested = root.join(SOON_DELETED).join("nested");
    create_dir_all(nested.join("inner")).unwrap();
    write(nested.join("inner").join(FILE), "data").unwrap();

    let report = cleanup_service(
        &vec![root],
        &Duration::ZERO,
        &Duration::ZERO,
        true,
        false,
        &None,
        &None,
    )
    .unwrap();

    assert_eq!(report.skipped, 1);
    assert_eq!(report.deleted, 1);
    assert!(!nested.exists());
    assert!(!root.join(SOON_DELETED).exists());
}

#[test]
fn deletion_works_across_multiple_paths() {
    let tmp = tempdir_in(".").unwrap();
    let first = tmp.path().join("first");
    let second = tmp.path().join("second");
    create_dir_all(first.join(SOON_DELETED)).unwrap();
    create_dir_all(second.join(SOON_DELETED)).unwrap();
    let first_probe = first.join(SOON_DELETED).join(FILE);
    let second_probe = second.join(SOON_DELETED).join(FILE);
    write(&first_probe, "one").unwrap();
    write(&second_probe, "two").unwrap();

    let report = cleanup_service(
        &vec![first.as_path(), second.as_path()],
        &Duration::ZERO,
        &Duration::ZERO,
        true,
        false,
        &None,
        &None,
    )
    .unwrap();

    assert_eq!(report.skipped, 2);
    assert_eq!(report.deleted, 2);
    assert!(!first_probe.exists());
    assert!(!second_probe.exists());
}

#[test]
fn deletion_is_skipped_when_soon_deleted_is_absent() {
    let tmp = tempdir_in(".").unwrap();
    let root = tmp.path();

    let report = cleanup_service(
        &vec![root],
        &Duration::ZERO,
        &Duration::ZERO,
        true,
        false,
        &None,
        &None,
    )
    .unwrap();

    assert_eq!(report.skipped, 1);
    assert_eq!(report.deleted, 0);
    assert!(!root.join(SOON_DELETED).exists());
}
