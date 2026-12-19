use std::fs::{create_dir_all, read_to_string, write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use floord::{SOON_DELETED, UNKNOWN};
use tempfile::tempdir_in;

const FILE: &str = "FILE";

fn floord() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_floord"));
    command.stdout(Stdio::null()).stderr(Stdio::null());
    command
}

// ------------------------------------------------------------------------------------------------
//      Argument validation
// ------------------------------------------------------------------------------------------------

#[test]
fn no_arguments_fails() {
    assert!(!floord().stdout(Stdio::null()).status().unwrap().success());
}

#[test]
fn help_succeeds() {
    assert!(
        floord()
            .arg("--help")
            .stdout(Stdio::null())
            .status()
            .unwrap()
            .success()
    );
}

#[test]
fn version_succeeds() {
    assert!(
        floord()
            .arg("--version")
            .stdout(Stdio::null())
            .status()
            .unwrap()
            .success()
    );
}

#[test]
fn unknown_flag_fails() {
    assert!(
        !floord()
            .arg("--definitely-not-a-flag")
            .stdout(Stdio::null())
            .status()
            .unwrap()
            .success()
    );
}

#[test]
fn service_specific_flags_require_their_service() {
    let invalid = [
        &["--inbox", "value"][..],
        &["--delay", "1"][..],
        &["--paths", "value"][..],
        &["--span", "1"][..],
        &["--grace", "1"][..],
        &["--allow-deletion"][..],
        &["--notify"][..],
        &["--daemon"][..],
        &[][..],
    ];

    for args in invalid {
        assert!(
            !floord()
                .args(args)
                .stdout(Stdio::null())
                .status()
                .unwrap()
                .success(),
            "expected failure for arguments: {args:?}"
        );
    }
}

#[test]
fn invalid_numeric_values_fail() {
    let invalid = [
        &["--organizer", "--delay", "nope"][..],
        &["--organizer", "--delay", "-1"][..],
        &["--cleanup", "--span", "nope"][..],
        &["--cleanup", "--grace", "nope"][..],
    ];

    for args in invalid {
        assert!(
            !floord()
                .args(args)
                .stdout(Stdio::null())
                .status()
                .unwrap()
                .success(),
            "expected failure for arguments: {args:?}"
        );
    }
}

// ------------------------------------------------------------------------------------------------
//      End-to-end service execution
// ------------------------------------------------------------------------------------------------

#[test]
fn organizer_and_cleanup_run_together() {
    let tmp = tempdir_in(".").unwrap();

    let status = floord()
        .arg("--organizer")
        .arg("--inbox")
        .arg(tmp.path())
        .arg("--delay")
        .arg("0")
        .arg("--cleanup")
        .arg("--paths")
        .arg(tmp.path())
        .arg("--span")
        .arg("0")
        .arg("--grace")
        .arg("0")
        .stdout(Stdio::null())
        .status()
        .unwrap();

    assert!(status.success());
}

#[test]
fn organizer_moves_unknown_file() {
    let tmp = tempdir_in(".").unwrap();
    let probe = tmp.path().join("sample.unknownext");
    write(&probe, "data").unwrap();

    let status = floord()
        .arg("--organizer")
        .arg("--inbox")
        .arg(tmp.path())
        .arg("--delay")
        .arg("0")
        .stdout(Stdio::null())
        .status()
        .unwrap();

    assert!(status.success());
    assert!(!probe.exists());
    let moved = tmp.path().join(UNKNOWN).join("sample.unknownext");
    assert_eq!(read_to_string(moved).unwrap(), "data");
}

#[test]
fn organizer_respects_delay() {
    let tmp = tempdir_in(".").unwrap();
    let probe = tmp.path().join("recent.txt");
    write(&probe, "data").unwrap();

    let status = floord()
        .arg("--organizer")
        .arg("--inbox")
        .arg(tmp.path())
        .arg("--delay")
        .arg("999999")
        .stdout(Stdio::null())
        .status()
        .unwrap();

    assert!(status.success());
    assert!(probe.exists());
    assert!(!tmp.path().join(UNKNOWN).exists());
}

#[test]
fn cleanup_moves_file_and_preserves_contents() {
    let tmp = tempdir_in(".").unwrap();
    let probe = tmp.path().join("old.txt");
    write(&probe, "data").unwrap();

    let status = floord()
        .arg("--cleanup")
        .arg("--paths")
        .arg(tmp.path())
        .arg("--span")
        .arg("0")
        .arg("--grace")
        .arg("0")
        .stdout(Stdio::null())
        .status()
        .unwrap();

    assert!(status.success());
    assert!(!probe.exists());
    let moved = tmp.path().join(SOON_DELETED).join("old.txt");
    assert_eq!(read_to_string(moved).unwrap(), "data");
}

#[test]
fn cleanup_without_allow_deletion_keeps_soon_deleted() {
    let tmp = tempdir_in(".").unwrap();
    create_dir_all(tmp.path().join(SOON_DELETED)).unwrap();
    let probe = tmp.path().join(SOON_DELETED).join(FILE);
    write(&probe, "data").unwrap();

    let status = floord()
        .arg("--cleanup")
        .arg("--paths")
        .arg(tmp.path())
        .arg("--span")
        .arg("0")
        .arg("--grace")
        .arg("0")
        .stdout(Stdio::null())
        .status()
        .unwrap();

    assert!(status.success());
    assert!(probe.exists());
}

#[test]
fn cleanup_with_allow_deletion_removes_soon_deleted() {
    let tmp = tempdir_in(".").unwrap();
    create_dir_all(tmp.path().join(SOON_DELETED)).unwrap();
    let probe = tmp.path().join(SOON_DELETED).join(FILE);
    write(&probe, "data").unwrap();

    let status = floord()
        .arg("--cleanup")
        .arg("--paths")
        .arg(tmp.path())
        .arg("--span")
        .arg("0")
        .arg("--grace")
        .arg("0")
        .arg("--allow-deletion")
        .stdout(Stdio::null())
        .status()
        .unwrap();

    assert!(status.success());
    assert!(!probe.exists());
    assert!(!tmp.path().join(SOON_DELETED).exists());
}

#[test]
fn cleanup_accepts_multiple_paths() {
    let tmp = tempdir_in(".").unwrap();
    let first = tmp.path().join("first");
    let second = tmp.path().join("second");
    create_dir_all(first.join("old")).unwrap();
    create_dir_all(second.join("old")).unwrap();

    let status = floord()
        .arg("--cleanup")
        .arg("--paths")
        .arg(&first)
        .arg("--paths")
        .arg(&second)
        .arg("--span")
        .arg("0")
        .arg("--grace")
        .arg("0")
        .stdout(Stdio::null())
        .status()
        .unwrap();

    assert!(status.success());
    assert!(first.join(SOON_DELETED).join("old").exists());
    assert!(second.join(SOON_DELETED).join("old").exists());
}

// ------------------------------------------------------------------------------------------------
//      Configuration file execution
// ------------------------------------------------------------------------------------------------

#[derive(Default)]
struct Config {
    daemon: bool,
    organizer: bool,
    cleanup: bool,
    inbox: Option<PathBuf>,
    paths: Vec<PathBuf>,
    span: u64,
    grace: u64,
}

impl Config {
    fn render(&self) -> String {
        let mut rendered = format!("daemon = {}\n", self.daemon);

        if self.organizer {
            let inbox = self
                .inbox
                .as_ref()
                .map(|path| format!("inbox = \"{}\"\n", toml_string(path)))
                .unwrap_or_default();
            rendered.push_str(&format!(
                "\n[organizer]\n{}delay = 0\nnotify = false\n",
                inbox
            ));
        }

        if self.cleanup {
            let paths = self
                .paths
                .iter()
                .map(|path| format!("\"{}\"", toml_string(path)))
                .collect::<Vec<_>>()
                .join(", ");
            rendered.push_str(&format!(
                "\n[cleanup]\npaths = [{}]\nspan = {}\ngrace = {}\nnotify = false\nallow_deletion = false\n",
                paths, self.span, self.grace
            ));
        }

        rendered
    }
}

fn toml_string(path: &Path) -> String {
    path.display()
        .to_string()
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
}

fn run_with_timeout(mut command: Command, timeout: Duration) -> ExitStatus {
    let mut child = command.spawn().unwrap();
    let started = Instant::now();

    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status;
        }
        if started.elapsed() >= timeout {
            let _ = child.kill();
            return child.wait().unwrap();
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn run_config(config: &Path) -> ExitStatus {
    let mut command = floord();
    command.arg("--config").arg(config).stdout(Stdio::null());
    run_with_timeout(command, Duration::from_secs(30))
}

#[test]
fn config_file_runs_cleanup_without_daemon() {
    let tmp = tempdir_in(".").unwrap();
    let root = tmp.path();
    let work = root.join("work");
    create_dir_all(&work).unwrap();
    write(work.join("old.txt"), "data").unwrap();
    let work = std::fs::canonicalize(work).unwrap();

    let config = Config {
        cleanup: true,
        paths: vec![work.clone()],
        ..Config::default()
    };
    let config_path = root.join("config.toml");
    write(&config_path, config.render()).unwrap();

    let status = run_config(&config_path);

    assert!(status.success());
    assert!(!work.join("old.txt").exists());
    assert!(work.join(SOON_DELETED).join("old.txt").exists());
}

#[test]
fn config_file_runs_organizer_without_daemon() {
    let tmp = tempdir_in(".").unwrap();
    let root = tmp.path();
    let inbox = root.join("inbox");
    create_dir_all(&inbox).unwrap();
    write(inbox.join("sample.unknownext"), "data").unwrap();
    let inbox = std::fs::canonicalize(inbox).unwrap();

    let config = Config {
        organizer: true,
        inbox: Some(inbox.clone()),
        ..Config::default()
    };
    let config_path = root.join("config.toml");
    write(&config_path, config.render()).unwrap();

    let status = run_config(&config_path);

    assert!(status.success());
    assert!(!inbox.join("sample.unknownext").exists());
    assert_eq!(
        read_to_string(inbox.join(UNKNOWN).join("sample.unknownext")).unwrap(),
        "data"
    );
}
