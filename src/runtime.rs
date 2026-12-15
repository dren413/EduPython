//! Optional built-in Python runtime.
//!
//! When built with `--features bundled-python` and the environment variable
//! `EDUPYTHON_PYTHON_ZIP` pointing to a zipped Python (with pygame), the zip
//! is embedded into the executable. On first start it is unpacked once into
//! the user's local data folder, so pupils need to install nothing.

use std::path::PathBuf;

/// The built-in interpreter, unpacking it on first use: `None` in builds
/// without an embedded runtime, otherwise its path or why it could not be
/// unpacked (shown to the pupil, so it is not a silent fallback).
#[cfg(feature = "bundled-python")]
pub fn embedded_python() -> Option<Result<PathBuf, String>> {
    Some(unpack_embedded())
}

#[cfg(not(feature = "bundled-python"))]
pub fn embedded_python() -> Option<Result<PathBuf, String>> {
    None
}

/// True when the built-in Python still has to be unpacked (first start after
/// installing or updating), so the UI can say "preparing" instead of "looking".
#[cfg(feature = "bundled-python")]
pub fn embedded_needs_unpack() -> bool {
    match embedded_paths() {
        Some(p) => !(p.marker.exists() && p.exe.exists()),
        None => false,
    }
}

#[cfg(not(feature = "bundled-python"))]
pub fn embedded_needs_unpack() -> bool {
    false
}

#[cfg(feature = "bundled-python")]
static ZIP: &[u8] = include_bytes!(env!("EDUPYTHON_PYTHON_ZIP"));

#[cfg(feature = "bundled-python")]
struct EmbeddedPaths {
    base: PathBuf,
    dir: PathBuf,
    exe: PathBuf,
    marker: PathBuf,
}

#[cfg(feature = "bundled-python")]
fn embedded_paths() -> Option<EmbeddedPaths> {
    let base = dirs::data_local_dir()?.join("EduPython");
    let dir = base.join(format!("python-{}-{}", env!("CARGO_PKG_VERSION"), ZIP.len()));
    let exe = if cfg!(windows) { dir.join("python.exe") } else { dir.join("bin").join("python3") };
    let marker = dir.join(".complete");
    Some(EmbeddedPaths { base, dir, exe, marker })
}

#[cfg(feature = "bundled-python")]
fn unpack_embedded() -> Result<PathBuf, String> {
    use std::io::Cursor;
    use std::time::{Duration, SystemTime};

    // One at a time: two detections in this process (e.g. "Check again" during
    // the first start) share the temporary folder below. The second one waits
    // and then finds the finished files.
    static UNPACKING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = UNPACKING.lock().unwrap_or_else(|e| e.into_inner());

    let EmbeddedPaths { base, dir, exe, marker } = embedded_paths().ok_or(crate::lang::t("No app-data folder"))?;
    if marker.exists() && exe.exists() {
        return Ok(exe);
    }

    // A previous release may still be open. Never delete its runtime when
    // trying a new version or running the test suite.
    if let Ok(entries) = std::fs::read_dir(&base) {
        let stale = |e: &std::fs::DirEntry| {
            let age = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok());
            age.is_none_or(|a| a > Duration::from_secs(600))
        };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if (e.path() == dir && !marker.exists() || name.starts_with("unpacking-")) && stale(&e) {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }

    let tmp = base.join(format!("unpacking-{}", std::process::id()));
    let result = (|| {
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).map_err(|e| crate::lang::tr!("could not create {}: {e}", "Impossible de créer {}. {e}", "{} konnte nicht erstellt werden: {e}", tmp.display()))?;
        let mut archive = zip::ZipArchive::new(Cursor::new(ZIP)).map_err(|e| crate::lang::tr!("damaged archive: {e}", "Archive endommagée. {e}", "Beschädigtes Archiv: {e}"))?;
        archive.extract(&tmp).map_err(|e| crate::lang::tr!("could not unpack into {}: {e}", "Impossible d’extraire les fichiers dans {}. {e}", "Entpacken in {} fehlgeschlagen: {e}", base.display()))?;
        if !tmp.join(exe.strip_prefix(&dir).unwrap()).is_file() {
            return Err(crate::lang::t("The bundled interpreter is missing.").into());
        }
        // Publish the marker and executable together, even across concurrent starts.
        std::fs::write(tmp.join(".complete"), b"ok").map_err(|e| e.to_string())?;
        // Antivirus software (e.g. Windows Defender) scans the new files and
        // locks them for a moment, so the rename can fail at first: retry.
        let mut last_err = None;
        for _ in 0..20 {
            match std::fs::rename(&tmp, &dir) {
                Ok(()) => {
                    last_err = None;
                    break;
                }
                // Another EduPython finished unpacking first.
                Err(_) if marker.exists() && exe.exists() => return Ok(()),
                Err(e) => {
                    last_err = Some(e);
                    std::thread::sleep(Duration::from_millis(500));
                }
            }
        }
        if let Some(e) = last_err {
            return Err(crate::lang::tr!("could not move the unpacked files into place (blocked by antivirus?): {e}", "Impossible de déplacer les fichiers extraits. Vérifie l’antivirus. {e}", "Die entpackten Dateien konnten nicht verschoben werden (vom Virenscanner blockiert?): {e}"));
        }
        if !exe.exists() {
            return Err(crate::lang::tr!("{} is missing after unpacking (removed by antivirus?)", "{} est introuvable après extraction. Vérifie l’antivirus.", "{} fehlt nach dem Entpacken (vom Virenscanner entfernt?)", exe.display()));
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    result.map(|()| exe)
}

/// File name of the booklet that EduPython downloads (as pupils see it in the app-data folder).
pub const BUNDLED_BOOKLET_NAME: &str = "Python reference.pdf";
/// Title shown for the downloaded booklet.
pub const BUNDLED_BOOKLET_TITLE: &str = "Python Reference Guide";

/// Where the downloaded booklet is kept: `%LOCALAPPDATA%\EduPython\booklet\`
/// (macOS: `~/Library/Application Support/EduPython/booklet/`,
/// Linux: `~/.local/share/EduPython/booklet/`).
fn booklet_cache() -> Option<PathBuf> {
    Some(booklet_dir()?.join(BUNDLED_BOOKLET_NAME))
}

/// Folder that holds the downloaded booklet and PDFs the pupil added.
pub fn booklet_dir() -> Option<PathBuf> {
    Some(dirs::data_local_dir()?.join("EduPython").join("booklet"))
}

/// Keep personal PDFs separate so a pending download of "Python reference.pdf"
/// cannot overwrite a dropped booklet with the same name.
pub fn adopt_booklet(src: &std::path::Path, managed: bool) -> Result<PathBuf, String> {
    let dir = booklet_dir().ok_or(crate::lang::t("No app-data folder"))?.join(if managed { "school" } else { "personal" });
    copy_booklet(src, &dir)
}

fn copy_booklet(src: &std::path::Path, dir: &std::path::Path) -> Result<PathBuf, String> {
    use hayro::hayro_syntax::Pdf;
    let bytes = std::fs::read(src).map_err(|e| e.to_string())?;
    let pdf = std::panic::catch_unwind(|| {
        if !bytes.starts_with(b"%PDF-") { return None; }
        Pdf::new(bytes).ok().filter(|pdf| !pdf.pages().is_empty())
    }).ok().flatten().ok_or_else(|| crate::lang::t("Choose a readable PDF with at least one page.").to_owned())?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let name = src.file_name().ok_or(crate::lang::t("No file name"))?;
    let dest = dir.join(name);
    if src != dest {
        crate::project::atomic_write(&dest, pdf.data().as_ref()).map_err(|e| e.to_string())?;
    }
    Ok(dest)
}

fn is_pdf(path: &std::path::Path) -> bool {
    use std::io::Read;
    let mut head = [0u8; 5];
    std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut head)).is_ok() && &head == b"%PDF-"
}

/// The booklet downloaded earlier, if there is one.
///
/// The booklet is not built into the program (it is not EduPython's own
/// work, and the signed exe may only contain open-source code), so EduPython
/// downloads it once from edupython.lu and keeps that copy, which then also
/// works offline.
pub fn cached_booklet() -> Option<PathBuf> {
    booklet_cache().filter(|p| is_pdf(p))
}

/// Download the booklet in the background (with the `curl` that comes with
/// Windows 10+, macOS and Linux) into the app-data folder. No personal data
/// is sent. The result arrives on the channel; the UI is repainted then.
pub fn download_booklet(ctx: eframe::egui::Context) -> std::sync::mpsc::Receiver<Result<PathBuf, String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let result = (|| {
            let path = booklet_cache().ok_or(crate::lang::t("No app-data folder"))?;
            let dir = path.parent().ok_or(crate::lang::t("No app-data folder"))?;
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            let tmp = dir.join(format!(".download-{}.tmp", std::process::id()));
            // The main site first, then the mirror.
            for url in crate::config::BOOKLET_URLS {
                let mut cmd = std::process::Command::new("curl");
                cmd.args(["-fsSL", "--retry", "1", "--connect-timeout", "15", "--max-time", "120", "-o"]).arg(&tmp).arg(url);
                crate::python::hide_window(&mut cmd);
                let Ok(out) = cmd.output() else { break };
                if out.status.success() && is_pdf(&tmp) {
                    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
                    return Ok(path);
                }
                let _ = std::fs::remove_file(&tmp);
            }
            // curl's own messages mean little to pupils.
            Err("Could not download it. Is the computer online?".to_string())
        })();
        let _ = tx.send(result);
        ctx.request_repaint();
    });
    rx
}
