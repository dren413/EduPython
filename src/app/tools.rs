use super::*;

impl EduPythonApp {
    pub(super) fn beginner(&self) -> bool {
        let profile = if self.school.profile == "auto" {
            &self.settings.layout
        } else {
            &self.school.profile
        };
        match profile.as_str() {
            "beginner" => true,
            "advanced" => false,
            _ => self.project.as_ref().is_some_and(|p| p.loose),
        }
    }

    pub(super) fn panel_prefs(&self) -> (bool, bool) {
        if self.beginner() {
            (self.settings.script_uml, self.settings.script_booklet)
        } else {
            (self.settings.show_uml, self.settings.show_booklet)
        }
    }

    pub(super) fn set_panel(&mut self, booklet: bool, show: bool) {
        self.focus_code = false;
        self.prefer_booklet = booklet == show;
        let s = self.beginner();
        match (s, booklet) {
            (true, true) => self.settings.script_booklet = show,
            (true, false) => self.settings.script_uml = show,
            (false, true) => self.settings.show_booklet = show,
            (false, false) => self.settings.show_uml = show,
        }
        self.settings.save();
    }

    pub(super) fn visible_panels(&self, width: f32) -> (bool, bool) {
        let (uml, booklet) = self.panel_prefs();
        if self.project.is_none() {
            return (false, booklet && (width >= 850.0 || self.prefer_booklet));
        }
        if self.focus_code {
            return (false, false);
        }
        if width < 1320.0 && uml && booklet {
            return (!self.prefer_booklet, self.prefer_booklet);
        }
        (uml, booklet)
    }

    pub(super) fn start_diagnostics(&mut self, ctx: &Context) {
        self.dialog = Some(Dialog::Setup);
        let (tx, rx) = std::sync::mpsc::channel();
        self.diagnostics = Some(rx);
        self.report.clear();
        let school = self.school.clone();
        let python = self.python.clone();
        let path = self.booklet.as_ref().map(|b| b.path.clone());

        let folder = self.projects_folder().or_else(dirs::document_dir);
        let ctx = ctx.clone();
        let lang = crate::lang::current();
        std::thread::spawn(move || {
            crate::lang::set(lang);
            let mut lines = vec![
                format!("EduPython {VERSION} · {}", std::env::consts::OS),
                crate::lang::tr!(
                    "Settings · {} ({})",
                    "Configuration · {} ({})", "Einstellungen · {} ({})",
                    if school.setup_error.is_some() {
                        t("Unavailable")
                    } else if school.managed {
                        t("School")
                    } else {
                        t("Home")
                    },
                    school.profile
                ),
            ];
            if let Some(info) = python.filter(|p| p.source != Source::NotFound) {
                lines.push(format!("{} · {}", info.version, info.source.label()));
                let mut packages = school.packages.clone();
                if !packages.iter().any(|n| n == "pygame") {
                    packages.push("pygame".into());
                }
                for (name, ok) in python::import_checks(&info.exec, &packages) {
                    lines.push(format!("{} · {}", name, if ok { "OK" } else { t("Import failed") }));
                }
            } else {
                lines.push(t("Python unavailable or still preparing").into());
            }
            let bytes = path.and_then(|p| std::fs::read(p).ok());
            let verified = if school.booklet_sha256.is_empty() {
                None
            } else {
                use sha2::{Digest, Sha256};
                Some(
                    bytes
                        .as_ref()
                        .is_some_and(|b| format!("{:x}", Sha256::digest(b)) == school.booklet_sha256),
                )
            };
            let pages = bytes
                .and_then(|b| hayro::hayro_syntax::Pdf::new(b).ok())
                .map_or(0, |p| p.pages().len());
            lines.push(if pages == 0 {
                t("Booklet unavailable").into()
            } else if verified == Some(false) {
                t("Booklet changed · check edition").into()
            } else {
                crate::lang::tr!(
                    "Booklet · {} · {pages} pages{}",
                    "Livret · {} · {pages} pages{}", "Heft · {} · {pages} Seiten{}",
                    school.edition,
                    if verified == Some(true) {
                        t(" · SHA-256 verified")
                    } else {
                        ""
                    }
                )
            });
            let writable = folder.is_some_and(|dir| tempfile::NamedTempFile::new_in(dir).is_ok());
            lines.push(
                if writable {
                    t("Projects folder · writable")
                } else {
                    t("Projects folder unavailable or read-only")
                }
                .into(),
            );
            lines.push(crate::lang::tr!(
                "Downloads · {}   Build · {}   Recovery · {} days",
                "Téléchargements · {}   Compilation · {}   Récupération · {} jours", "Downloads · {}   Programme erstellen · {}   Wiederherstellung · {} Tage",
                if school.allow_downloads { t("Yes") } else { t("No") },
                if school.allow_build { t("Yes") } else { t("No") },
                school.recovery_days
            ));
            let _ = tx.send(lines.join("\n"));
            ctx.request_repaint();
        });
    }

    pub(super) fn setup_ui(&mut self, ui: &mut Ui) -> bool {
        ui.heading(t("School setup and diagnostics"));
        if let Some(rx) = &self.diagnostics {
            match rx.try_recv() {
                Ok(s) => {
                    self.report = s;
                    self.diagnostics = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.report = t("Check failed").into();
                    self.diagnostics = None;
                }
                _ => {
                    ui.spinner();
                }
            }
        }
        egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
            ui.label(&self.report);
        });
        if ui.button(t("Check again")).clicked() {
            self.start_diagnostics(ui.ctx());
        }
        if !self.report.is_empty() && ui.button(t("Copy report")).clicked() {
            ui.ctx().copy_text(self.report.clone());
        }
        !ui.button(t("Close")).clicked()
    }

    pub(super) fn recovery_ui(&mut self, ui: &mut Ui, confirm: &mut bool, error: &mut String) -> bool {
        let Some(draft) = self.recovery.pending() else {
            return false;
        };
        ui.heading(t("Review recovered work…"));
        ui.strong(&draft.name);
        egui::ScrollArea::both().max_height(200.0).show(ui, |ui| {
            ui.monospace(&draft.text);
        });
        let mut dest = None;
        if ui.button(t("Save a copy…")).clicked() {
            dest = rfd::FileDialog::new()
                .set_file_name("recovered.py")
                .add_filter("Python", &["py"])
                .save_file();
        }
        let discard = if *confirm {
            ui.button(t("Confirm discard")).clicked()
        } else {
            *confirm = ui.button(t("Discard draft")).clicked();
            false
        };
        if discard || dest.is_some() {
            match self.recovery.resolve(dest.as_deref()) {
                Ok(()) => {
                    if let Some(p) = dest {
                        crate::open_files::push(vec![p]);
                    }
                    return false;
                }
                Err(e) => *error = e.to_string(),
            }
        }
        show_error(ui, error);
        !ui.button(t("Later")).clicked()
    }
}
