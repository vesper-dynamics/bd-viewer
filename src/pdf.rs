//! Bounded local Poppler rendering. No shell, links, JavaScript or external actions.
use std::{
    fs::{self, File},
    io::Read,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};
pub const MAX_PAGE_EDGE: u32 = 3072;
fn invoke(
    program: &str,
    args: &[&std::ffi::OsStr],
    folder: &Path,
    output: &Path,
) -> Result<(), String> {
    let file = File::create(output).map_err(|e| e.to_string())?;
    // Limit renderer environment to known path and private working directory.
    let mut child = Command::new(program)
        .args(args)
        .current_dir(folder)
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", folder)
        .env("XDG_CACHE_HOME", folder)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(file)
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("PDF rendering needs Poppler {program}: {e}"))?;
    let deadline = Instant::now() + Duration::from_secs(12);
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(_)) => {
                return Err(format!(
                    "{program} could not read this PDF (possibly encrypted or damaged)"
                ));
            }
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(25)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("{program} timed out"));
            }
        }
    }
}
fn bounded(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let mut v = Vec::new();
    File::open(path)
        .map_err(|e| e.to_string())?
        .take(limit + 1)
        .read_to_end(&mut v)
        .map_err(|e| e.to_string())?;
    if v.len() as u64 > limit {
        return Err("PDF renderer output exceeds bound".into());
    }
    Ok(v)
}
pub fn render(data: &[u8], page: u32) -> Result<(u32, Vec<u8>), String> {
    if !data.starts_with(b"%PDF-") {
        return Err("Not a PDF document".into());
    }
    let tmp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let source = tmp.path().join("input.pdf");
    fs::write(&source, data).map_err(|e| e.to_string())?;
    let info = tmp.path().join("info");
    invoke("pdfinfo", &[source.as_os_str()], tmp.path(), &info)?;
    let info = String::from_utf8_lossy(&bounded(&info, 64 * 1024)?).into_owned();
    let pages = info
        .lines()
        .find_map(|l| {
            l.strip_prefix("Pages:")
                .and_then(|n| n.trim().parse::<u32>().ok())
        })
        .filter(|p| *p > 0 && *p <= 100_000)
        .ok_or("Invalid PDF page count")?;
    if !(1..=pages).contains(&page) {
        return Err("Page out of range".into());
    }
    let number = page.to_string();
    let edge = MAX_PAGE_EDGE.to_string();
    let prefix = tmp.path().join("page");
    invoke(
        "pdftoppm",
        &[
            "-f".as_ref(),
            number.as_ref(),
            "-l".as_ref(),
            number.as_ref(),
            "-singlefile".as_ref(),
            "-scale-to".as_ref(),
            edge.as_ref(),
            "-png".as_ref(),
            source.as_os_str(),
            prefix.as_os_str(),
        ],
        tmp.path(),
        &tmp.path().join("render.log"),
    )?;
    Ok((
        pages,
        bounded(&prefix.with_extension("png"), 64 * 1024 * 1024)?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn renders_two_pages_when_poppler_available() {
        if !Path::new("/usr/bin/pdfinfo").is_file() || !Path::new("/usr/bin/pdftoppm").is_file() {
            return;
        }
        let root = tempfile::tempdir().unwrap();
        let status = Command::new("/usr/bin/python3")
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("scripts/fixture"))
            .arg(root.path())
            .status()
            .unwrap();
        assert!(status.success());
        let source = fs::read(root.path().join("synthetic.pdf")).unwrap();
        let (n, first) = render(&source, 1).unwrap();
        let (_, second) = render(&source, 2).unwrap();
        assert_eq!(n, 2);
        assert_ne!(first, second);
        assert!(render(&source, 3).is_err());
        assert!(render(b"bad PDF", 1).is_err());
        assert_eq!(fs::read(root.path().join("synthetic.pdf")).unwrap(), source);
    }
}
