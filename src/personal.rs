//! Files that a person fills in once for all projects on this computer, made from a template with
//! instructions. They are in the person's folder, beside their guides and skills, and in no
//! repository.
use crate::{Result, connect::home, guides::own_folder, snapshot};
use serde_json::Value;
use std::{
    fs,
    io::{ErrorKind, Write as _},
    path::{Path, PathBuf},
};

/// Where a file is, or where a new one goes. Whoever moved Undercar's folder keeps all of them
/// there, so that a trial never touches the person's own.
pub(crate) fn path(file: &str) -> Result<PathBuf> {
    let old = home()?.join(file);
    if std::env::var_os("UNDERCAR_HOME").is_some_and(|v| !v.is_empty()) {
        return Ok(old);
    }
    let new = own_folder(file).ok_or("cannot find a home folder. Set UNDERCAR_HOME")?;
    settle(old, new)
}

/// Until the end of 2026 the files were among Undercar's own data. One that is still there moves
/// to the new place, or is read where it is if it can't.
fn settle(old: PathBuf, new: PathBuf) -> Result<PathBuf> {
    let there = |path: &Path| fs::symlink_metadata(path).is_ok();
    if there(&old) && !there(&new) && move_file(&old, &new).is_err() && !there(&new) {
        return Ok(old);
    }
    // Another process can have moved it in the meantime. Then the old one is gone.
    if there(&old) && there(&new) {
        let same = match (fs::read(&old), fs::read(&new)) {
            (Ok(one), Ok(other)) => one == other,
            (Err(e), _) => e.kind() == ErrorKind::NotFound,
            _ => false,
        };
        if !same {
            return Err(format!(
                "there are two different files, {} and {}. Only the second place is used now. Put what counts into the second, then remove the first",
                old.display(),
                new.display()
            )
            .into());
        }
    }
    Ok(new)
}

fn move_file(old: &Path, new: &Path) -> Result<()> {
    // A link was put there on purpose, and a relative one would point to nothing.
    if !fs::symlink_metadata(old)?.is_file() {
        return Err("it is no plain file".into());
    }
    let folder = new.parent().ok_or("expected a folder")?;
    fs::create_dir_all(folder)?;
    // Some people share their settings through Git, and this file is private.
    if snapshot::root(folder).is_ok() {
        return Err("the new place is in a Git repository".into());
    }
    // Unlike a rename, this never replaces a file, and it keeps the permissions.
    fs::hard_link(old, new)?;
    Ok(fs::remove_file(old)?)
}

/// `None` if there is no such file.
pub(crate) fn read<T>(file: &str, parse: impl Fn(&str) -> Result<T>) -> Result<Option<T>> {
    let path = path(file)?;
    let wrong = |why: String| format!("cannot read {}: {why}", path.display());
    match fs::read_to_string(&path) {
        Ok(raw) => Ok(Some(parse(&raw).map_err(|e| wrong(e.to_string()))?)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(wrong(e.to_string()).into()),
    }
}

/// The parser's own message shows lines of the file, which can be private.
pub(crate) fn yaml(raw: &str) -> Result<Value> {
    let all = serde_saphyr::from_str(raw).map_err(|e| {
        let line = e.location().map(|l| format!(" near line {}", l.line()));
        format!("it is no valid YAML{}", line.unwrap_or_default())
    })?;
    Ok(all)
}

/// Writes the template to fill in. An existing file stays as it is.
pub(crate) fn make(file: &str, template: &str) -> Result<PathBuf> {
    let path = path(file)?;
    fs::create_dir_all(path.parent().ok_or("expected a folder")?)?;
    let mut options = fs::File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    match options.open(&path) {
        Ok(mut file) => file.write_all(template.as_bytes())?,
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            return Err(format!("{} is already there", path.display()).into());
        }
        Err(e) => return Err(format!("cannot write {}: {e}", path.display()).into()),
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let home = tempfile::tempdir().unwrap();
        let old = home.path().join("data/work.yaml");
        let new = home.path().join("config/undercar/work.yaml");
        fs::create_dir_all(old.parent().unwrap()).unwrap();
        (home, old, new)
    }

    #[test]
    fn an_old_file_moves_once_and_nothing_is_replaced() {
        let (_home, old, new) = places();
        assert_eq!(settle(old.clone(), new.clone()).unwrap(), new);
        assert!(!new.exists());
        fs::write(&old, "mine").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&old, fs::Permissions::from_mode(0o600)).unwrap();
        }
        assert_eq!(settle(old.clone(), new.clone()).unwrap(), new);
        assert_eq!(fs::read_to_string(&new).unwrap(), "mine");
        assert!(!old.exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&new).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        // An editor that still had the old file open wrote it again.
        fs::write(&old, "mine").unwrap();
        assert_eq!(settle(old.clone(), new.clone()).unwrap(), new);
        fs::write(&old, "other").unwrap();
        let why = settle(old.clone(), new.clone()).unwrap_err().to_string();
        assert!(why.contains("two different files") && !why.contains("mine"));
        assert_eq!(fs::read_to_string(&old).unwrap(), "other");
        assert_eq!(fs::read_to_string(&new).unwrap(), "mine");
    }

    #[test]
    fn a_file_that_should_not_move_is_read_where_it_is() {
        let (home, old, new) = places();
        fs::write(&old, "mine").unwrap();
        // The new folder can't be made.
        fs::write(home.path().join("config"), "").unwrap();
        assert_eq!(settle(old.clone(), new.clone()).unwrap(), old);
        fs::remove_file(home.path().join("config")).unwrap();
        // Settings that are shared through Git.
        gix::init(home.path().join("config")).unwrap();
        assert_eq!(settle(old.clone(), new.clone()).unwrap(), old);
        assert!(old.exists() && !new.exists());
        #[cfg(unix)]
        {
            let (home, old, new) = places();
            fs::write(home.path().join("data/real"), "mine").unwrap();
            std::os::unix::fs::symlink("real", &old).unwrap();
            assert_eq!(settle(old.clone(), new).unwrap(), old);
            assert_eq!(fs::read_to_string(&old).unwrap(), "mine");
        }
    }
}
