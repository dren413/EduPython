//! Build a stand-alone program (a Windows `.exe`) from a Python file with
//! Nuitka, e.g. so a teacher can put a playable version of the exam game in
//! the pupils' exam folder.
//!
//! Compiling is for distribution. Keep confidential solutions out of demos.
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
    if cfg!(windows) { crate::lang::t("Build .exe…") } else { crate::lang::t("Build Program…") }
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

/// A Nuitka plugin that runs before the pupil's code: at the end of the
/// program (also after an error) the console window waits for Enter.
/// Otherwise a double-clicked console program closes its window at once and
/// the pupil never sees the last output. Only on Windows: a Terminal on
/// macOS / Linux stays open anyway. The pupil's code and its line numbers
/// stay as they are.
const PAUSE_PLUGIN: &str = r#"from nuitka.plugins.PluginBase import NuitkaPluginBase

PAUSE = """
def _edupython_pause():
    import sys
    if sys.platform == "win32":
        try:
            sys.stdout.flush()
            input("\\nPress Enter to close this window...")
        except BaseException:
            pass
__import__("atexit").register(_edupython_pause)
del _edupython_pause
"""


class EduPythonPause(NuitkaPluginBase):
    plugin_name = "edupython-pause"
    plugin_desc = "Keeps the console window open at the end of the program."

    @staticmethod
    def isAlwaysEnabled():
        return True

    def createPreModuleLoadCode(self, module):
        if module.getFullName() == "__main__":
            return PAUSE, "EduPython: wait for Enter before the console window closes."
"#;

/// Create the work folder (empty) and, for console programs, the pause
/// plugin in it. Returns the plugin's path.
pub fn prepare(work: &Path, console: bool) -> Result<Option<PathBuf>, String> {
    let _ = std::fs::remove_dir_all(work);
    std::fs::create_dir_all(work).map_err(|e| crate::lang::tr!("Could not create {}: {e}", "Impossible de créer {}. {e}", "{} konnte nicht erstellt werden: {e}", work.display()))?;
    if !console {
        return Ok(None);
    }
    let plugin = work.join("edupython_pause.py");
    let prompt = "Press Enter to close this window...";
    std::fs::write(&plugin, PAUSE_PLUGIN.replace(prompt, crate::lang::t(prompt))).map_err(|e| crate::lang::tr!("Could not write {}: {e}", "Impossible d’écrire dans {}. {e}", "{} konnte nicht geschrieben werden: {e}", plugin.display()))?;
    Ok(Some(plugin))
}

/// Arguments for `python -m nuitka`: one file, written to `out_dir/name`.
/// Imported project files are followed and compiled in as well.
pub fn nuitka_args(script: &str, out_dir: &Path, name: &str, console: bool, source: &str, plugin: Option<&Path>) -> Vec<String> {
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
        // The runtime DLLs the program needs come from EduPython's Python
        // folder and are always included. Without this, Nuitka warns that it
        // found no Visual Studio to take extra copies from, which only worries.
        args.push("--include-windows-runtime-dlls=no".into());
    }
    if imports(source, "tkinter") {
        args.push("--enable-plugin=tk-inter".into());
    }
    if let Some(plugin) = plugin {
        args.push(format!("--user-plugin={}", plugin.display()));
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
        return Err(crate::lang::tr!("Nuitka finished, but {name} was not created.", "Nuitka a terminé sans créer {name}.", "Nuitka ist fertig, aber {name} wurde nicht erstellt."));
    }
    // A rename fails across drives (temp folder on C:, exam folder on a share).
    let moved = std::fs::rename(&built, dest).or_else(|_| {
        let temp = tempfile::NamedTempFile::new_in(dest.parent().unwrap_or(Path::new(".")))?;
        std::fs::copy(&built, temp.path())?;
        temp.as_file().sync_all()?;
        temp.persist(dest).map(|_| ()).map_err(|e| e.error)
    });
    let _ = std::fs::remove_dir_all(work);
    moved.map_err(|e| crate::lang::tr!("Could not save {}: {e} (is it still running?)", "Impossible d’enregistrer {}. {e} Le programme est-il encore en cours ?", "{} konnte nicht gespeichert werden: {e} (läuft das Programm noch?)", dest.display()))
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
        let args = nuitka_args("pong.py", Path::new("/tmp/w"), "pong", false, "import pygame\n", None);
        assert_eq!(&args[..3], ["-m", "nuitka", "--onefile"]);
        assert!(args.contains(&"--output-filename=pong".to_string()));
        assert!(args.contains(&format!("--output-dir={}", Path::new("/tmp/w").display())));
        assert_eq!(args.last().unwrap(), "pong.py");
        assert!(!args.iter().any(|a| a.contains("tk-inter") || a.contains("--user-plugin")));
        let tk = nuitka_args("gui.py", Path::new("/tmp/w"), "gui", false, "import tkinter as tk\n", None);
        assert!(tk.contains(&"--enable-plugin=tk-inter".to_string()));
        let ci = nuitka_args("ages.py", Path::new("/tmp/w"), "ages", true, "input()\n", Some(Path::new("/tmp/w/p.py")));
        assert!(ci.contains(&format!("--user-plugin={}", Path::new("/tmp/w/p.py").display())));
        assert_eq!(ci.last().unwrap(), "ages.py", "the script stays last");
    }

    #[test]
    fn console_programs_get_the_pause_plugin() {
        let work = std::env::temp_dir().join(format!("edupython-prepare-test-{}", std::process::id()));
        let plugin = prepare(&work, true).unwrap().unwrap();
        let text = std::fs::read_to_string(&plugin).unwrap();
        assert!(text.contains("class EduPythonPause(NuitkaPluginBase)"));
        assert!(text.contains(r#"input("\\nPress Enter"#), "Python must see \\n inside the inner string");
        assert_eq!(prepare(&work, false).unwrap(), None);
        assert!(!plugin.exists(), "the work folder starts empty");
        let _ = std::fs::remove_dir_all(&work);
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
