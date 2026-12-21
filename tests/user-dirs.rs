#![cfg(all(unix, not(any(target_os = "macos", target_os = "ios"))))]

use std::fs::{create_dir_all, read_to_string, write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use floord::{SOON_DELETED, UNKNOWN};
use tempfile::TempDir;

struct Sandbox {
    _root: TempDir,
    home: PathBuf,
    config: PathBuf,
}

fn sandbox() -> Sandbox {
    let root = tempfile::tempdir().unwrap();
    let home = root.path().to_path_buf();
    let config = home.join(".config");
    create_dir_all(&config).unwrap();
    write(
        config.join("user-dirs.dirs"),
        "\
XDG_DOWNLOAD_DIR=\"$HOME/Downloads\"
XDG_DOCUMENTS_DIR=\"$HOME/Documents\"
XDG_PICTURES_DIR=\"$HOME/Pictures\"
XDG_VIDEOS_DIR=\"$HOME/Videos\"
XDG_MUSIC_DIR=\"$HOME/Music\"
XDG_DESKTOP_DIR=\"$HOME/Desktop\"
",
    )
    .unwrap();
    for folder in [
        "Downloads",
        "Documents",
        "Pictures",
        "Videos",
        "Music",
        "Desktop",
    ] {
        create_dir_all(home.join(folder)).unwrap();
    }

    Sandbox {
        _root: root,
        home,
        config,
    }
}

impl Sandbox {
    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_floord"));
        command
            .env("HOME", &self.home)
            .env("XDG_CONFIG_HOME", &self.config)
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        command
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.home.join(relative)
    }
}

// ------------------------------------------------------------------------------------------------
//      System folder resolution
// ------------------------------------------------------------------------------------------------

#[test]
fn organizer_routes_known_extensions_to_system_folders() {
    let sandbox = sandbox();
    let inbox = sandbox.path("inbox");
    create_dir_all(&inbox).unwrap();
    for name in ["report.pdf", "song.mp3", "photo.jpg", "clip.mkv"] {
        write(inbox.join(name), name).unwrap();
    }

    let status = sandbox
        .command()
        .arg("--organizer")
        .arg("--inbox")
        .arg(&inbox)
        .arg("--delay")
        .arg("0")
        .status()
        .unwrap();

    assert!(status.success());
    assert_eq!(
        read_to_string(sandbox.path("Documents/report.pdf")).unwrap(),
        "report.pdf"
    );
    assert!(sandbox.path("Music/song.mp3").exists());
    assert!(sandbox.path("Pictures/photo.jpg").exists());
    assert!(sandbox.path("Videos/clip.mkv").exists());
    for name in ["report.pdf", "song.mp3", "photo.jpg", "clip.mkv"] {
        assert!(!inbox.join(name).exists());
    }
}

#[test]
fn organizer_routes_uppercase_extensions_to_system_folders() {
    let sandbox = sandbox();
    let inbox = sandbox.path("inbox");
    create_dir_all(&inbox).unwrap();
    for name in ["REPORT.PDF", "SONG.MP3", "PHOTO.JPG", "CLIP.MKV"] {
        write(inbox.join(name), name).unwrap();
    }

    let status = sandbox
        .command()
        .arg("--organizer")
        .arg("--inbox")
        .arg(&inbox)
        .arg("--delay")
        .arg("0")
        .status()
        .unwrap();

    assert!(status.success());
    assert!(sandbox.path("Documents/REPORT.PDF").exists());
    assert!(sandbox.path("Music/SONG.MP3").exists());
    assert!(sandbox.path("Pictures/PHOTO.JPG").exists());
    assert!(sandbox.path("Videos/CLIP.MKV").exists());
}

#[test]
fn organizer_uses_downloads_folder_by_default() {
    let sandbox = sandbox();
    let downloads = sandbox.path("Downloads");
    write(downloads.join("drop.unknownext"), "data").unwrap();

    let status = sandbox
        .command()
        .arg("--organizer")
        .arg("--delay")
        .arg("0")
        .status()
        .unwrap();

    assert!(status.success());
    assert!(!downloads.join("drop.unknownext").exists());
    assert_eq!(
        read_to_string(downloads.join(UNKNOWN).join("drop.unknownext")).unwrap(),
        "data"
    );
}

#[test]
fn organizer_keeps_recent_files_in_the_default_inbox() {
    let sandbox = sandbox();
    let downloads = sandbox.path("Downloads");
    write(downloads.join("recent.txt"), "data").unwrap();

    let status = sandbox
        .command()
        .arg("--organizer")
        .arg("--delay")
        .arg("999999")
        .status()
        .unwrap();

    assert!(status.success());
    assert!(downloads.join("recent.txt").exists());
    assert!(!downloads.join(UNKNOWN).exists());
}

// ------------------------------------------------------------------------------------------------
//      Default cleanup paths
// ------------------------------------------------------------------------------------------------

const DEFAULT_FOLDERS: [(&str, &str); 4] = [
    ("Documents", "document.txt"),
    ("Music", "song.mp3"),
    ("Pictures", "photo.jpg"),
    ("Videos", "clip.mkv"),
];

#[test]
fn cleanup_scans_default_folders() {
    let sandbox = sandbox();
    for (folder, name) in DEFAULT_FOLDERS {
        write(sandbox.path(folder).join(name), "data").unwrap();
    }

    let status = sandbox
        .command()
        .arg("--cleanup")
        .arg("--span")
        .arg("0")
        .arg("--grace")
        .arg("0")
        .status()
        .unwrap();

    assert!(status.success());
    for (folder, name) in DEFAULT_FOLDERS {
        assert!(!sandbox.path(folder).join(name).exists());
        assert!(sandbox.path(folder).join(SOON_DELETED).join(name).exists());
    }
}

#[test]
fn cleanup_deletes_from_default_folders_when_allowed() {
    let sandbox = sandbox();
    for (folder, name) in DEFAULT_FOLDERS {
        let soon_deleted = sandbox.path(folder).join(SOON_DELETED);
        create_dir_all(&soon_deleted).unwrap();
        write(soon_deleted.join(name), "data").unwrap();
    }

    let status = sandbox
        .command()
        .arg("--cleanup")
        .arg("--span")
        .arg("0")
        .arg("--grace")
        .arg("0")
        .arg("--allow-deletion")
        .status()
        .unwrap();

    assert!(status.success());
    for (folder, _) in DEFAULT_FOLDERS {
        assert!(!sandbox.path(folder).join(SOON_DELETED).exists());
    }
}
