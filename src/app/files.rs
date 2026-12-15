use super::*;
use crate::project::{atomic_write, create_new, read_source};

impl EduPythonApp {
    /// A clean edit from another program is reloaded visibly. Stop the
    /// requested action so the pupil can review the new version before F5.
    pub(super) fn check_files(&mut self, indices: &[usize], members: bool) -> bool {
        let Some(p) = &mut self.project else { return true };
        let result = p.check_disk(indices, members);
        match result {
            Ok(names) if names.is_empty() => true,
            Ok(names) => {
                self.uml_stale = true;
                self.error_marker = None;
                self.dialog = Some(Dialog::Message(format!(
                    "Reloaded changes from disk in {}. Review them before continuing.",
                    names.join(", ")
                )));
                false
            }
            Err((idx, reason)) => {
                self.uml_stale = true;
                self.file_problem(idx, reason);
                false
            }
        }
    }

    fn file_problem(&mut self, idx: usize, reason: String) {
        self.dialog = Some(if idx == usize::MAX {
            Dialog::Message(format!("{reason}\nCheck the project folder or reopen the project."))
        } else {
            Dialog::Conflict {
                idx,
                reason,
                compare: None,
            }
        });
    }

    pub(super) fn save_indices(&mut self, indices: &[usize], members: bool) -> bool {
        if !self.check_files(indices, members) {
            return false;
        }
        let Some(p) = &mut self.project else { return true };
        for &idx in indices {
            if let Err(e) = p.save_file(idx) {
                self.file_problem(idx, e);
                return false;
            }
        }
        if members && let Err(e) = p.save_meta() {
            self.error(e);
            return false;
        }
        self.status = "Saved".into();
        true
    }

    pub(super) fn save_for_run(&mut self, idx: usize) -> bool {
        let p = self.project.as_ref().unwrap();
        let members = p.files[idx].external.is_none();
        let indices: Vec<_> = (0..p.files.len())
            .filter(|&i| {
                i == idx
                    || (members && p.files[i].external.is_none())
                    || (p.loose && p.path_of(i).parent() == p.path_of(idx).parent())
            })
            .collect();
        self.save_indices(&indices, members)
    }

    pub(super) fn conflict_ui(
        &mut self,
        ui: &mut Ui,
        idx: usize,
        reason: &mut String,
        compare: &mut Option<String>,
    ) -> bool {
        let p = self.project.as_mut().unwrap();
        let path = p.path_of(idx);
        let file = &p.files[idx];
        ui.heading(format!("Check {}", file.name));
        ui.label(reason.as_str());
        ui.label(crate::lang::t(
            "Your editor contents are still here. Reload discards your edits.",
        ));
        if let Some(other) = compare {
            ui.columns(2, |cols| {
                cols[0].strong(crate::lang::t("Editor"));
                egui::ScrollArea::both()
                    .id_salt("editor")
                    .max_height(240.0)
                    .show(&mut cols[0], |ui| ui.monospace(&file.text));
                cols[1].strong(crate::lang::t("On disk"));
                egui::ScrollArea::both()
                    .id_salt("disk")
                    .max_height(240.0)
                    .show(&mut cols[1], |ui| ui.monospace(other.as_str()));
            });
        }
        let mut keep = true;
        ui.horizontal_wrapped(|ui| {
            if ui.button(crate::lang::t("Compare")).clicked() {
                *compare = Some(read_source(&path).unwrap_or_else(|e| e));
            }
            if ui.button(crate::lang::t("Save a copy…")).clicked()
                && let Some(dest) = rfd::FileDialog::new()
                    .add_filter("Python", &["py"])
                    .set_file_name("copy.py")
                    .save_file()
            {
                *reason = match create_new(&dest, p.files[idx].text.as_bytes()) {
                    Ok(()) => "Copy saved. You can now reload the original or keep editing.".into(),
                    Err(e) => format!("Choose a new file name. {e}"),
                };
            }
            if ui.button(crate::lang::t("Reload from disk")).clicked() {
                match p.reload(idx) {
                    Ok(()) => {
                        self.uml_stale = true;
                        self.error_marker = None;
                        keep = false;
                    }
                    Err(e) => *reason = e,
                }
            }
            if ui.button(crate::lang::t("Keep editing")).clicked() {
                keep = false;
            }
        });
        keep
    }

    pub(super) fn begin_print(&mut self, export: bool) {
        let Some(p) = &self.project else { return };
        let project = !p.loose && p.files[self.active].external.is_none();
        let mut files: Vec<_> = p
            .files
            .iter()
            .enumerate()
            .map(|(i, f)| (f.name.clone(), i == self.active || project && f.external.is_none()))
            .collect();
        for f in p.members().filter(|f| p.index_of(&f.name).is_none()) {
            files.push((f.name.clone(), project));
        }
        files.sort_by_key(|(name, _)| name != &p.main_file);
        let identified = self.school.identified_print;
        self.dialog = Some(Dialog::Print {
            zip: false,
            export,
            files,
            identified,
            author: crate::print::PrintInfo::now().user,
        });
    }

    pub(super) fn print_pdf(&mut self, zip: bool, export: bool, selected: &[(String, bool)], author: Option<&str>) {
        let p = self.project.as_ref().unwrap();
        let names: Vec<_> = selected.iter().filter(|(_, yes)| *yes).map(|(n, _)| n).collect();
        let indices: Vec<_> = names.iter().filter_map(|n| p.index_of(n)).collect();
        let members = names.iter().any(|name| p.index_of(name).is_none());
        if names.is_empty() || !self.check_files(&indices, members) {
            return;
        }
        let p = self.project.as_ref().unwrap();
        let files: Vec<_> = names
            .iter()
            .filter_map(|name| {
                let f = p.files.iter().chain(p.members()).find(|f| &f.name == *name)?;
                let path = f.external.clone().unwrap_or_else(|| p.dir.join(&f.name));
                Some(crate::print::PrintFile {
                    path: if author.is_some() && self.school.show_paths {
                        path
                    } else {
                        PathBuf::from(path.file_name()?)
                    },
                    text: f.text.clone(),
                })
            })
            .collect();
        if files.len() != names.len() {
            self.error("Check the selected files and try again.");
            return;
        }
        let name = if names.len() == 1 {
            names[0].trim_end_matches(".py").to_string()
        } else if p.loose {
            "Exercises".into()
        } else {
            p.name()
        };
        let mut info = crate::print::PrintInfo::now();
        info.user = author.unwrap_or("").to_string();
        if zip {
            let bytes = match crate::assignment::archive(&files) {
                Ok(bytes) => bytes,
                Err(e) => {
                    self.dialog = Some(Dialog::Message(e));
                    return;
                }
            };
            if let Some(dest) = rfd::FileDialog::new()
                .add_filter("ZIP", &["zip"])
                .set_file_name(format!("{name}.zip"))
                .save_file()
            {
                if !dest.extension().is_some_and(|s| s.eq_ignore_ascii_case("zip")) {
                    self.error("Choose a .zip file.");
                    return;
                }
                match atomic_write(&dest, &bytes) {
                    Ok(()) => self.info(format!("Assignment saved ({} files).", files.len())),
                    Err(e) => self.error(e.to_string()),
                }
            }
        } else if export {
            let pdf = crate::print::make_pdf(&files, &info, &name);
            let Some(path) = rfd::FileDialog::new()
                .set_title(crate::lang::t("Export as PDF"))
                .add_filter("PDF", &["pdf"])
                .set_directory(p.path_of(self.active).parent().unwrap_or(&p.dir))
                .set_file_name(format!("{name}.pdf"))
                .save_file()
            else {
                return;
            };
            if !path.extension().is_some_and(|x| x.eq_ignore_ascii_case("pdf")) {
                self.error("Choose a .pdf file.");
                return;
            }
            match atomic_write(&path, &pdf) {
                Ok(()) => self.info("PDF saved."),
                Err(e) => self.error(format!("Could not save the PDF: {e}")),
            }
        } else {
            match crate::print::print(&files, &info, &name) {
                Ok(true) => self.status = "Print dialog opened".into(),
                Ok(false) => {}
                Err(e) => self.error(e),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn app(dir: &Path) -> EduPythonApp {
        let ini = dir.join("test.ini");
        fs::write(&ini, "[school]\nprofile=exam\n[python]\npath=/missing\nfallback_search=no\n").unwrap();
        let cc = eframe::CreationContext::_new_kittest(Context::default());
        EduPythonApp::new(&cc, None, Some(ini), None)
    }

    #[test]
    fn project_selection_includes_closed_and_excludes_external_tabs() {
        let tmp = tempfile::tempdir().unwrap();
        let mut a = app(tmp.path());
        let mut p = Project::create(tmp.path(), "P", Template::Classes, "").unwrap();
        p.close_file(1);
        let other = tmp.path().join("outside.py");
        fs::write(&other, "print(123)").unwrap();
        p.open_file(&other).unwrap();
        a.project = Some(p);
        a.begin_print(true);
        let Some(Dialog::Print { files, identified, .. }) = a.dialog else {
            panic!()
        };
        assert!(!identified);
        assert!(files.contains(&("main.py".into(), true)));
        assert!(files.contains(&("point.py".into(), true)));
        assert!(files.contains(&("outside.py".into(), false)));
        assert!(a.project.unwrap().member_index("point.py").is_ok());
    }

    #[test]
    fn loose_class_goes_beside_active_file() {
        let tmp = tempfile::tempdir().unwrap();
        let mut a = app(tmp.path());
        let first = create_python_file(tmp.path(), "first", Template::Empty).unwrap();
        let second = create_python_file(&tmp.path().join("next"), "second", Template::Empty).unwrap();
        let mut p = Project::open_single(&first).unwrap();
        a.active = p.open_file(&second).unwrap();
        a.project = Some(p);
        let info = python::detect(&SchoolConfig::default(), None);
        if info.source == Source::NotFound {
            return;
        }
        a.python = Some(info);
        a.add_class("Player", true, true).unwrap();
        let p = a.project.unwrap();
        assert_eq!(p.files[0].text, "");
        assert!(p.files[1].text.contains("from player import Player"));
        assert_eq!(p.path_of(a.active), second.with_file_name("player.py"));
    }

    #[test]
    fn conflicts_preserve_both_versions_and_clean_reload_stops_run() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("main.py");
        fs::write(&file, "original").unwrap();
        let mut p = Project::open_single(&file).unwrap();
        fs::write(&file, "synced").unwrap();
        assert_eq!(p.check_disk(&[0], false).unwrap(), ["main.py"]);
        assert_eq!(p.files[0].text, "synced");
        p.files[0].text = "local".into();
        fs::write(&file, "other window").unwrap();
        assert!(p.check_disk(&[0], false).is_err());
        assert!(p.save_file(0).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), "other window");
        assert_eq!(p.files[0].text, "local");
        p.reload(0).unwrap();
        assert!(!p.is_dirty());
    }

    #[test]
    fn layout_adapts_to_the_exercise_and_screen() {
        let tmp = tempfile::tempdir().unwrap();
        let mut a = app(tmp.path());
        a.school.profile = "auto".into();
        a.settings = Settings::default();
        let first = create_python_file(tmp.path(), "first", Template::Empty).unwrap();
        a.project = Some(Project::open_single(&first).unwrap());
        assert_eq!(a.visible_panels(1024.0), (false, true));
        a.project = Some(Project::create(tmp.path(), "demo", Template::Classes, "").unwrap());
        assert_eq!(a.visible_panels(1024.0), (true, false));
        assert_eq!(a.visible_panels(1440.0), (true, true));
        a.prefer_booklet = true;
        assert_eq!(a.visible_panels(1024.0), (false, true));
        a.focus_code = true;
        assert_eq!(a.visible_panels(1440.0), (false, false));
    }
}
