//! School configuration: an optional `edupython.ini` installed by IT.
//!
//! EduPython looks for it (first match wins) in:
//! 0. the file given on the command line: `EduPython.exe --config <file>`
//!    (handy in a Start-menu shortcut, so the ini can live anywhere)
//! 1. the file named by the environment variable `EDUPYTHON_CONFIG`
//! 2. the folder of the program (`EduPython.exe`)
//! 3. macOS: the folder that contains `EduPython.app`, then `Contents/Resources`
//! 4. a system folder: `%ProgramData%\EduPython` (Windows) or
//!    `/Library/Application Support/EduPython` (macOS)
//! 5. the user's own ini in the app-data folder (`%LOCALAPPDATA%\EduPython`,
//!    `~/Library/Application Support/EduPython`, `~/.local/share/EduPython`).
//!    EduPython creates it on first start with open defaults (pupils may pick
//!    Python and install packages), so at home no ini has to be set up, and
//!    any school ini above overrides it.
//!
//! Relative paths inside the ini are relative to the ini's own folder, and
//! `%VAR%` / `$VAR` / `~` are expanded. See `packaging/edupython.example.ini`.
//!
//! Without an ini, a `booklet.pdf` in one of these folders is still shown.

use std::path::{Path, PathBuf};

pub const INI_NAME: &str = "edupython.ini";
pub const DEFAULT_BOOKLET: &str = "booklet.pdf";
/// Where pupils can download the booklet when none is installed.
pub const BOOKLET_URL: &str = "https://edupython.lu/Python%20reference.pdf";
/// Tried in this order when EduPython downloads the booklet itself.
pub const BOOKLET_URLS: [&str; 2] = [BOOKLET_URL, "https://www.gashi.lu/edupython/Python%20reference.pdf"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EditorConfig {
    pub live_syntax_check: bool,
    pub matching_brackets: bool,
    pub indentation_guides: bool,
    pub highlight_current_line: bool,
    pub highlight_occurrences: bool,
}

impl Default for EditorConfig {
    fn default() -> Self {
        Self {
            live_syntax_check: true,
            matching_brackets: true,
            indentation_guides: true,
            highlight_current_line: true,
            highlight_occurrences: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SchoolConfig {
    pub editor: EditorConfig,
    /// The ini file that was loaded (`None` = no ini, built-in defaults).
    pub source: Option<PathBuf>,
    pub managed: bool,
    pub setup_error: Option<String>,
    pub booklet_error: Option<String>,
    pub allow_downloads: bool,
    pub allow_build: bool,
    pub remember_recent: bool,
    pub recovery_days: u32,
    pub profile: String,
    pub identified_print: bool,
    pub edition: String,
    pub booklet_sha256: String,
    /// Interpreters to try first, in order.
    pub python_paths: Vec<String>,
    /// Search the computer for Python when none of `python_paths` work.
    pub fallback_search: bool,
    /// Pupils may pick another interpreter in the app.
    pub allow_change: bool,
    /// Pupils may install packages with pip from the app.
    pub allow_install: bool,
    /// Extra folders added to `PYTHONPATH`.
    pub packages_path: Vec<PathBuf>,
    /// Packages that should be importable (checked and shown in the app).
    pub packages: Vec<String>,
    /// The booklet PDF, if one was found.
    pub booklet: Option<PathBuf>,
    /// Name shown for the booklet.
    pub booklet_title: String,
    /// Show file paths (interpreter, package folders, the ini) to pupils.
    pub show_paths: bool,
    /// Interface language until the user picks one (`None`: English).
    pub language: Option<crate::lang::Lang>,
    /// Folder offered for new projects and in "Open Project" (e.g. `H:\Documents`).
    pub projects_folder: Option<PathBuf>,
}

impl Default for SchoolConfig {
    fn default() -> Self {
        Self {
            editor: EditorConfig::default(),
            source: None,
            managed: false,
            setup_error: None,
            booklet_error: None,
            allow_downloads: true,
            allow_build: true,
            remember_recent: true,
            recovery_days: 7,
            profile: "auto".into(),
            identified_print: false,
            edition: String::new(),
            booklet_sha256: String::new(),
            python_paths: Vec::new(),
            fallback_search: true,
            allow_change: true,
            allow_install: true,
            packages_path: Vec::new(),
            packages: vec!["pygame".into()],
            booklet: None,
            booklet_title: "Booklet".into(),
            show_paths: true,
            language: None,
            projects_folder: None,
        }
    }
}

impl SchoolConfig {
    /// Exams and a SHA-256 digest require one exact booklet.
    fn exact_booklet(&self) -> bool {
        self.profile == "exam" || !self.booklet_sha256.is_empty()
    }

    /// The required booklet is missing or wrong, so no other one may be shown.
    /// Elsewhere the booklet is only an aid: a missing one is just a warning.
    pub fn booklet_blocked(&self) -> bool {
        self.booklet_error.is_some() && self.exact_booklet()
    }

    /// A downloaded or personally chosen PDF can be replaced, also when the
    /// configured one is missing. An available school or command-line PDF stays.
    pub fn can_choose_booklet(&self) -> bool {
        self.setup_error.is_none() && self.booklet.is_none() && !self.exact_booklet()
    }

    /// Find and load the configuration for this computer. `explicit` is the
    /// ini given with `--config` on the command line (tried first).
    pub fn load(explicit: Option<&Path>) -> Self {
        let requested = explicit.map(Path::to_path_buf).or_else(|| std::env::var_os("EDUPYTHON_CONFIG").map(PathBuf::from));
        let dirs = search_dirs();
        let requested = requested.map(|p| PathBuf::from(expand_vars(&p.to_string_lossy())))
            .map(|p| if p.is_dir() { p.join(INI_NAME) } else { p });
        let mandatory = requested.is_some();
        let ini = requested.or_else(|| dirs.iter().map(|d| d.join(INI_NAME)).find(|p| p.try_exists().unwrap_or(true)));
        let mut cfg = if let Some(path) = ini {
            let managed = mandatory || Some(path.clone()) != user_dir().map(|d| d.join(INI_NAME));
            Self::read_settings(&path, managed)
        } else {
            ensure_user_ini();
            Self { source: user_dir().map(|d| d.join(INI_NAME)), ..Self::default() }
        };
        if cfg.booklet.is_none() && !cfg.booklet_blocked() && cfg.setup_error.is_none() {
            cfg.booklet = dirs.iter().filter(|d| !cfg.managed || Some(*d) != user_dir().as_ref())
                .map(|d| d.join(DEFAULT_BOOKLET)).find(|p| p.is_file());
        }
        cfg
    }

    fn read_settings(path: &Path, managed: bool) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) if !managed || text.trim_start_matches('\u{feff}').lines().any(|l|
                matches!(l.trim().to_ascii_lowercase().as_str(), "[python]" | "[school]" | "[display]" | "[editor]" | "[booklet]" | "[projects]")) => {
                let mut cfg = Self::parse(text.trim_start_matches('\u{feff}'), path);
                cfg.managed = managed;
                cfg
            }
            _ => Self {
                source: Some(path.to_owned()), managed, allow_change: false, allow_install: false,
                allow_build: false, allow_downloads: false, show_paths: false,
                remember_recent: false, recovery_days: 0,
                setup_error: Some("Settings unavailable. You can still edit and save. Check the school connection and retry, or ask your teacher.".into()),
                ..Self::default()
            },
        }
    }

    pub fn apply_booklet_override(&mut self, path: Option<&Path>) {
        if let Some(path) = path {
            let path = PathBuf::from(expand_vars(&path.to_string_lossy()));
            if path.is_file() {
                self.booklet_title = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                self.booklet = Some(path);
                self.booklet_error = None;
            } else {
                // Outside exams, the booklet from the ini (if any) is still useful.
                if self.exact_booklet() { self.booklet = None; }
                self.booklet_error = Some("The requested booklet is unavailable. Reconnect and retry.".into());
            }
        }
        if !self.booklet_sha256.is_empty() {
            use sha2::{Digest,Sha256};
            let digest = self.booklet.as_ref().and_then(|path|std::fs::read(path).ok())
                .map(|data|format!("{:x}", Sha256::digest(data)));
            if digest.as_deref() != Some(self.booklet_sha256.as_str()) {
                self.booklet_error = Some("The booklet does not match the edition approved by your school. Please tell your teacher.".into());
            }
        }
        if self.profile == "exam" && self.booklet.is_none() {
            self.booklet_error = Some("The exam booklet is unavailable. Please tell your teacher.".into());
        }
    }

    /// Parse ini text. `path` is the ini file (relative paths are resolved
    /// against its folder). Unknown keys are ignored.
    pub fn parse(text: &str, path: &Path) -> Self {
        let base = path.parent().map(Path::to_path_buf).unwrap_or_default();
        let mut cfg = Self {
            source: Some(path.to_path_buf()),
            // Managed computers are locked down unless the ini says otherwise.
            allow_change: false,
            allow_install: false,
            ..Self::default()
        };
        let mut live = None;
        let mut packages_set = false;
        let mut section = String::new();
        for raw in text.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                section = line[1..line.len() - 1].trim().to_ascii_lowercase();
                continue;
            }
            let Some((key, value)) = line.split_once('=') else { continue };
            let key = key.trim().to_ascii_lowercase();
            let value = strip_quotes(value.trim());
            match (section.as_str(), key.as_str()) {
                ("python", k) if k == "path" || k.starts_with("path") && k[4..].chars().all(|c| c.is_ascii_digit()) => {
                    if !value.is_empty() {
                        cfg.python_paths.push(resolve_command(value, &base));
                    }
                }
                ("editor", "live_syntax_check") => live = Some(parse_bool(value, false)),
                ("editor", "matching_brackets") => cfg.editor.matching_brackets = parse_bool(value, true),
                ("editor", "indentation_guides") => cfg.editor.indentation_guides = parse_bool(value, true),
                ("editor", "highlight_current_line") => cfg.editor.highlight_current_line = parse_bool(value, true),
                ("editor", "highlight_occurrences") => cfg.editor.highlight_occurrences = parse_bool(value, true),
                ("python", "fallback_search") => cfg.fallback_search = parse_bool(value, cfg.fallback_search),
                ("python", "allow_change") => cfg.allow_change = parse_bool(value, cfg.allow_change),
                ("python", "allow_install") => cfg.allow_install = parse_bool(value, cfg.allow_install),
                ("python", "packages_path") => {
                    cfg.packages_path.extend(split_list(value, ';').map(|p| resolve_path(p, &base)));
                }
                ("python", "packages") => {
                    if !packages_set {
                        cfg.packages.clear();
                        packages_set = true;
                    }
                    for p in split_list(value, ',') {
                        if !cfg.packages.iter().any(|x| x == p) {
                            cfg.packages.push(p.to_string());
                        }
                    }
                }
                ("booklet", "file") if !value.is_empty() => {
                    let p = resolve_path(value, &base);
                    cfg.booklet = p.is_file().then_some(p);
                    cfg.booklet_error = cfg.booklet.is_none().then(|| "The configured booklet is unavailable. Reconnect and retry.".into());
                }
                ("booklet", "title") if !value.is_empty() => cfg.booklet_title = value.to_string(),
                ("booklet", "sha256") => cfg.booklet_sha256 = value.to_ascii_lowercase(),
                ("booklet", "edition") => cfg.edition = value.to_string(),
                ("school", "allow_downloads") => cfg.allow_downloads = parse_bool(value, false),
                ("school", "allow_build") => cfg.allow_build = parse_bool(value, false),
                ("school", "remember_recent") => cfg.remember_recent = parse_bool(value, false),
                ("school", "identified_print") => cfg.identified_print = parse_bool(value, false),
                ("school", "recovery_days") => cfg.recovery_days = value.parse::<u32>().unwrap_or(0).min(30),
                ("school", "profile") => cfg.profile = value.to_ascii_lowercase(),
                ("display", "language") => cfg.language = crate::lang::Lang::parse(value),
                ("display", "show_paths") => cfg.show_paths = parse_bool(value, cfg.show_paths),
                ("projects", "folder") if !value.is_empty() => cfg.projects_folder = Some(resolve_path(value, &base)),
                _ => {}
            }
        }
        if !matches!(cfg.profile.as_str(), "auto" | "beginner" | "advanced" | "exam") {
            cfg.setup_error = Some("Unknown school profile. Check the school settings.".into());
        }
        cfg.editor.live_syntax_check = live.unwrap_or(cfg.profile != "exam");
        if cfg.profile == "exam" || cfg.setup_error.is_some() {
            cfg.allow_change = false;
            cfg.allow_downloads = false;
            cfg.allow_build = false;
            cfg.remember_recent = false;
            cfg.recovery_days = 0;
        }
        if !cfg.allow_downloads {
            cfg.allow_install = false;
            cfg.allow_build = false;
        }
        cfg
    }
}

fn strip_quotes(s: &str) -> &str {
    let b = s.as_bytes();
    if b.len() >= 2 && (b[0] == b'"' && b[b.len() - 1] == b'"' || b[0] == b'\'' && b[b.len() - 1] == b'\'') {
        &s[1..s.len() - 1]
    } else {
        s
    }
}

fn split_list(s: &str, sep: char) -> impl Iterator<Item = &str> {
    s.split(sep).map(|x| strip_quotes(x.trim())).filter(|x| !x.is_empty())
}

fn parse_bool(s: &str, default: bool) -> bool {
    match s.to_ascii_lowercase().as_str() {
        "1" | "yes" | "true" | "on" => true,
        "0" | "no" | "false" | "off" => false,
        _ => default,
    }
}

/// Expand `%VAR%`, `$VAR`, `${VAR}` and a leading `~`.
pub fn expand_vars(s: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '%' {
            if let Some(end) = chars[i + 1..].iter().position(|&x| x == '%') {
                let name: String = chars[i + 1..i + 1 + end].iter().collect();
                if !name.is_empty() && name.chars().all(|x| x.is_alphanumeric() || x == '_' || x == '(' || x == ')') {
                    if let Ok(v) = std::env::var(&name) {
                        out.push_str(&v);
                        i += end + 2;
                        continue;
                    }
                }
            }
        } else if c == '$' {
            let (start, braced) = if chars.get(i + 1) == Some(&'{') { (i + 2, true) } else { (i + 1, false) };
            let len = chars[start..].iter().take_while(|x| x.is_alphanumeric() || **x == '_').count();
            if len > 0 && (!braced || chars.get(start + len) == Some(&'}')) {
                let name: String = chars[start..start + len].iter().collect();
                if let Ok(v) = std::env::var(&name) {
                    out.push_str(&v);
                    i = start + len + usize::from(braced);
                    continue;
                }
            }
        } else if c == '~' && i == 0 && matches!(chars.get(1), None | Some('/') | Some('\\')) {
            if let Some(home) = dirs::home_dir() {
                out.push_str(&home.to_string_lossy());
                i += 1;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

fn resolve_path(value: &str, base: &Path) -> PathBuf {
    let p = PathBuf::from(expand_vars(value));
    if p.is_absolute() || p.starts_with("\\\\") { p } else { base.join(p) }
}

/// Python entries may be a path (`C:\Python313\python.exe`, `../python/python.exe`)
/// or a bare command name (`python3`, `py`) that is looked up on PATH.
fn resolve_command(value: &str, base: &Path) -> String {
    let expanded = expand_vars(value);
    if expanded.contains('/') || expanded.contains('\\') {
        resolve_path(&expanded, base).to_string_lossy().into_owned()
    } else {
        expanded
    }
}

/// Installed from the Microsoft Store (MSIX): the program folder is then
/// read-only, so IT uses `%ProgramData%\EduPython` instead.
pub fn is_store_app() -> bool {
    cfg!(windows)
        && std::env::current_exe()
            .map(|e| e.to_string_lossy().to_ascii_lowercase().contains("\\windowsapps\\"))
            .unwrap_or(false)
}

/// The folder to suggest for `booklet.pdf`: next to `EduPython.exe`
/// (Windows, Linux) or next to `EduPython.app` (macOS); for the Store
/// version `%ProgramData%\EduPython`, which is searched as well.
pub fn program_folder() -> Option<PathBuf> {
    if is_store_app() {
        return std::env::var_os("ProgramData").map(|pd| PathBuf::from(pd).join("EduPython"));
    }
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    if cfg!(target_os = "macos") && dir.ends_with("Contents/MacOS") {
        return dir.parent()?.parent()?.parent().map(Path::to_path_buf);
    }
    Some(dir)
}

/// The user's own ini (lowest priority), in the local app-data folder.
pub fn user_dir() -> Option<PathBuf> {
    Some(dirs::data_local_dir()?.join("EduPython"))
}

/// Settings in the user's own ini, written on first start. Every value is the
/// open default, so it behaves exactly like having no ini at all.
const USER_INI: &str = r#"; EduPython settings for this user (created automatically).
;
; This file is used only when there is no other edupython.ini: one next to
; EduPython, in the system folder, or given with  --config <file>  wins.
; Edit it to change the defaults at home. Lines starting with ; are comments.
; All options: https://github.com/dren413/EduPython#school-setup-it-booklet-and-fixed-python

[python]
; Python interpreters to try first (one "path =" per line), e.g.
; path = C:\Python313\python.exe
fallback_search = yes
allow_change = yes
allow_install = yes
packages = pygame

[booklet]
; Leave empty to download and cache the reference on first use.
; file = C:\Users\me\Documents\Python reference.pdf
; title = Python Reference Guide

[display]
show_paths = yes
; Language until you choose one in the app: en, fr or de.
; language = fr

[projects]
; Folder offered for new projects. A folder you choose in the app is remembered and wins.
; folder = ~/Documents
"#;

/// Create the user's ini with the open defaults if it does not exist yet.
fn ensure_user_ini() {
    let Some(dir) = user_dir() else { return };
    let path = dir.join(INI_NAME);
    if !path.exists() && std::fs::create_dir_all(&dir).is_ok() {
        let _ = std::fs::write(path, USER_INI);
    }
}

/// Folders searched for the ini and the default booklet, most specific first.
fn search_dirs() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        // macOS: …/EduPython.app/Contents/MacOS/edupython
        if cfg!(target_os = "macos") && dir.ends_with("Contents/MacOS") {
            if let Some(app) = dir.parent().and_then(Path::parent) {
                if let Some(outside) = app.parent() {
                    v.push(outside.to_path_buf());
                }
            }
            v.push(dir.join("../Resources"));
        }
        v.insert(0, dir);
    }
    if cfg!(windows) {
        if let Some(pd) = std::env::var_os("ProgramData") {
            v.push(PathBuf::from(pd).join("EduPython"));
        }
    } else if cfg!(target_os = "macos") {
        v.push(PathBuf::from("/Library/Application Support/EduPython"));
    } else {
        v.push(PathBuf::from("/etc/edupython"));
    }
    v.extend(user_dir());
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_ini() {
        let dir = std::env::temp_dir().join(format!("edupython-ini-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("ref.pdf"), b"%PDF").unwrap();
        let text = r#"
; comment
[Python]
path = python/python.exe
path2 = "py"
fallback_search = no
packages = pygame, numpy
packages = pygame
packages_path = libs ; "shared libs"
[booklet]
file = ref.pdf
title = Python Reference 2.5.4
[display]
show_paths = no
[projects]
folder = "%EDUPYTHON_TEST_HOME%\Documents"
"#;
        // SAFETY: only this test reads this variable.
        unsafe { std::env::set_var("EDUPYTHON_TEST_HOME", "H:") };
        let cfg = SchoolConfig::parse(text, &dir.join(INI_NAME));
        assert!(cfg.source.is_some());
        assert_eq!(cfg.python_paths, [dir.join("python/python.exe").to_string_lossy().into_owned(), "py".to_string()]);
        assert!(!cfg.fallback_search);
        assert!(!cfg.allow_change, "managed defaults to locked");
        assert!(!cfg.allow_install);
        assert_eq!(cfg.packages, ["pygame", "numpy"]);
        assert_eq!(cfg.packages_path, [dir.join("libs"), dir.join("shared libs")]);
        assert_eq!(cfg.booklet, Some(dir.join("ref.pdf")));
        assert_eq!(cfg.booklet_title, "Python Reference 2.5.4");
        assert!(!cfg.show_paths);
        // `H:\Documents` is absolute on Windows only; elsewhere it is joined to the ini folder.
        let expected = if cfg!(windows) { PathBuf::from("H:\\Documents") } else { dir.join("H:\\Documents") };
        assert_eq!(cfg.projects_folder, Some(expected));

        let cfg = SchoolConfig::parse("[python]\nallow_change = yes\n[booklet]\nfile = missing.pdf\n", &dir.join(INI_NAME));
        assert!(cfg.allow_change);
        assert_eq!(cfg.packages, ["pygame"]);
        assert_eq!(cfg.booklet, None);
        assert!(cfg.show_paths);
        assert_eq!(cfg.projects_folder, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn user_ini_is_open() {
        let cfg = SchoolConfig::parse(USER_INI, Path::new("/x/edupython.ini"));
        assert_eq!(SchoolConfig { source: None, ..cfg }, SchoolConfig::default(), "the user ini must behave like no ini");
    }

    #[test]
    fn expands_variables() {
        // SAFETY: tests in this module do not read this variable concurrently.
        unsafe { std::env::set_var("EDUPYTHON_TEST_DIR", "/x/y") };
        assert_eq!(expand_vars("%EDUPYTHON_TEST_DIR%\\python.exe"), "/x/y\\python.exe");
        assert_eq!(expand_vars("$EDUPYTHON_TEST_DIR/bin"), "/x/y/bin");
        assert_eq!(expand_vars("${EDUPYTHON_TEST_DIR}/bin"), "/x/y/bin");
        assert_eq!(expand_vars("100%"), "100%");
        assert_eq!(expand_vars("%NOT_SET_EDUPYTHON%"), "%NOT_SET_EDUPYTHON%");
    }
}

#[test]
fn unavailable_or_invalid_explicit_settings_are_restricted() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("school.ini");
    for content in [None, Some("bad ini"), Some("[invalid]")] {
        if let Some(s) = content { std::fs::write(&path, s).unwrap(); }
        let cfg = SchoolConfig::load(Some(&path));
        assert!(cfg.managed && cfg.setup_error.is_some());
        assert!(!cfg.allow_change && !cfg.allow_install && !cfg.allow_build && !cfg.allow_downloads);
    }
    std::fs::write(&path, "[school]\nprofile=exam\n[python]\nallow_change=yes\nallow_install=yes\n").unwrap();
    let mut cfg = SchoolConfig::load(Some(&path));
    cfg.apply_booklet_override(None);
    assert!(cfg.setup_error.is_none() && cfg.booklet_error.is_some());
    assert!(!cfg.allow_change && !cfg.allow_install && !cfg.allow_build && !cfg.remember_recent);
}

#[test]
fn managed_pdf_digest_is_checked_before_use() {
    use sha2::{Sha256,Digest};
    let d=tempfile::tempdir().unwrap();
    let pdf=d.path().join("ref.pdf");
    std::fs::write(&pdf,b"booklet").unwrap();
    let hash=format!("{:x}",Sha256::digest(b"booklet"));
    let cfg=SchoolConfig::parse(&format!("[booklet]\nfile=ref.pdf\nsha256={hash}"),&d.path().join(INI_NAME));
    let mut valid=cfg.clone();
    valid.apply_booklet_override(None);
    assert!(valid.booklet_error.is_none());
    std::fs::write(&pdf,b"other").unwrap();
    let mut wrong=cfg;
    wrong.apply_booklet_override(None);
    assert!(wrong.booklet_error.is_some());
}

#[test]
fn editor_options_and_exam_defaults() {
    let parse = |s| SchoolConfig::parse(s, Path::new("test.ini")).editor;
    assert!(parse("").live_syntax_check);
    assert!(!parse("[school]\nprofile=exam").live_syntax_check);
    assert!(parse("[editor]\nlive_syntax_check=yes\n[school]\nprofile=exam").live_syntax_check);
    let muted = parse("[editor]\nlive_syntax_check=no\nmatching_brackets=no\nindentation_guides=no\nhighlight_current_line=no\nhighlight_occurrences=no");
    assert!(!muted.live_syntax_check && !muted.matching_brackets && !muted.indentation_guides);
    assert!(!muted.highlight_current_line && !muted.highlight_occurrences);
}

#[test]
fn a_missing_booklet_only_blocks_when_an_exact_one_is_required() {
    let dir = tempfile::tempdir().unwrap();
    let ini = dir.path().join(INI_NAME);
    let load = |text: &str, arg: Option<&Path>| {
        std::fs::write(&ini, text).unwrap();
        let mut cfg = SchoolConfig::load(Some(&ini));
        cfg.apply_booklet_override(arg);
        cfg
    };
    let missing = dir.path().join("offline.pdf");
    let cfg = load("[booklet]\nfile=gone.pdf", None);
    assert!(cfg.booklet_error.is_some() && !cfg.booklet_blocked() && cfg.can_choose_booklet() && cfg.allow_downloads);
    let cfg = load("[booklet]", Some(&missing));
    assert!(cfg.booklet_error.is_some() && cfg.can_choose_booklet());
    for strict in ["[booklet]\nfile=gone.pdf\nsha256=00", "[school]\nprofile=exam\n[booklet]\nfile=gone.pdf"] {
        let cfg = load(strict, None);
        assert!(cfg.booklet_blocked() && !cfg.can_choose_booklet());
    }
    // A missing --booklet falls back to the one in the ini, except in exams.
    std::fs::write(dir.path().join("ref.pdf"), b"%PDF").unwrap();
    let cfg = load("[booklet]\nfile=ref.pdf\ntitle=Reference", Some(&missing));
    assert_eq!((cfg.booklet, cfg.booklet_title.as_str()), (Some(dir.path().join("ref.pdf")), "Reference"));
    assert!(load("[school]\nprofile=exam\n[booklet]\nfile=ref.pdf", Some(&missing)).booklet_blocked());
}

#[test]
fn interface_language_from_the_ini() {
    use crate::lang::Lang;
    let parse = |s: &str| SchoolConfig::parse(s, Path::new("test.ini")).language;
    assert_eq!(parse("[display]\nlanguage = de"), Some(Lang::De));
    assert_eq!(parse("[display]\nlanguage = \"Français\""), Some(Lang::Fr));
    for missing in ["", "[display]\nlanguage =", "[display]\nlanguage = xx"] {
        assert_eq!(parse(missing), None);
    }
}
