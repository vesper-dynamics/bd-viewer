//! Browse only the immediate folder, using raw OS paths, without following links.
use std::{
    fs,
    path::{Path, PathBuf},
};
pub fn supported(path: &Path) -> bool {
    matches!(
        extension(path).as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "pdf"
    )
}
pub fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}
pub fn discover(path: &Path) -> Result<(Vec<PathBuf>, usize), String> {
    let metadata = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if metadata.file_type().is_symlink() {
        return Err("Choose a regular file or folder, not a symbolic link".into());
    }
    let directory = metadata.is_dir();
    let folder = if directory {
        path
    } else {
        path.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
    };
    let mut found = Vec::new();
    for (index, entry) in fs::read_dir(folder).map_err(|e| e.to_string())?.enumerate() {
        if index >= 200_000 {
            return Err("Folder exceeds 200,000 entries; open a specific smaller folder".into());
        }
        let Ok(entry) = entry else { continue };
        if entry.file_type().is_ok_and(|t| t.is_file()) && supported(&entry.path()) {
            found.push(entry.path());
        }
    }
    found.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    if found.is_empty() {
        return Err("No supported images or PDFs in this folder".into());
    }
    let selected = if directory {
        0
    } else {
        found
            .iter()
            .position(|p| p.file_name() == path.file_name())
            .ok_or("Not a supported regular file")?
    };
    Ok((found, selected))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_orders_and_skips_links() {
        let root = tempfile::tempdir().unwrap();
        for name in ["z.JPG", "a.pdf", "b.txt", "c.gif"] {
            fs::write(root.path().join(name), b"fixture").unwrap();
        }
        std::os::unix::fs::symlink(root.path().join("z.JPG"), root.path().join("link.png"))
            .unwrap();
        let (files, index) = discover(&root.path().join("c.gif")).unwrap();
        assert_eq!(files.len(), 3);
        assert_eq!(index, 1);
        assert_eq!(files[0].file_name().unwrap(), "a.pdf");
        assert!(discover(&root.path().join("link.png")).is_err());
        std::os::unix::fs::symlink(root.path(), root.path().join("linked-folder")).unwrap();
        assert!(discover(&root.path().join("linked-folder")).is_err());
    }
}
