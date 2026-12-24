//! Many tests begin with the same repositories. Making them starts Git a hundred times, so that is
//! done once for each test file, and every test gets a copy of its own.
use std::{
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};
use tempfile::{TempDir, tempdir};

static MADE: OnceLock<PathBuf> = OnceLock::new();

unsafe extern "C" {
    safe fn atexit(clean: extern "C" fn()) -> i32;
}

/// Nothing drops a static, so without this the folder would stay on the disk.
extern "C" fn clean() {
    if let Some(folder) = MADE.get() {
        let _ = fs::remove_dir_all(folder);
    }
}

/// A copy of what `make` put in the folder, as if `make` had run in the new place.
pub fn copy(make: impl FnOnce() -> TempDir) -> TempDir {
    let from = MADE.get_or_init(|| {
        atexit(clean);
        make().keep()
    });
    let to = tempdir().unwrap();
    tree(from, to.path(), from, to.path());
    to
}

fn tree(from: &Path, to: &Path, old: &Path, new: &Path) {
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let (path, to) = (entry.path(), to.join(entry.file_name()));
        if entry.file_type().unwrap().is_dir() {
            fs::create_dir(&to).unwrap();
            tree(&path, &to, old, new);
            continue;
        }
        fs::copy(&path, &to).unwrap();
        // Git and Undercar write down where a remote or a second checkout is.
        let (old, new) = (old.to_str().unwrap(), new.to_str().unwrap());
        if let Ok(text) = fs::read_to_string(&path)
            && text.contains(old)
        {
            fs::write(&to, text.replace(old, new)).unwrap();
        }
    }
}
