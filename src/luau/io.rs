use std::fs;
use std::path::{Path, PathBuf};

use rust_i18n::t;

use super::MAX_READ;

pub(super) fn resolve_path(path: &str) -> Result<PathBuf, String> {
    let trimmed = path.trim();

    if trimmed.is_empty() {
        return Err(t!("error.path_empty").to_string());
    }

    let candidate = Path::new(trimmed);

    if candidate.is_absolute() {
        return Ok(candidate.to_path_buf());
    }

    let base = std::env::current_dir().map_err(|error| error.to_string())?;
    Ok(base.join(candidate))
}

pub(super) fn read_file(path: &str) -> (Option<String>, Option<String>) {
    let full = match resolve_path(path) {
        Ok(full) => full,
        Err(error) => return (None, Some(error)),
    };

    if let Ok(meta) = fs::metadata(&full)
        && meta.len() > MAX_READ
    {
        let path = full.display().to_string();
        return (None, Some(t!("error.file_too_big", path = path).to_string()));
    }

    match fs::read_to_string(&full) {
        Ok(text) => (Some(text), None),
        Err(error) => (None, Some(format!("{}: {error}", full.display()))),
    }
}

pub(super) fn read_bytes(path: &str) -> (Option<Vec<u8>>, Option<String>) {
    let full = match resolve_path(path) {
        Ok(full) => full,
        Err(error) => return (None, Some(error)),
    };

    if let Ok(meta) = fs::metadata(&full)
        && meta.len() > MAX_READ
    {
        let path = full.display().to_string();
        return (None, Some(t!("error.file_too_big", path = path).to_string()));
    }

    match fs::read(&full) {
        Ok(bytes) => (Some(bytes), None),
        Err(error) => (None, Some(format!("{}: {error}", full.display()))),
    }
}

pub(super) fn write_file(path: &str, text: &str) -> (Option<bool>, Option<String>) {
    let full = match resolve_path(path) {
        Ok(full) => full,
        Err(error) => return (None, Some(error)),
    };

    if let Some(parent) = full.parent()
        && let Err(error) = fs::create_dir_all(parent)
    {
        return (None, Some(format!("{}: {error}", parent.display())));
    }

    match fs::write(&full, text) {
        Ok(()) => (Some(true), None),
        Err(error) => (None, Some(format!("{}: {error}", full.display()))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_relative_path_resolves_against_the_working_directory() {
        let base = std::env::current_dir().expect("cwd");
        let resolved = resolve_path("nodes/assets/logo.png").expect("relative");

        assert!(resolved.is_absolute());
        assert_eq!(resolved, base.join("nodes/assets/logo.png"));
    }

    #[test]
    fn an_absolute_path_is_kept_as_is() {
        let absolute = std::env::temp_dir().join("nodera-io.txt");
        let text = absolute.to_string_lossy();

        assert_eq!(resolve_path(&text).expect("absolute"), absolute);
        assert!(resolve_path("   ").is_err());
    }

    #[test]
    fn a_missing_file_reports_the_resolved_path() {
        let (text, error) = read_file("definitely-not-there-nodera.txt");

        assert!(text.is_none());
        assert!(error.expect("error").contains("definitely-not-there-nodera.txt"));
    }

    #[test]
    fn bytes_are_read_back_untouched() {
        let dir = std::env::temp_dir().join(format!("nodera-io-bytes-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        let target = dir.join("blob.bin");
        let raw: Vec<u8> = vec![0x89, 0x50, 0x4e, 0x47, 0x00, 0xff];
        fs::write(&target, &raw).expect("write");

        let (bytes, error) = read_bytes(&target.to_string_lossy());

        assert_eq!(bytes.expect("bytes"), raw);
        assert!(error.is_none());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_write_creates_the_missing_parent_directory() {
        let dir = std::env::temp_dir().join(format!("nodera-io-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let target = dir.join("nested/box.txt");
        let (ok, error) = write_file(&target.to_string_lossy(), "hello");

        assert!(ok.is_some(), "{error:?}");
        assert_eq!(fs::read_to_string(&target).expect("written"), "hello");

        let _ = fs::remove_dir_all(&dir);
    }
}
