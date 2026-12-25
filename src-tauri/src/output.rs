//! Where finished files go. A file is made in a hidden work folder first, so a stopped
//! job never leaves half a file, and a finished file never replaces an older one.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tempfile::TempDir;

use crate::process::Problem;

const WORK_PREFIX: &str = ".armori-hub-work-";
static NAMING: Mutex<()> = Mutex::new(());

pub fn work_folder(folder: &Path) -> Result<TempDir, Problem> {
    fs::create_dir_all(folder)
        .and_then(|()| tempfile::Builder::new().prefix(WORK_PREFIX).tempdir_in(folder))
        .map_err(|error| Problem {
            text: "Can't save to that folder. Pick another one on the left.".into(),
            detail: error.to_string(),
        })
}

/// Moves a finished file out of its work folder. Takes "name (2).mp4" when "name.mp4" exists.
pub fn deliver(made: &Path, folder: &Path, name: &str) -> Result<PathBuf, Problem> {
    let ext = made.extension().unwrap_or_default().to_string_lossy();
    let _one_at_a_time = NAMING.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let target = (1..)
        .map(|n| folder.join(if n == 1 { format!("{name}.{ext}") } else { format!("{name} ({n}).{ext}") }))
        .find(|path| !path.exists())
        .expect("numbers do not run out");
    fs::rename(made, &target).map_err(|error| Problem {
        text: "The file is ready, but it could not be saved there.".into(),
        detail: error.to_string(),
    })?;
    Ok(target)
}

/// Removes work folders that stayed behind when the PC or the app stopped in the middle.
pub fn clean_up(folder: &Path) {
    let Ok(entries) = fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let ours = entry.file_name().to_string_lossy().starts_with(WORK_PREFIX);
        if ours && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_replaces_a_file() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("a.txt"), "old").unwrap();
        for expected in ["a (2).txt", "a (3).txt"] {
            let work = work_folder(folder.path()).unwrap();
            let made = work.path().join("out.txt");
            fs::write(&made, "new").unwrap();
            assert_eq!(deliver(&made, folder.path(), "a").unwrap(), folder.path().join(expected));
        }
        assert_eq!(fs::read_to_string(folder.path().join("a.txt")).unwrap(), "old");
    }

    #[test]
    fn clean_up_only_takes_our_work_folders() {
        let folder = tempfile::tempdir().unwrap();
        let left = work_folder(folder.path()).unwrap().keep();
        fs::create_dir(folder.path().join("photos")).unwrap();
        clean_up(folder.path());
        assert!(!left.exists() && folder.path().join("photos").exists());
    }
}
