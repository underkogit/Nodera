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

pub(super) fn read_lines(
    path: &str,
    trim: bool,
    skip_empty: bool,
) -> (Option<Vec<String>>, Option<String>) {
    let (text, error) = read_file(path);
    let Some(text) = text else {
        return (None, error);
    };

    let lines = text
        .lines()
        .map(|line| if trim { line.trim() } else { line })
        .filter(|line| !skip_empty || !line.trim().is_empty())
        .map(str::to_owned)
        .collect();

    (Some(lines), None)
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

const MAX_SEARCH: usize = 2000;

pub(super) fn list_dir(path: &str) -> (Option<Vec<String>>, Option<String>) {
    let full = match resolve_path(path) {
        Ok(full) => full,
        Err(error) => return (None, Some(error)),
    };

    match fs::read_dir(&full) {
        Ok(entries) => {
            let mut names: Vec<String> = entries
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            (Some(names), None)
        }
        Err(error) => (None, Some(format!("{}: {error}", full.display()))),
    }
}

pub(super) fn search(root: &str, pattern: &str) -> (Option<Vec<String>>, Option<String>) {
    let full = match resolve_path(root) {
        Ok(full) => full,
        Err(error) => return (None, Some(error)),
    };

    if !full.is_dir() {
        return (None, Some(format!("{}: not a directory", full.display())));
    }

    let needle = pattern.trim().to_lowercase();
    let mut found = Vec::new();
    let mut walk = vec![full.clone()];

    while let Some(dir) = walk.pop() {
        if found.len() >= MAX_SEARCH {
            break;
        }

        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };

        let mut paths: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
        paths.sort();

        for path in paths {
            if path.is_dir() {
                walk.push(path);
                continue;
            }

            let name = path.file_name().map(|name| name.to_string_lossy().to_lowercase());

            if name.is_some_and(|name| name.contains(&needle)) {
                found.push(path.to_string_lossy().into_owned());
            }
        }
    }

    found.sort();
    (Some(found), None)
}

pub(super) fn make_dir(path: &str) -> (Option<bool>, Option<String>) {
    let full = match resolve_path(path) {
        Ok(full) => full,
        Err(error) => return (None, Some(error)),
    };

    match fs::create_dir_all(&full) {
        Ok(()) => (Some(true), None),
        Err(error) => (None, Some(format!("{}: {error}", full.display()))),
    }
}

pub(super) fn remove_file(path: &str) -> (Option<bool>, Option<String>) {
    let full = match resolve_path(path) {
        Ok(full) => full,
        Err(error) => return (None, Some(error)),
    };

    if !full.is_file() {
        return (None, Some(format!("{}: not a file", full.display())));
    }

    match fs::remove_file(&full) {
        Ok(()) => (Some(true), None),
        Err(error) => (None, Some(format!("{}: {error}", full.display()))),
    }
}

pub(super) fn remove_dir(path: &str) -> (Option<bool>, Option<String>) {
    let full = match resolve_path(path) {
        Ok(full) => full,
        Err(error) => return (None, Some(error)),
    };

    if !full.is_dir() {
        return (None, Some(format!("{}: not a directory", full.display())));
    }

    match fs::remove_dir_all(&full) {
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
    fn lines_are_split_on_every_kind_of_ending() {
        let dir = std::env::temp_dir().join(format!("nodera-io-lines-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        let target = dir.join("lines.txt");
        fs::write(&target, "alpha\r\nbeta\n\ngamma\r\n").expect("write");
        let path = target.to_string_lossy();

        let (lines, error) = read_lines(&path, false, false);
        assert!(error.is_none());
        assert_eq!(
            lines.expect("lines"),
            vec!["alpha", "beta", "", "gamma"]
        );

        let (lines, _) = read_lines(&path, false, true);
        assert_eq!(lines.expect("lines"), vec!["alpha", "beta", "gamma"]);

        fs::write(&target, "  a  \n b\n").expect("write");
        let (lines, _) = read_lines(&path, true, false);
        assert_eq!(lines.expect("lines"), vec!["a", "b"]);

        let (lines, error) = read_lines("definitely-not-there-nodera.txt", false, false);
        assert!(lines.is_none());
        assert!(error.expect("error").contains("definitely-not-there"));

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

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nodera-fs-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sub")).expect("dir");
        fs::write(dir.join("alpha.txt"), "a").expect("alpha");
        fs::write(dir.join("sub/beta.bin"), "b").expect("beta");
        dir
    }

    #[test]
    fn a_directory_lists_its_sorted_entries() {
        let dir = scratch("list");
        let (names, error) = list_dir(&dir.to_string_lossy());

        assert!(error.is_none());
        assert_eq!(names.expect("names"), vec!["alpha.txt", "sub"]);

        let (names, error) = list_dir("definitely-not-there-nodera");
        assert!(names.is_none());
        assert!(error.expect("error").contains("definitely-not-there"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_search_finds_files_by_name_case_insensitively() {
        let dir = scratch("search");
        let (found, error) = search(&dir.to_string_lossy(), "ALPHA");

        assert!(error.is_none());
        let found = found.expect("found");
        assert_eq!(found.len(), 1);
        assert!(found[0].ends_with("alpha.txt"), "{found:?}");

        let (found, _) = search(&dir.to_string_lossy(), ".bin");
        assert_eq!(found.expect("found").len(), 1);

        let (found, error) = search(&dir.to_string_lossy(), "");
        assert_eq!(found.expect("all").len(), 2);
        assert!(error.is_none());

        let (found, error) = search("definitely-not-there-nodera", "x");
        assert!(found.is_none());
        assert!(error.expect("error").contains("not a directory"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn directories_are_created_and_removed() {
        let dir = scratch("dir");
        let target = dir.join("deep/nested");

        let (ok, error) = make_dir(&target.to_string_lossy());
        assert_eq!(ok, Some(true), "{error:?}");
        assert!(target.is_dir());

        let (ok, error) = make_dir(&target.to_string_lossy());
        assert_eq!(ok, Some(true), "{error:?}");

        let (ok, error) = remove_dir(&target.to_string_lossy());
        assert_eq!(ok, Some(true), "{error:?}");
        assert!(!target.exists());

        let (ok, error) = remove_dir(&target.to_string_lossy());
        assert!(ok.is_none());
        assert!(error.expect("error").contains("not a directory"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_existing_files_are_deleted() {
        let dir = scratch("file");
        let target = dir.join("alpha.txt");

        let (ok, error) = remove_file(&target.to_string_lossy());
        assert_eq!(ok, Some(true), "{error:?}");
        assert!(!target.exists());

        let (ok, error) = remove_file(&target.to_string_lossy());
        assert!(ok.is_none());
        assert!(error.expect("error").contains("not a file"));

        let _ = fs::remove_dir_all(&dir);
    }
}
