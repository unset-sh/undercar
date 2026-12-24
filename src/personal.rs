//! Files that a person fills in once for all projects on this computer, made from a template with
//! instructions. They are in Undercar's folder and in no repository.
use crate::{Result, connect::home};
use serde_json::Value;
use std::{
    fs,
    io::{ErrorKind, Write as _},
    path::PathBuf,
};

pub(crate) fn path(file: &str) -> Result<PathBuf> {
    Ok(home()?.join(file))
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
