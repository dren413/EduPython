//! Build a stand-alone program (a Windows `.exe`) from a Python file with
//! Nuitka, e.g. so a teacher can put a playable version of the exam game in
//! the pupils' exam folder.
//!
//! Nuitka compiles the code to C, so the pupils cannot read the solution
//! back out of the `.exe` (unlike PyInstaller, which ships `.pyc` files).
//! It only builds for the system it runs on: an `.exe` needs Windows.

use std::path::{Path, PathBuf};

/// Name of the built program, e.g. `pong.exe` on Windows, `pong` elsewhere.
pub fn program_name(script: &Path) -> String {
    let stem = script.file_stem().unwrap_or_default().to_string_lossy();
    if cfg!(windows) { format!("{stem}.exe") } else { stem.into_owned() }
}

/// Menu entry: on Windows it builds an `.exe`, elsewhere a program for this
/// system (which pupils on Windows cannot use).
pub fn menu_label() -> &'static str {
    if cfg!(windows) { "Build .exe…" } else { "Build Program…" }
}

/// True if the program reads the keyboard in the console (`input()`), so its
/// `.exe` needs a console window. pygame and tkinter programs have their own
/// window, so the black console would only be in the way.
pub fn needs_console(source: &str) -> bool {
    let has_window = imports(source, "pygame") || imports(source, "tkinter");
    !has_window || source.contains("input(")
}

/// Does the code import `module` (`import x`, `import a, x`, `from x import …`)?
fn imports(source: &str, module: &str) -> bool {
    source.lines().map(str::trim_start).any(|l| {
        let names = if let Some(rest) = l.strip_prefix("import ") {
            rest
        } else if let Some(rest) = l.strip_prefix("from ") {
            rest.split_whitespace().next().unwrap_or("")
        } else {
            return false;
        };
        names.split(',').any(|n| {
            let n = n.split_whitespace().next().unwrap_or("");
            n == module || n.starts_with(&format!("{module}."))
        })
    })
}

/// Arguments for `python -m nuitka`: one file, written to `out_dir/name`.
/// Imported project files are followed and compiled in as well.
pub fn nuitka_args(script: &str, out_dir: &Path, name: &str, console: bool, source: &str) -> Vec<String> {
    let mut args: Vec<String> = [
        "-m",
        "nuitka",
        "--onefile",
        // On Windows the first build downloads a C compiler (MinGW64) if
        // there is none; without this Nuitka would wait for a "yes".
        "--assume-yes-for-downloads",
        "--remove-output",
        "--no-progressbar",
    ]
    .map(String::from)
    .into();
    args.push(format!("--output-dir={}", out_dir.display()));
    args.push(format!("--output-filename={name}"));
    if cfg!(windows) {
        // "attach": no console window when double-clicked, but print()
        // still shows when it is started from a command prompt.
        args.push(format!("--windows-console-mode={}", if console { "force" } else { "attach" }));
    }
    if imports(source, "tkinter") {
        args.push("--enable-plugin=tk-inter".into());
    }
    args.push(script.into());
    args
}

/// A fresh folder for Nuitka to work in, outside the pupil's folder (it
/// writes large build folders; OneDrive would try to sync them).
pub fn work_dir() -> PathBuf {
    std::env::temp_dir().join(format!("edupython-build-{}", std::process::id()))
}

/// Move the built program from the work folder to where the user wants it.
pub fn finish(work: &Path, name: &str, dest: &Path) -> Result<(), String> {
    let built = work.join(name);
    if !built.is_file() {
        return Err(format!("Nuitka finished, but {name} was not created."));
    }
    let _ = std::fs::remove_file(dest);
    // A rename fails across drives (temp folder on C:, exam folder on a share).
    let moved = std::fs::rename(&built, dest).or_else(|_| std::fs::copy(&built, dest).map(|_| ()));
    let _ = std::fs::remove_dir_all(work);
    moved.map_err(|e| format!("Could not save {}: {e} (is it still running?)", dest.display()))
}

/// Show the file in Explorer / Finder (Linux: open its folder).
pub fn reveal(path: &Path) {
    let mut cmd;
    if cfg!(windows) {
        cmd = std::process::Command::new("explorer");
        cmd.arg(format!("/select,{}", path.display()));
    } else if cfg!(target_os = "macos") {
        cmd = std::process::Command::new("open");
        cmd.arg("-R").arg(path);
    } else {
        cmd = std::process::Command::new("xdg-open");
        cmd.arg(path.parent().unwrap_or(Path::new(".")));
    }
    let _ = cmd.spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn games_get_no_console_but_input_programs_do() {
        assert!(!needs_console("import pygame, sys\nfrom pygame.locals import *\n"));
        assert!(!needs_console("import sys, pygame\n"));
        assert!(!needs_console("from tkinter import *\n"));
        assert!(needs_console("name = input('Name? ')\nprint(name)\n"));
        assert!(needs_console("import pygame\nn = int(input('Level? '))\n"));
        // Only real imports count, not names that merely start alike.
        assert!(needs_console("import pygamex\n# import pygame\n"));
    }

    #[test]
    fn nuitka_gets_one_file_and_the_output_name() {
        let args = nuitka_args("pong.py", Path::new("/tmp/w"), "pong", true, "import pygame\n");
        assert_eq!(&args[..3], ["-m", "nuitka", "--onefile"]);
        assert!(args.contains(&"--output-filename=pong".to_string()));
        assert!(args.contains(&format!("--output-dir={}", Path::new("/tmp/w").display())));
        assert_eq!(args.last().unwrap(), "pong.py");
        assert!(!args.iter().any(|a| a.contains("tk-inter")));
        let tk = nuitka_args("gui.py", Path::new("/tmp/w"), "gui", false, "import tkinter as tk\n");
        assert!(tk.contains(&"--enable-plugin=tk-inter".to_string()));
    }

    #[test]
    fn program_is_named_after_the_file() {
        let name = program_name(Path::new("/x/Ex_5_19_pong.py"));
        assert_eq!(name, if cfg!(windows) { "Ex_5_19_pong.exe" } else { "Ex_5_19_pong" });
    }

    #[test]
    fn finish_moves_the_program_and_cleans_up() {
        let base = std::env::temp_dir().join(format!("edupython-finish-test-{}", std::process::id()));
        let work = base.join("work");
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(work.join("game"), b"bin").unwrap();
        let dest = base.join("game-out");
        finish(&work, "game", &dest).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), b"bin");
        assert!(!work.exists());
        assert!(finish(&work, "game", &dest).is_err(), "nothing built");
        let _ = std::fs::remove_dir_all(&base);
    }
}
