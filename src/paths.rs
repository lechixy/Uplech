//! Where the app keeps its files: `%APPDATA%\Uplech` on Windows
//! (`$XDG_CONFIG_HOME` or `~/.config` elsewhere). Older versions kept them in
//! the folder the app ran from, and up to 0.3.0 the app was called YtUploader;
//! `migrate_from` copies such data over once and never changes the original.

use std::path::{Path, PathBuf};

const APP_DIR: &str = "Uplech";
/// The app's name up to 0.3.0: its data folder and MSIX package name.
const LEGACY_APP_DIR: &str = "YtUploader";
pub const STATE_FILE: &str = "state.json";
pub const SECRET_FILE: &str = "client_secret.json";
pub const THUMBNAIL_DIR: &str = "thumbnails";
/// Old plaintext token cache; imported into Credential Manager, then deleted.
pub const LEGACY_TOKEN_FILE: &str = "token.json";

pub fn data_dir() -> PathBuf {
    let base = if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    };
    base.unwrap_or_else(|| PathBuf::from(".")).join(APP_DIR)
}

/// Data folders of the app under its old name, newest first: the MSIX
/// package's redirected AppData (where an installed 0.3.0 keeps its state),
/// then the plain `%APPDATA%\YtUploader` of an unpackaged run. Only read from.
pub fn legacy_data_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        let prefix = format!("{LEGACY_APP_DIR}_");
        if let Ok(entries) = std::fs::read_dir(local.join("Packages")) {
            for entry in entries.flatten() {
                if entry.file_name().to_string_lossy().starts_with(&prefix) {
                    dirs.push(entry.path().join("LocalCache").join("Roaming").join(LEGACY_APP_DIR));
                }
            }
        }
    }
    if let Some(dir) = data_dir().parent() {
        dirs.push(dir.join(LEGACY_APP_DIR));
    }
    dirs
}

/// Copies state, thumbnails and the OAuth client file from `old` into `new`
/// when `new` has no state yet. Copies, never moves: the old files stay as a
/// backup. Returns what was copied, for the notice line.
pub fn migrate_from(old: &Path, new: &Path) -> std::io::Result<Vec<&'static str>> {
    let mut copied = Vec::new();
    if new.join(STATE_FILE).exists() || !old.join(STATE_FILE).exists() || same_dir(old, new) {
        return Ok(copied);
    }
    std::fs::create_dir_all(new)?;
    let old_thumbs = old.join(THUMBNAIL_DIR);
    if old_thumbs.is_dir() {
        let new_thumbs = new.join(THUMBNAIL_DIR);
        std::fs::create_dir_all(&new_thumbs)?;
        for entry in std::fs::read_dir(&old_thumbs)? {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                std::fs::copy(entry.path(), new_thumbs.join(entry.file_name()))?;
            }
        }
        copied.push(THUMBNAIL_DIR);
    }
    if old.join(SECRET_FILE).exists() && !new.join(SECRET_FILE).exists() {
        std::fs::copy(old.join(SECRET_FILE), new.join(SECRET_FILE))?;
        copied.push(SECRET_FILE);
    }
    // State last: its presence marks the migration as done.
    std::fs::copy(old.join(STATE_FILE), new.join(STATE_FILE))?;
    copied.push(STATE_FILE);
    Ok(copied)
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Settings backup outside AppData: `%USERPROFILE%\.uplech`. Installed
/// from MSIX, AppData writes go to the package's own folder, which Windows
/// deletes on uninstall; the profile root is not redirected, so a reinstall
/// finds the backup there.
pub fn backup_dir() -> PathBuf {
    profile_dir().join(".uplech")
}

/// The backup written up to 0.3.0. Only read from.
pub fn legacy_backup_dir() -> PathBuf {
    profile_dir().join(".yt-uploader")
}

fn profile_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map_or_else(|| PathBuf::from("."), PathBuf::from)
}

pub const BACKUP_FILE: &str = "preferences.json";

/// A fresh install (no state) restores settings and the OAuth client file
/// from the backup. Returns true when it did.
pub fn restore_backup(backup: &Path, data: &Path) -> std::io::Result<bool> {
    if data.join(STATE_FILE).exists() || !backup.join(BACKUP_FILE).exists() {
        return Ok(false);
    }
    std::fs::create_dir_all(data)?;
    if backup.join(SECRET_FILE).exists() && !data.join(SECRET_FILE).exists() {
        std::fs::copy(backup.join(SECRET_FILE), data.join(SECRET_FILE))?;
    }
    std::fs::copy(backup.join(BACKUP_FILE), data.join(STATE_FILE))?;
    Ok(true)
}

/// Thumbnail paths in old state files are relative to the old folder.
pub fn rebase(path: &Path, dir: &Path) -> PathBuf {
    if path.is_relative() { dir.join(path) } else { path.to_owned() }
}

/// A path inside the old data folder `from`, moved to the same place in `to`.
pub fn move_root(path: &Path, from: &Path, to: &Path) -> PathBuf {
    path.strip_prefix(from).map_or_else(|_| path.to_owned(), |rest| to.join(rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_copies_once_and_keeps_originals() {
        let root = std::env::temp_dir().join(format!("uplech-migrate-{}", std::process::id()));
        let (old, new) = (root.join("old"), root.join("new"));
        std::fs::create_dir_all(old.join(THUMBNAIL_DIR)).unwrap();
        std::fs::write(old.join(STATE_FILE), "{}").unwrap();
        std::fs::write(old.join(SECRET_FILE), "secret").unwrap();
        std::fs::write(old.join(THUMBNAIL_DIR).join("a.jpg"), "img").unwrap();

        let copied = migrate_from(&old, &new).unwrap();
        assert_eq!(copied, vec![THUMBNAIL_DIR, SECRET_FILE, STATE_FILE]);
        assert!(new.join(THUMBNAIL_DIR).join("a.jpg").exists());
        assert!(old.join(STATE_FILE).exists(), "originals stay");

        std::fs::write(old.join(STATE_FILE), "{\"changed\":1}").unwrap();
        assert!(migrate_from(&old, &new).unwrap().is_empty(), "runs only once");
        assert_eq!(std::fs::read_to_string(new.join(STATE_FILE)).unwrap(), "{}");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn backup_restores_only_into_an_empty_data_folder() {
        let root = std::env::temp_dir().join(format!("uplech-backup-{}", std::process::id()));
        let (backup, data) = (root.join("backup"), root.join("data"));
        std::fs::create_dir_all(&backup).unwrap();
        std::fs::write(backup.join(BACKUP_FILE), "{\"dark\":true}").unwrap();
        std::fs::write(backup.join(SECRET_FILE), "secret").unwrap();
        assert!(restore_backup(&backup, &data).unwrap());
        assert_eq!(std::fs::read_to_string(data.join(STATE_FILE)).unwrap(), "{\"dark\":true}");
        assert!(data.join(SECRET_FILE).exists());
        std::fs::write(backup.join(BACKUP_FILE), "{}").unwrap();
        assert!(!restore_backup(&backup, &data).unwrap(), "existing state wins");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn move_root_only_moves_paths_inside_the_old_folder() {
        let (old, new) = (Path::new("C:/a/YtUploader"), Path::new("C:/a/Uplech"));
        assert_eq!(move_root(Path::new("C:/a/YtUploader/thumbnails/x.jpg"), old, new), Path::new("C:/a/Uplech/thumbnails/x.jpg"));
        assert_eq!(move_root(Path::new("D:/v/x.jpg"), old, new), Path::new("D:/v/x.jpg"));
    }

    #[test]
    fn rebase_only_touches_relative_paths() {
        let dir = Path::new("C:/data");
        assert_eq!(rebase(Path::new("thumbnails/a.jpg"), dir), dir.join("thumbnails/a.jpg"));
        let abs = std::env::temp_dir().join("x.jpg");
        assert_eq!(rebase(&abs, dir), abs);
    }
}
