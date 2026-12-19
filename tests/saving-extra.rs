use std::fs::{File, create_dir, create_dir_all, read_to_string, write};
use std::time::Duration;

use floord::UNKNOWN;
use floord::services::reports::Report;
use floord::services::saving_service;
use tempfile::tempdir_in;

const FILE: &str = "FILE";

// ------------------------------------------------------------------------------------------------
//      Inbox errors and empty inbox
// ------------------------------------------------------------------------------------------------

#[test]
fn nonexistent_inbox_returns_error() {
    let tmp = tempdir_in(".").unwrap();
    let missing = tmp.path().join("missing");

    let result = saving_service(&missing, &Duration::ZERO, false, &None, &None);

    assert!(result.is_err());
}

#[test]
fn file_as_inbox_returns_error() {
    let tmp = tempdir_in(".").unwrap();
    let file = tmp.path().join(FILE);
    File::create(&file).unwrap();

    let result = saving_service(&file, &Duration::ZERO, false, &None, &None);

    assert!(result.is_err());
}

#[test]
fn empty_inbox_returns_empty_report() {
    let tmp = tempdir_in(".").unwrap();

    let report = saving_service(tmp.path(), &Duration::ZERO, false, &None, &None).unwrap();

    assert_eq!(report, Report::default());
}

// ------------------------------------------------------------------------------------------------
//      Routing to the Unknown folder
// ------------------------------------------------------------------------------------------------

#[test]
fn extensionless_file_goes_to_unknown() {
    let tmp = tempdir_in(".").unwrap();
    let root = tmp.path();
    write(root.join(FILE), "data").unwrap();

    let report = saving_service(root, &Duration::ZERO, false, &None, &None).unwrap();

    assert_eq!(report.saved, 1);
    assert!(!root.join(FILE).exists());
    let moved = root.join(UNKNOWN).join(FILE);
    assert_eq!(read_to_string(moved).unwrap(), "data");
}

#[test]
fn hidden_file_goes_to_unknown() {
    let tmp = tempdir_in(".").unwrap();
    let root = tmp.path();
    write(root.join(".hidden"), "data").unwrap();

    let report = saving_service(root, &Duration::ZERO, false, &None, &None).unwrap();

    assert_eq!(report.saved, 1);
    assert!(!root.join(".hidden").exists());
    assert!(root.join(UNKNOWN).join(".hidden").exists());
}

#[test]
fn unknown_extension_goes_to_unknown() {
    let tmp = tempdir_in(".").unwrap();
    let root = tmp.path();
    write(root.join("sample.unknownext"), "data").unwrap();

    let report = saving_service(root, &Duration::ZERO, false, &None, &None).unwrap();

    assert_eq!(report.saved, 1);
    assert!(root.join(UNKNOWN).join("sample.unknownext").exists());
}

#[test]
fn uppercase_unknown_extension_goes_to_unknown() {
    let tmp = tempdir_in(".").unwrap();
    let root = tmp.path();
    write(root.join("sample.UNKNOWNEXT"), "data").unwrap();

    let report = saving_service(root, &Duration::ZERO, false, &None, &None).unwrap();

    assert_eq!(report.saved, 1);
    assert!(root.join(UNKNOWN).join("sample.UNKNOWNEXT").exists());
}

#[test]
fn recent_unknown_file_is_skipped() {
    let tmp = tempdir_in(".").unwrap();
    let root = tmp.path();
    write(root.join("sample.unknownext"), "data").unwrap();

    let report = saving_service(root, &Duration::from_secs(3600), false, &None, &None).unwrap();

    assert_eq!(
        report,
        Report {
            skipped: 1,
            ..Report::default()
        }
    );
    assert!(root.join("sample.unknownext").exists());
    assert!(!root.join(UNKNOWN).exists());
}

// ------------------------------------------------------------------------------------------------
//      Name collisions
// ------------------------------------------------------------------------------------------------

#[test]
fn unknown_extension_collisions_get_numbered_with_extension() {
    let tmp = tempdir_in(".").unwrap();
    let root = tmp.path();
    let source = root.join("note.unknownext");

    write(&source, "one").unwrap();
    saving_service(root, &Duration::ZERO, false, &None, &None).unwrap();

    write(&source, "two").unwrap();
    saving_service(root, &Duration::ZERO, false, &None, &None).unwrap();

    let unknown = root.join(UNKNOWN);
    assert_eq!(
        read_to_string(unknown.join("note.unknownext")).unwrap(),
        "one"
    );
    assert_eq!(
        read_to_string(unknown.join("note (1).unknownext")).unwrap(),
        "two"
    );
}

#[test]
fn extensionless_collisions_get_numbered_without_extension() {
    let tmp = tempdir_in(".").unwrap();
    let root = tmp.path();

    create_dir(root.join("collide")).unwrap();
    saving_service(root, &Duration::ZERO, false, &None, &None).unwrap();

    create_dir(root.join("collide")).unwrap();
    saving_service(root, &Duration::ZERO, false, &None, &None).unwrap();

    let unknown = root.join(UNKNOWN);
    assert!(unknown.join("collide").exists());
    assert!(unknown.join("collide(1)").exists());
}

// ------------------------------------------------------------------------------------------------
//      Unknown folder handling
// ------------------------------------------------------------------------------------------------

#[test]
fn unknown_folder_contents_are_not_processed() {
    let tmp = tempdir_in(".").unwrap();
    let root = tmp.path();
    let nested = root.join(UNKNOWN).join("nested");
    create_dir_all(&nested).unwrap();
    write(nested.join(FILE), "data").unwrap();

    let report = saving_service(root, &Duration::ZERO, false, &None, &None).unwrap();

    assert_eq!(
        report,
        Report {
            skipped: 1,
            ..Report::default()
        }
    );
    assert!(nested.join(FILE).exists());
}

#[test]
fn processes_every_file_in_the_inbox() {
    let tmp = tempdir_in(".").unwrap();
    let root = tmp.path();
    for name in ["a.unknownext", "b.unknownext", "c.unknownext"] {
        write(root.join(name), name).unwrap();
    }

    let report = saving_service(root, &Duration::ZERO, false, &None, &None).unwrap();

    assert_eq!(
        report,
        Report {
            saved: 3,
            ..Report::default()
        }
    );
    for name in ["a.unknownext", "b.unknownext", "c.unknownext"] {
        assert!(root.join(UNKNOWN).join(name).exists());
    }
}
