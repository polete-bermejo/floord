use std::{
    fs::{canonicalize, write},
    process::{Command, ExitStatus, Stdio},
    thread::sleep,
    time::Duration,
};

use tempfile::tempdir_in;

const ORGANIZER: &str = "--organizer";
const INBOX: &str = "--inbox";
const DELAY: &str = "--delay";

const CLEANUP: &str = "--cleanup";
const PATHS: &str = "--paths";
const SPAN: &str = "--span";
const GRACE: &str = "--grace";
const ALLOW_DELETION: &str = "--allow-deletion";

const DAEMON: &str = "--daemon";
const NOTIFY: &str = "--notify";

const CONFIG: &str = "--config";

// ==============================================
//      General
// ==============================================

#[test]
#[ignore = "CI does not have any default folders so this would fail"]
fn organizer_solo() {
    let executable = env!("CARGO_BIN_EXE_floord");

    let status = Command::new(executable).arg(ORGANIZER).status().unwrap();
    assert!(ExitStatus::success(&status));
}

#[test]
#[ignore = "CI does not have any default folders so this would fail"]
fn cleanup_solo() {
    let executable = env!("CARGO_BIN_EXE_floord");

    let status = Command::new(executable).arg(CLEANUP).status().unwrap();
    assert!(ExitStatus::success(&status));
}

#[test]
#[ignore = "CI does not have any default folders so this would fail"]
fn config_solo() {
    let executable = env!("CARGO_BIN_EXE_floord");

    let status = Command::new(executable)
        .arg(CONFIG)
        .arg("config_template.toml")
        .status()
        .unwrap();
    assert!(ExitStatus::success(&status));
}

// ==============================================
//      Organizer
// ==============================================

#[test]
fn organizer_inbox() {
    let executable = env!("CARGO_BIN_EXE_floord");
    let tmp = tempdir_in(".").unwrap();

    let status = Command::new(executable)
        .arg(ORGANIZER)
        .arg(INBOX)
        .arg(tmp.path())
        .status()
        .unwrap();
    assert!(ExitStatus::success(&status));
}

#[test]
fn organizer_delay() {
    let executable = env!("CARGO_BIN_EXE_floord");
    let tmp = tempdir_in(".").unwrap();

    let status = Command::new(executable)
        .arg(ORGANIZER)
        .arg(INBOX)
        .arg(tmp.path())
        .arg(DELAY)
        .arg("99999999")
        .status()
        .unwrap();
    assert!(ExitStatus::success(&status));
}

#[test]
#[ignore = "CI does not have any default folders so this would fail"]
fn organizer_inbox_error() {
    let executable = env!("CARGO_BIN_EXE_floord");
    let tmp = tempdir_in(".").unwrap();
    let wrong_path = tmp.path().to_path_buf().join("something");

    let output = Command::new(executable)
        .arg(ORGANIZER)
        .arg(INBOX)
        .arg(wrong_path)
        .output()
        .unwrap();
    let output = String::from_utf8_lossy_owned(output.stderr);
    assert!(
        output
            .trim()
            .contains("Inbox path does not exist nor is a directory")
    );
}

#[test]
fn organizer_incompatible_flag() {
    let executable = env!("CARGO_BIN_EXE_floord");

    let status = Command::new(executable)
        .arg(ORGANIZER)
        .arg(PATHS)
        .status()
        .unwrap();
    assert!(!ExitStatus::success(&status));
}

#[test]
fn organizer_incompatible_config_flag() {
    let executable = env!("CARGO_BIN_EXE_floord");

    let status = Command::new(executable)
        .arg(ORGANIZER)
        .arg(CONFIG)
        .status()
        .unwrap();
    assert!(!ExitStatus::success(&status));
}

#[test]
fn organizer_incompatible_paths_flag() {
    let executable = env!("CARGO_BIN_EXE_floord");

    let status = Command::new(executable)
        .arg(ORGANIZER)
        .arg(PATHS)
        .status()
        .unwrap();
    assert!(!ExitStatus::success(&status));
}

// ==============================================
//      Cleanup
// ==============================================

#[test]
fn cleanup_paths() {
    let executable = env!("CARGO_BIN_EXE_floord");
    let tmp = tempdir_in(".").unwrap();

    let status = Command::new(executable)
        .arg(CLEANUP)
        .arg(PATHS)
        .arg(tmp.path())
        .status()
        .unwrap();
    assert!(ExitStatus::success(&status));
}

#[test]
fn cleanup_span() {
    let executable = env!("CARGO_BIN_EXE_floord");
    let tmp = tempdir_in(".").unwrap();

    let status = Command::new(executable)
        .arg(CLEANUP)
        .arg(PATHS)
        .arg(tmp.path())
        .arg(SPAN)
        .arg("0")
        .status()
        .unwrap();
    assert!(ExitStatus::success(&status));
}

#[test]
fn cleanup_grace() {
    let executable = env!("CARGO_BIN_EXE_floord");
    let tmp = tempdir_in(".").unwrap();

    let status = Command::new(executable)
        .arg(CLEANUP)
        .arg(PATHS)
        .arg(tmp.path())
        .arg(GRACE)
        .arg("0")
        .status()
        .unwrap();
    assert!(ExitStatus::success(&status));
}

#[test]
fn cleanup_span_grace() {
    let executable = env!("CARGO_BIN_EXE_floord");
    let tmp = tempdir_in(".").unwrap();

    let status = Command::new(executable)
        .arg(CLEANUP)
        .arg(PATHS)
        .arg(tmp.path())
        .arg(GRACE)
        .arg("0")
        .arg(SPAN)
        .arg("0")
        .status()
        .unwrap();
    assert!(ExitStatus::success(&status));
}

#[test]
#[cfg(unix)]
fn cleanup_paths_error() {
    let executable = env!("CARGO_BIN_EXE_floord");

    let output = Command::new(executable)
        .arg(CLEANUP)
        .arg(PATHS)
        .arg("tmp")
        .output()
        .unwrap();
    let output = String::from_utf8_lossy_owned(output.stderr);
    assert!(
        output
            .trim()
            .contains("cleanup fatal error: No such file or directory (os error 2)")
    );
}

#[test]
fn cleanup_config_error() {
    let executable = env!("CARGO_BIN_EXE_floord");

    let status = Command::new(executable)
        .arg(CLEANUP)
        .arg(CONFIG)
        .status()
        .unwrap();
    assert!(!ExitStatus::success(&status));
}

#[test]
fn cleanup_incompatible_flag() {
    let executable = env!("CARGO_BIN_EXE_floord");

    let status = Command::new(executable)
        .arg(CLEANUP)
        .arg(DELAY)
        .status()
        .unwrap();
    assert!(!ExitStatus::success(&status));
}

// ==============================================
//      Config
// ==============================================

#[test]
fn config_flags_error() {
    let executable = env!("CARGO_BIN_EXE_floord");

    let get_status = |arg: &str| {
        Command::new(executable)
            .arg(CONFIG)
            .arg("config_template.toml")
            .arg(arg)
            .status()
            .unwrap()
    };

    let failures = [
        DAEMON,
        NOTIFY,
        ORGANIZER,
        INBOX,
        DELAY,
        CLEANUP,
        PATHS,
        SPAN,
        GRACE,
        ALLOW_DELETION,
    ];

    for arg in failures {
        assert!(
            !get_status(arg).success(),
            "Expected failure for flag: {arg}"
        );
    }
}

#[test]
fn live_config_organizer() {
    let tmp = tempdir_in(".").unwrap();
    let path = tmp.path();
    let path = canonicalize(path).unwrap();

    let config_toml = format!(
        "# Floor Daemon configuration template

daemon = true

[organizer]
delay = 300
inbox = \"{}\"
# Enable notifications
notify = true",
        path.to_str().unwrap()
    );

    let path_to_config = path.join("config_toml.toml");
    write(&path_to_config, config_toml).unwrap();

    let mut cmd = Command::new(env!("CARGO_BIN_EXE_floord"))
        .arg(CONFIG)
        .arg(path_to_config)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let config_toml = format!(
        "# Floor Daemon configuration template

daemon = true

#[organizer]
delay = 300
inbox = \"{}\"
# Enable notifications
notify = true",
        path.to_str().unwrap()
    );
    sleep(Duration::new(3, 0));

    let path_to_config = path.join("config_toml.toml");
    write(&path_to_config, config_toml).unwrap();

    sleep(Duration::new(3, 0));

    let _ = cmd.kill();
    let out = cmd.wait_with_output().unwrap();
    let output = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    assert!(output.contains("Organized"), "salida:\n{output}");
    assert!(
        output.contains("Configuration applied"),
        "salida:\n{output}"
    );
}

#[test]
fn live_config_cleanup() {
    let tmp = tempdir_in(".").unwrap();
    let path = tmp.path();
    let path = canonicalize(path).unwrap();

    let config_toml = format!(
        "# Floor Daemon configuration template
daemon = true

[cleanup]
span = 99999999
grace = 99999999
paths = [\"{}\"]
allow_deletion = false
# Enable notifications
notify = true
",
        path.to_string_lossy()
    );

    let path_to_config = path.join("config_toml.toml");
    write(&path_to_config, config_toml).unwrap();

    let mut cmd = Command::new(env!("CARGO_BIN_EXE_floord"))
        .arg(CONFIG)
        .arg(path_to_config)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    let config_toml = format!(
        "# Floor Daemon configuration template

daemon = true

#[cleanup]
paths = [\"{}\"]
# Enable notifications
notify = true",
        path.to_str().unwrap()
    );
    sleep(Duration::new(3, 0));

    let path_to_config = path.join("config_toml.toml");
    write(&path_to_config, config_toml).unwrap();

    sleep(Duration::new(3, 0));

    let _ = cmd.kill();
    let out = cmd.wait_with_output().unwrap();
    let output = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );

    assert!(output.contains("Cleaned"), "salida:\n{output}");
    assert!(
        output.contains("Configuration applied"),
        "salida:\n{output}"
    );
}
