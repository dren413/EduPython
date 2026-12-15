#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod assignment;
mod recovery;
mod booklet;
mod build_exe;
mod config;
mod console;
mod editor;
mod highlight;
mod icons;
mod lang;
mod open_files;
mod project;
mod print;
mod python;
mod runtime;
mod settings;
mod uml;

use std::ffi::OsString;
use std::path::PathBuf;

fn main() -> eframe::Result {
    install_crash_log();
    let icon = eframe::icon_data::from_png_bytes(app::ICON_PNG).ok();
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("EduPython")
        // Linux: matches StartupWMClass in the .desktop file (icon in the dock).
        .with_app_id("edupython")
        .with_inner_size([1360.0, 860.0])
        .with_min_inner_size([800.0, 500.0]);
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    let args = Args::parse(std::env::args_os().skip(1));
    open_files::push(args.files.iter().filter_map(|f| std::path::absolute(f).ok()));
    open_files::install();
    eframe::run_native("EduPython", options, Box::new(move |cc| Ok(Box::new(app::EduPythonApp::new(cc, args.project, args.config, args.booklet)))))
}

/// Release builds have no console on Windows, so a panic would vanish
/// silently. Write it to `%LOCALAPPDATA%\\EduPython\\crash.log` (macOS:
/// `~/Library/Application Support/EduPython/crash.log`) and tell the pupil.
fn install_crash_log() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        default(info);
        let msg = format!(
            "EduPython {} crashed ({}):\n{info}\n\n{}\n",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::backtrace::Backtrace::force_capture()
        );
        let path = dirs::data_local_dir().map(|d| d.join("EduPython").join("crash.log"));
        let written = path.as_ref().is_some_and(|p| {
            let _ = std::fs::create_dir_all(p.parent().unwrap_or(p));
            std::fs::write(p, &msg).is_ok()
        });
        let where_ = match (&path, written) {
            (Some(p), true) => lang::tr!("\n\nDetails were saved to:\n{}", "\n\nLes détails sont enregistrés dans :\n{}", "\n\nDetails wurden gespeichert in:\n{}", p.display()),
            _ => String::new(),
        };
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title(lang::t("EduPython crashed"))
            .set_description(format!("{}\n\n{info}{where_}", lang::t("Sorry, EduPython hit an error and has to close.")))
            .show();
    }));
}

/// Command line: `EduPython.exe [--config <edupython.ini>] [--booklet <pdf>] [project folder] [file.py …]`.
/// `--config=<file>` and `--booklet=<pdf>` also work. Useful in a Start-menu
/// shortcut, so the exe can be replaced on update while the ini and the
/// booklet stay where IT put them.
#[derive(Debug, Default, PartialEq)]
struct Args {
    project: Option<PathBuf>,
    config: Option<PathBuf>,
    booklet: Option<PathBuf>,
    /// Python files ("Open with EduPython").
    files: Vec<PathBuf>,
}

impl Args {
    fn parse(args: impl IntoIterator<Item = OsString>) -> Self {
        let mut out = Self::default();
        let mut it = args.into_iter();
        while let Some(a) = it.next() {
            let s = a.to_string_lossy();
            if let Some(v) = ["--config=", "-config=", "/config="].iter().find_map(|p| s.strip_prefix(p)) {
                out.config = Some(PathBuf::from(v));
            } else if matches!(s.as_ref(), "--config" | "-config" | "/config" | "-c") {
                out.config = it.next().map(PathBuf::from);
            } else if let Some(v) = ["--booklet=", "-booklet=", "/booklet="].iter().find_map(|p| s.strip_prefix(p)) {
                out.booklet = Some(PathBuf::from(v));
            } else if matches!(s.as_ref(), "--booklet" | "-booklet" | "/booklet" | "-b") {
                out.booklet = it.next().map(PathBuf::from);
            } else if s.to_ascii_lowercase().ends_with(".py") && !std::path::Path::new(&a).is_dir() {
                out.files.push(PathBuf::from(a));
            } else if out.project.is_none() {
                out.project = Some(PathBuf::from(a));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(v: &[&str]) -> Args {
        Args::parse(v.iter().map(OsString::from))
    }

    #[test]
    fn command_line() {
        assert_eq!(parse(&[]), Args::default());
        assert_eq!(parse(&["proj"]), Args { project: Some("proj".into()), ..Args::default() });
        assert_eq!(parse(&["--config", "S:\\a.ini", "proj"]), Args { project: Some("proj".into()), config: Some("S:\\a.ini".into()), ..Args::default() });
        assert_eq!(parse(&["proj", "--config=x.ini"]), Args { project: Some("proj".into()), config: Some("x.ini".into()), ..Args::default() });
        assert_eq!(parse(&["/config", "x.ini"]).config, Some("x.ini".into()));
        let a = parse(&["--config", "x.ini", "--booklet", "S:\\Python reference.pdf", "proj"]);
        assert_eq!(a, Args { project: Some("proj".into()), config: Some("x.ini".into()), booklet: Some("S:\\Python reference.pdf".into()), ..Args::default() });
        let a = parse(&["a b.py", "proj", "C.PY"]);
        assert_eq!(a, Args { project: Some("proj".into()), files: vec!["a b.py".into(), "C.PY".into()], ..Args::default() });
        assert_eq!(parse(&["--booklet=b.pdf"]).booklet, Some("b.pdf".into()));
    }
}
