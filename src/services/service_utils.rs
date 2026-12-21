use anyhow::Result;
use notify_rust::Notification;
use std::{
    fs::rename,
    io,
    path::{Path, PathBuf},
};

#[cfg(target_os = "windows")]
use crate::AUMID;

pub enum Action {
    Save,
    Cleanup,
}

pub fn rename_destination(old_path: PathBuf) -> PathBuf {
    let mut new_path = old_path;
    if let (Some(file_name), Some(folder)) = (new_path.file_stem(), new_path.parent()) {
        let file_name = file_name.to_string_lossy().to_string();
        let folder = folder.to_path_buf();

        let extension = new_path.extension().map(std::ffi::OsStr::to_os_string);

        let (base_name, mut count) = match file_name.rsplit_once('(') {
            Some((name, number)) => {
                match number.strip_suffix(')').and_then(|n| n.parse::<u32>().ok()) {
                    Some(n) if !name.is_empty() => (name.to_string(), n + 1),
                    _ => (file_name.clone(), 1),
                }
            }
            None => (file_name.clone(), 1),
        };

        while new_path.exists() {
            let new_name = match &extension {
                Some(ext) => format!("{} ({}).{}", base_name, count, ext.to_string_lossy()),
                None => format!("{base_name}({count})"),
            };

            new_path = folder.join(new_name);
            count += 1;
        }
        new_path
    } else {
        new_path
    }
}

pub fn rename_and_notify(
    file_path: &Path,
    new_path: &Path,
    notify: bool,
    action: &Action,
) -> Result<()> {
    rename(file_path, new_path)?;
    if notify {
        let file_name = file_path.file_name().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidFilename,
                format!("reading file_name {}", file_path.display()),
            )
        })?;
        let mut pretty_path = new_path
            .parent()
            .and_then(Path::file_name)
            .unwrap_or_default()
            .to_os_string();
        pretty_path.push("/");
        pretty_path.push(new_path.file_name().unwrap_or_default());

        let action = match action {
            Action::Save => "Saved",
            Action::Cleanup => "Cleaned",
        };

        notificate(
            action,
            &file_name.to_string_lossy(),
            &pretty_path.to_string_lossy(),
        );
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn notificate(action: &str, file_name: &str, pretty_path: &str) {
    let _ = Notification::new()
        .appname("Floord")
        .subtitle("Floord")
        .body(&format!(
            "{} {}, now in: {}",
            action, file_name, pretty_path
        ))
        .app_id(AUMID)
        .show();
}

#[cfg(not(target_os = "windows"))]
fn notificate(action: &str, file_name: &str, pretty_path: &str) {
    let _ = Notification::new()
        .appname("Floord")
        .subtitle("Floord")
        .body(&format!(
            "{} {}, now in: {}",
            action, file_name, pretty_path
        ))
        .show();
}

#[cfg(test)]
mod tests {
    use std::fs::File;

    use super::rename_destination;
    use tempfile::tempdir;

    #[test]
    fn returns_same_path_when_destination_is_free() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("free.txt");

        assert_eq!(rename_destination(path.clone()), path);
    }

    #[test]
    fn renames_file_with_extension_using_numbered_suffix() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("file.txt");
        File::create(&path).unwrap();

        assert_eq!(rename_destination(path), dir.path().join("file (1).txt"));
    }

    #[test]
    fn renames_file_without_extension_using_numbered_suffix() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("file");
        File::create(&path).unwrap();

        assert_eq!(rename_destination(path), dir.path().join("file(1)"));
    }

    #[test]
    fn skips_destination_numbers_already_taken() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("file.txt");
        File::create(&path).unwrap();
        File::create(dir.path().join("file (1).txt")).unwrap();

        assert_eq!(rename_destination(path), dir.path().join("file (2).txt"));
    }

    #[test]
    fn continues_from_number_embedded_in_file_name() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("file(4).txt");
        File::create(&path).unwrap();

        assert_eq!(rename_destination(path), dir.path().join("file (5).txt"));
    }

    #[test]
    fn non_numeric_parenthesis_suffix_is_not_treated_as_counter() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("file(abc).txt");
        File::create(&path).unwrap();

        assert_eq!(
            rename_destination(path),
            dir.path().join("file(abc) (1).txt")
        );
    }

    #[test]
    fn empty_parentheses_fall_back_to_the_full_name() {
        for name in ["(1).txt", "file().txt"] {
            let dir = tempdir().unwrap();
            let path = dir.path().join(name);
            File::create(&path).unwrap();

            let stem = path.file_stem().unwrap().to_string_lossy().to_string();
            assert_eq!(
                rename_destination(path),
                dir.path().join(format!("{stem} (1).txt"))
            );
        }
    }

    #[test]
    fn keeps_only_the_last_extension_when_renaming() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("archive.tar.gz");
        File::create(&path).unwrap();

        assert_eq!(
            rename_destination(path),
            dir.path().join("archive.tar (1).gz")
        );
    }

    #[test]
    fn hidden_file_uses_the_whole_name_as_stem() {
        let dir = tempdir().unwrap();
        let path = dir.path().join(".hidden");
        File::create(&path).unwrap();

        assert_eq!(rename_destination(path), dir.path().join(".hidden(1)"));
    }
}
