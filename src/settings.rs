//! Per-user settings, stored as JSON in the OS config folder.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    pub dark: bool,
    pub editor_font_size: f32,
    pub ui_zoom: f32,
    pub python_command: Option<String>,
    pub show_uml: bool,
    pub script_uml: bool,
    pub script_booklet: bool,
    /// Language the user chose (`en`, `fr`, `de`). Empty: the one from the ini, else English.
    pub language: String,
    /// Read once from older settings files; replaced by `language`.
    #[serde(skip_serializing)]
    french: bool,
    pub layout: String,
    pub show_booklet: bool,
    /// Dotted grid behind the UML diagram.
    pub uml_grid: bool,
    /// Last page viewed in the booklet (0-based).
    pub booklet_page: usize,
    #[serde(skip)]
    pub private_session: bool,
    pub recent_projects: Vec<String>,
    /// Python files opened or created on their own (without a project), newest first.
    pub recent_files: Vec<String>,
    /// A booklet PDF the pupil chose (used when the school installed none).
    pub booklet_file: Option<String>,
    /// A separate selection for a school configuration without a fixed PDF.
    pub school_booklet: Option<(PathBuf, String)>,
    /// Folder the user chose for new projects (`None`: the one from the ini).
    pub projects_folder: Option<String>,
    /// Folder the user chose for new Python files (`None`: the projects folder).
    pub files_folder: Option<String>,
}

/// How many recent projects and recent files are remembered.
pub const MAX_RECENT: usize = 10;

/// Same entry in a recent list: equal after tidying (trailing separators;
/// case and `/` on Windows), or the same folder or file on disk.
fn same_entry(a: &str, b: &str) -> bool {
    let tidy = |s: &str| {
        let s = s.trim_end_matches(['/', '\\']);
        if cfg!(windows) { s.replace('/', "\\").to_lowercase() } else { s.to_string() }
    };
    tidy(a) == tidy(b)
        || matches!((std::fs::canonicalize(a), std::fs::canonicalize(b)), (Ok(x), Ok(y)) if x == y)
}

/// Put `entry` first, without duplicates, and keep at most `MAX_RECENT`.
fn push_recent(list: &mut Vec<String>, entry: &str) {
    list.retain(|d| !same_entry(d, entry));
    list.insert(0, entry.to_string());
    list.truncate(MAX_RECENT);
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            dark: false,
            editor_font_size: 15.0,
            ui_zoom: 1.0,
            python_command: None,
            show_uml: true,
            script_uml: false,
            script_booklet: true,
            language: String::new(),
            french: false,
            layout: "auto".into(),
            show_booklet: true,
            uml_grid: true,
            booklet_page: 0,
            private_session: false,
            recent_projects: Vec::new(),
            recent_files: Vec::new(),
            booklet_file: None,
            school_booklet: None,
            projects_folder: None,
            files_folder: None,
        }
    }
}

fn path() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("EduPython").join("settings.json"))
}

impl Settings {
    pub fn load() -> Self {
        path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| Self::from_json(&s))
            .unwrap_or_default()
    }

    /// The user's own choice, then the ini, then English.
    pub fn lang(&self, ini: Option<crate::lang::Lang>) -> crate::lang::Lang {
        crate::lang::Lang::parse(&self.language).or(ini).unwrap_or_default()
    }

    fn from_json(json: &str) -> Option<Self> {
        let mut s: Settings = serde_json::from_str(json).ok()?;
        if s.french && s.language.is_empty() {
            s.language = crate::lang::Lang::Fr.code().into();
        }
        // A hand-edited or older settings file may hold longer lists.
        s.recent_projects.truncate(MAX_RECENT);
        s.recent_files.truncate(MAX_RECENT);
        Some(s)
    }

    pub fn save(&self) {
        let Some(p) = path() else { return };
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let mut stored = self.clone();
        if self.private_session {
            stored.clear_history();
        }
        if let Ok(s) = serde_json::to_string_pretty(&stored) {
            let _ = crate::project::atomic_write(&p, s.as_bytes());
        }
    }

    /// Remember where a project was created. Only a folder the user changed
    /// counts (not `offered`), and going back to the ini's folder forgets it,
    /// so a later change of the ini still reaches everybody else.
    pub fn remember_projects_folder(&mut self, chosen: &str, offered: &str, ini: Option<&Path>) {
        remember_folder(&mut self.projects_folder, chosen, offered, ini);
    }

    /// Remember where a Python file was created (same rules as for projects).
    pub fn remember_files_folder(&mut self, chosen: &str, offered: &str, ini: Option<&Path>) {
        remember_folder(&mut self.files_folder, chosen, offered, ini);
    }

    pub fn clear_history(&mut self) {
        self.recent_projects.clear();
        self.recent_files.clear();
        self.projects_folder = None;
        self.files_folder = None;
    }

    pub fn add_recent(&mut self, dir: &str) {
        if self.private_session { return; }
        push_recent(&mut self.recent_projects, dir);
    }

    pub fn add_recent_file(&mut self, file: &str) {
        if self.private_session { return; }
        push_recent(&mut self.recent_files, file);
    }

    pub fn forget_recent(&mut self, entry: &str) {
        self.recent_projects.retain(|d| !same_entry(d, entry));
        self.recent_files.retain(|d| !same_entry(d, entry));
    }
}

fn remember_folder(stored: &mut Option<String>, chosen: &str, offered: &str, ini: Option<&Path>) {
    let same = |a: &str, b: &Path| Path::new(a).components().eq(b.components());
    if ini.is_some_and(|d| same(chosen, d)) {
        *stored = None;
    } else if !same(chosen, Path::new(offered)) {
        let path = std::path::absolute(chosen).unwrap_or_else(|_| chosen.into());
        *stored = Some(path.to_string_lossy().into_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembers_a_changed_projects_folder() {
        let dir = std::env::temp_dir();
        let path = |n: &str| dir.join(n).to_string_lossy().into_owned();
        let (ini, other) = (path("ini"), path("other"));
        let mut s = Settings::default();
        s.remember_projects_folder(&ini, &ini, Some(Path::new(&ini)));
        assert_eq!(s.projects_folder, None, "the offered folder is not a choice");
        s.remember_projects_folder(&other, &ini, Some(Path::new(&ini)));
        assert_eq!(s.projects_folder.as_ref(), Some(&other));
        // Survives saving and loading; old settings files still load.
        let json = serde_json::to_string(&s).unwrap();
        let mut s: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(s.projects_folder.as_ref(), Some(&other));
        assert_eq!(serde_json::from_str::<Settings>("{}").unwrap().projects_folder, None);
        s.remember_projects_folder(&ini, &other, Some(Path::new(&ini)));
        assert_eq!(s.projects_folder, None, "back to the ini's folder");
    }

    #[test]
    fn recent_lists_are_capped_and_without_duplicates() {
        let mut s = Settings::default();
        for i in 0..15 {
            s.add_recent_file(&format!("/school/ex{i}.py"));
        }
        assert_eq!(s.recent_files.len(), MAX_RECENT);
        assert_eq!(s.recent_files[0], "/school/ex14.py");
        s.add_recent("/school/Pong");
        s.add_recent("/school/Pong/");
        assert_eq!(s.recent_projects, ["/school/Pong/"]);
        s.forget_recent("/school/Pong");
        assert!(s.recent_projects.is_empty());
        // Longer lists in the settings file are cut when loading.
        let long: Vec<String> = (0..20).map(|i| format!("/p{i}")).collect();
        let json = serde_json::json!({ "recent_projects": long, "recent_files": long }).to_string();
        let s = Settings::from_json(&json).unwrap();
        assert_eq!((s.recent_projects.len(), s.recent_files.len()), (MAX_RECENT, MAX_RECENT));
    }

    #[test]
    fn language_choice_wins_over_the_ini_and_defaults_to_english() {
        use crate::lang::Lang;
        let lang = |json: &str, ini| Settings::from_json(json).unwrap().lang(ini);
        assert_eq!(lang("{}", None), Lang::En);
        assert_eq!(lang("{}", Some(Lang::De)), Lang::De);
        assert_eq!(lang(r#"{"language": "en"}"#, Some(Lang::De)), Lang::En);
        assert_eq!(lang(r#"{"language": "xx"}"#, Some(Lang::Fr)), Lang::Fr);
        // Settings written before German existed.
        assert_eq!(lang(r#"{"french": true}"#, None), Lang::Fr);
        assert_eq!(lang(r#"{"french": false}"#, Some(Lang::Fr)), Lang::Fr);
        let saved = serde_json::to_string(&Settings::from_json(r#"{"french": true}"#).unwrap()).unwrap();
        assert!(!saved.contains("french"));
        assert_eq!(lang(&saved, None), Lang::Fr);
    }
}
