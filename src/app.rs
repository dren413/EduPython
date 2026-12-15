//! The EduPython application window.

mod files;
mod live;
mod search;
mod tools;
use crate::lang::t;

use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

use eframe::egui::{
    self, Align, Color32, Context, Id, Key, KeyboardShortcut, Layout, Modifiers, RichText, Ui, ViewportCommand,
};

use crate::booklet::Booklet;
use crate::config::SchoolConfig;
use crate::console::{Console, ConsoleAction, Kind, parse_traceback_location};
use crate::editor::{self, EditorOptions};
use crate::icons::{Icon, IconButton};
use crate::project::{Project, Template, create_python_file, python_file_name};
use crate::python::{self, PythonInfo, RunEvent, Runner, Source};
use crate::settings::Settings;
use crate::uml::codegen;
use crate::uml::model::ClassInfo;
use crate::uml::parser::parse_project;
use crate::uml::svg;
use crate::uml::view::{UmlAction, UmlView};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const BOOKLET_LOCKED: &str = "The booklet is fixed by the current configuration.";

fn is_booklet_path(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
}

/// The app icon (also used for the window / Dock icon in `main.rs`).
pub const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

enum Pending {
    Close,
    NewProject,
    NewPythonFile,
    OpenProject(Option<PathBuf>),
}

enum Dialog {
    NewProject { name: String, file: String, location: String, template: Template, error: String },
    NewFile { name: String, error: String },
    /// A Python file on its own (no project); `offered` is the folder first shown.
    NewPythonFile { name: String, template: Template, folder: String, offered: String, error: String },
    RenameFile { idx: usize, name: String, error: String },
    ConfirmDeleteFile { idx: usize },
    ConfirmCloseFile { idx: usize },
    Python { input: String, error: String },
    Print { zip: bool, export: bool, files: Vec<(String, bool)>, identified: bool, author: String },
    Conflict { idx: usize, reason: String, compare: Option<String> },
    /// Build a stand-alone program (.exe) of the open file with Nuitka.
    BuildExe { console: bool },
    About,
    Setup,
    Recovery { confirm: bool, error: String },
    Message(String),
    Shortcuts,
    Unsaved(Pending),
    AddClass { name: String, own_file: bool, add_import: bool, error: String },
    AddAttribute { class: String, name: String, ty: String, as_param: bool, error: String },
    AddMethod { class: String, name: String, params: String, ret: String, constructor: bool, error: String },
    ConfirmDeleteMethod { class: String, line: usize, name: String },
}

#[derive(Clone, Copy, PartialEq)]
enum RunKind {
    Program,
    PipInstall,
    BuildExe,
}

/// A Nuitka build in progress: its work folder, the program's file name
/// there, and where the user wants the program.
struct BuildJob {
    work: PathBuf,
    name: String,
    dest: PathBuf,
    started: std::time::Instant,
}

pub struct EduPythonApp {
    settings: Settings,
    project: Option<Project>,
    active: usize,
    python: Option<PythonInfo>,
    python_rx: Option<Receiver<PythonInfo>>,
    /// The built-in Python is being unpacked (first start after installing or updating).
    preparing_python: bool,
    /// Booklet download in progress.
    booklet_rx: Option<Receiver<Result<PathBuf, String>>>,
    /// Why the last booklet download failed.
    booklet_error: Option<String>,
    runner: Option<Runner>,
    run_kind: RunKind,
    build: Option<BuildJob>,
    console: Console,
    stderr_buf: String,
    classes: Vec<ClassInfo>,
    uml_stale: bool,
    uml: UmlView,
    dialog: Option<Dialog>,
    error_marker: Option<(String, usize)>,
    goto: Option<(usize, usize)>,
    cursor_position: Option<(usize, usize)>,
    live: live::LiveCheck,
    allow_close: bool,
    window_title: String,
    status: String,
    /// Answer of the "unsaved changes" dialog (saved or discarded).
    dialog_result: Option<bool>,
    /// App icon shown on the welcome screen.
    logo: Option<egui::TextureHandle>,
    /// edupython.ini installed by the school (or defaults).
    school: SchoolConfig,
    config_arg: Option<PathBuf>,
    booklet_arg: Option<PathBuf>,
    focused: bool,
    recovery: crate::recovery::Recovery,
    focus_code: bool,
    prefer_booklet: bool,
    search: search::Search,
    diagnostics: Option<Receiver<String>>,
    report: String,
    booklet: Option<Booklet>,
}

fn setup_booklet(school: &SchoolConfig, settings: &mut Settings, ctx: &Context)
    -> (Option<Booklet>, Option<Receiver<Result<PathBuf, String>>>)
{
    settings.private_session = !school.remember_recent;
    if settings.private_session { settings.clear_history(); }
    if school.setup_error.is_some() || school.booklet_blocked() { return (None, None); }
    let personal = if school.managed {
        settings.school_booklet.as_ref().filter(|(config, _)| Some(config) == school.source.as_ref()).map(|(_, path)| path)
    } else {
        settings.booklet_file.as_ref()
    };
    let chosen = school.booklet.clone().map(|p| (school.booklet_title.clone(), p))
        .or_else(|| personal.filter(|_| school.can_choose_booklet()).map(PathBuf::from)
            .filter(|p| p.is_file()).map(|p| (p.file_stem().unwrap_or_default().to_string_lossy().to_string(),p)))
        .or_else(|| crate::runtime::cached_booklet().map(|p| (crate::runtime::BUNDLED_BOOKLET_TITLE.to_string(),p)));
    let download = (chosen.is_none() && school.allow_downloads).then(|| crate::runtime::download_booklet(ctx.clone()));
    let booklet = chosen.map(|(mut title,p)| {
        // Do not label a substitute with the edition of the missing booklet.
        if !school.edition.is_empty() && (school.booklet.is_some() || school.booklet_error.is_none()) { title.push_str(&format!(" · {}",school.edition)); }
        Booklet::new(p, title, settings.booklet_page)
    });
    (booklet, download)
}

fn shortcut(m: Modifiers, k: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(m, k)
}

impl EduPythonApp {
    pub fn new(cc: &eframe::CreationContext<'_>, open_arg: Option<PathBuf>, config: Option<PathBuf>, booklet_arg: Option<PathBuf>) -> Self {
        let mut settings = Settings::load();
        // Before anything can report an error, also one about the ini itself.
        let mut school = SchoolConfig::load(config.as_deref());
        crate::lang::set(settings.lang(school.language));
        let ctx = &cc.egui_ctx;
        crate::open_files::set_context(ctx);
        ctx.set_theme(if settings.dark { egui::Theme::Dark } else { egui::Theme::Light });
        ctx.set_zoom_factor(settings.ui_zoom.clamp(0.6, 2.5));
        // Zoom (booklet, UML) with Ctrl + mouse wheel on every platform, and also
        // Cmd + wheel on a Mac. Trackpad pinch works everywhere.
        ctx.options_mut(|o| {
            o.fallback_theme = egui::Theme::Light;
            o.input_options.zoom_modifier = Modifiers { ctrl: true, command: true, mac_cmd: true, ..Default::default() };
        });
        ctx.all_styles_mut(|s| {
            s.spacing.button_padding = egui::vec2(8.0, 4.0);
        });

        let logo = eframe::icon_data::from_png_bytes(ICON_PNG).ok().map(|icon| {
            let image = egui::ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba);
            let options = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
            ctx.load_texture("edupython_logo", image, options)
        });

        school.apply_booklet_override(booklet_arg.as_deref());
        let (booklet, booklet_rx) = setup_booklet(&school, &mut settings, ctx);
        let python_rx = school.setup_error.is_none().then(|| python::detect_async(school.clone(), settings.python_command.clone(), ctx.clone()));
        let mut app = Self {
            settings,
            logo,
            config_arg: config,
            booklet_arg,
            focused: true,
            recovery: crate::recovery::Recovery::new(school.recovery_days),
            focus_code: false,
            prefer_booklet: false,
            search: search::Search::default(),
            diagnostics: None,
            report: String::new(),
            school,
            booklet,
            project: None,
            active: 0,
            python: None,
            python_rx,
            preparing_python: crate::runtime::embedded_needs_unpack(),
            booklet_rx,
            booklet_error: None,
            runner: None,
            run_kind: RunKind::Program,
            build: None,
            console: Console::default(),
            stderr_buf: String::new(),
            classes: Vec::new(),
            uml_stale: true,
            uml: UmlView::default(),
            dialog: None,
            error_marker: None,
            goto: None,
            cursor_position: None,
            live: live::LiveCheck::default(),
            allow_close: false,
            window_title: String::new(),
            status: String::new(),
            dialog_result: None,
        };
        // Always start on the welcome screen, unless a folder was given on the command line.
        if let Some(dir) = open_arg.filter(|d| d.is_dir()) {
            app.open_project(&dir);
        }
        app
    }

    // ── helpers ───────────────────────────────────────────────────────────

    fn is_running(&self) -> bool {
        self.runner.as_ref().is_some_and(Runner::is_running)
    }

    fn is_dirty(&self) -> bool {
        self.project.as_ref().is_some_and(Project::is_dirty)
    }

    fn info(&mut self, msg: impl Into<String>) {
        self.console.end_line();
        self.console.push(Kind::Info, &(msg.into() + "\n"));
    }

    fn error(&mut self, msg: impl Into<String>) {
        self.console.end_line();
        self.console.push(Kind::Err, &(msg.into() + "\n"));
    }

    fn editor_id(&self, idx: usize) -> Id {
        let p = self.project.as_ref().unwrap();
        Id::unique(("editor", p.path_of(idx)))
    }

    fn set_dark(&mut self, ctx: &Context, dark: bool) {
        self.settings.dark = dark;
        ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
        self.settings.save();
    }

    // ── project actions ───────────────────────────────────────────────────

    fn set_project(&mut self, project: Project) {
        self.close_project_quietly();
        if !project.loose {
            self.settings.add_recent(&project.dir.to_string_lossy());
            self.settings.save();
        }
        self.console.clear();
        self.stderr_buf.clear();
        if project.legacy {
            self.console.push(
                Kind::Hint,
                crate::lang::pick("This project was made with an older version that had a visual tkinter designer.\n\
                 gui.py is now shown as a normal file – the visual GUI designer no longer exists.\n", "Ce projet utilise une ancienne version avec un éditeur graphique tkinter. Le fichier gui.py s’ouvre désormais comme un fichier Python ordinaire.\n", "Dieses Projekt stammt aus einer älteren Version mit einem grafischen tkinter-Editor. Die Datei gui.py wird jetzt wie eine normale Python-Datei geöffnet.\n"),
            );
        }
        self.prefer_booklet = false;
        self.focus_code = false;
        self.search = search::Search::default();
        self.project = Some(project);
        self.goto = None;
        self.cursor_position = None;
        self.live.invalidate();
        self.active = 0;
        self.uml_stale = true;
        self.uml.fit_request = true;
        self.error_marker = None;
    }

    fn close_project_quietly(&mut self) {
        self.recovery.finish();
        if let Some(r) = self.runner.as_mut() {
            r.kill();
        }
        self.runner = None;
        if let Some(p) = self.project.as_mut() {
            let _ = p.save_meta();
        }
    }

    fn open_project(&mut self, dir: &Path) {
        match Project::open(dir) {
            Ok(p) => self.set_project(p),
            Err(e) => {
                self.settings.forget_recent(&dir.to_string_lossy());
                self.settings.save();
                self.dialog = Some(Dialog::Message(e));
            }
        }
    }

    /// Handle drops independently of which panels are visible. Open Python
    /// files first since that can switch layouts and reset panel preferences.
    fn handle_dropped_files(&mut self, ctx: &Context) {
        let files = ctx.input(|i| i.raw.dropped_files.clone());
        let mut dropped: Vec<_> = files.iter().map(|f| f.path()).filter(|p| crate::project::is_python_file(p)).map(Path::to_path_buf).collect();
        // … and files from "Open with EduPython" (a missing one gives a message).
        dropped.extend(crate::open_files::take());
        let mut errors = Vec::new();
        for path in dropped {
            let on_its_own = self.project.as_ref().is_none_or(|p| p.loose);
            let opened = match self.project.as_mut() {
                Some(p) => p.open_file(&path).map(|i| self.active = i),
                None => Project::open_single(&path).map(|p| self.set_project(p)),
            };
            match opened {
                Ok(()) if on_its_own => {
                    let full = std::path::absolute(&path).unwrap_or(path.clone());
                    self.settings.add_recent_file(&full.to_string_lossy());
                    self.settings.save();
                }
                Ok(()) => {}
                Err(e) => errors.push(e),
            }
            self.uml_stale = true;
        }
        let mut pdfs = files.iter().map(|f| f.path()).filter(|p| is_booklet_path(p));
        if let Some(path) = pdfs.next() {
            if pdfs.next().is_some() {
                errors.push(t("Drop one booklet PDF at a time.").to_owned());
            } else if let Err(e) = self.adopt_booklet(path) {
                errors.push(e);
            }
        }
        if !errors.is_empty() {
            self.dialog = Some(Dialog::Message(errors.join("\n")));
        }
    }

    /// Choose Python files; they open in tabs like dropped ones.
    fn open_file_dialog(&mut self) {
        let mut d = rfd::FileDialog::new().set_title(t("Open Python files")).add_filter("Python", &["py"]);
        let dir = self.project.as_ref().map(|p| p.dir.clone()).or_else(|| self.projects_folder());
        if let Some(dir) = dir.filter(|d| d.is_dir()) {
            d = d.set_directory(dir);
        }
        crate::open_files::push(d.pick_files().unwrap_or_default());
    }

    fn drop_hint(&self, ctx: &Context) {
        if self.dialog.is_some() { return; }
        let hint = ctx.input(|i| {
            let mut paths = i.raw.hovered_files.iter().filter_map(|f| f.path.as_deref());
            if paths.clone().any(is_booklet_path) {
                Some(if self.school.can_choose_booklet() { t("Drop to open this PDF as the booklet") } else { t(BOOKLET_LOCKED) })
            } else {
                paths.any(crate::project::is_python_file).then(|| t("Drop to open the Python file in a new tab"))
            }
        });
        let Some(hint) = hint else { return };
        egui::Area::new(Id::unique("drop_hint"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).inner_margin(24).show(ui, |ui| {
                    ui.label(RichText::new(hint).size(18.0).strong());
                });
            });
    }

    /// Ask about unsaved changes before doing `p`.
    fn request(&mut self, p: Pending) {
        if self.is_dirty() {
            self.dialog = Some(Dialog::Unsaved(p));
        } else {
            self.perform(p);
        }
    }

    /// The folder for projects: the one this user chose last, else the ini's.
    fn projects_folder(&self) -> Option<PathBuf> {
        self.settings.projects_folder.as_ref().map(PathBuf::from).filter(|d| d.is_dir()).or_else(|| self.school.projects_folder.clone())
    }

    /// Where the New Project dialog starts.
    fn new_project_location(&self) -> String {
        self.projects_folder()
            .or_else(|| self.project.as_ref().filter(|p| !p.loose).and_then(|p| p.dir.parent().map(Path::to_path_buf)))
            .or_else(dirs::document_dir)
            .map(|d| d.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// The project's name, or for single files the name of the file shown
    /// (their folder is not a project, so its name would only confuse).
    fn shown_name(&self) -> Option<String> {
        let p = self.project.as_ref()?;
        if p.loose {
            p.files.get(self.active.min(p.files.len().saturating_sub(1))).map(|f| f.name.clone())
        } else {
            Some(p.name())
        }
    }

    /// Where the New Python File dialog starts: next to the open file, else
    /// the folder chosen last, else the projects folder, else Documents.
    fn new_file_folder(&self) -> String {
        let beside_open_file = self.project.as_ref().filter(|p| p.loose).and_then(|p| p.path_of(self.active).parent().map(Path::to_path_buf));
        beside_open_file
            .or_else(|| self.settings.files_folder.as_ref().map(PathBuf::from).filter(|d| d.is_dir()))
            .or_else(|| self.projects_folder())
            .or_else(dirs::document_dir)
            .map(|d| d.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    /// New Python file on its own. Replacing an open project first asks
    /// about unsaved changes; next to open single files it opens in a new tab.
    fn new_python_file(&mut self) {
        if self.project.as_ref().is_some_and(|p| !p.loose) {
            self.request(Pending::NewPythonFile);
        } else {
            self.perform(Pending::NewPythonFile);
        }
    }

    /// The "+" tab button and Ctrl+T: a file in the project, or (for single
    /// files) a new Python file next to the open one.
    fn new_tab_file(&mut self) {
        match &self.project {
            Some(p) if p.loose => self.new_python_file(),
            Some(_) => self.dialog = Some(Dialog::NewFile { name: String::new(), error: String::new() }),
            None => {}
        }
    }

    fn open_recent_file(&mut self, file: &str) {
        if Path::new(file).is_file() {
            crate::open_files::push(vec![PathBuf::from(file)]);
        } else {
            self.settings.forget_recent(file);
            self.settings.save();
            self.dialog = Some(Dialog::Message(t("File unavailable. Reconnect the drive and open it again.").into()));
        }
    }

    fn perform(&mut self, p: Pending) {
        match p {
            Pending::Close => {
                self.allow_close = true;
            }
            Pending::NewPythonFile => {
                let folder = self.new_file_folder();
                let free = (1..).map(|n| if n == 1 { "main.py".to_string() } else { format!("main{n}.py") });
                let name = free.take(100).find(|n| !Path::new(&folder).join(n).exists()).unwrap_or_default();
                self.dialog = Some(Dialog::NewPythonFile {
                    name,
                    template: Template::Empty,
                    offered: folder.clone(),
                    folder,
                    error: String::new(),
                });
            }
            Pending::NewProject => {
                let location = self.new_project_location();
                self.dialog = Some(Dialog::NewProject {
                    name: String::new(),
                    file: "main.py".into(),
                    location,
                    template: Template::PygameSkeleton,
                    error: String::new(),
                });
            }
            Pending::OpenProject(dir) => {
                let dir = dir.or_else(|| {
                    let mut d = rfd::FileDialog::new().set_title(t("Open a project folder"));
                    if let Some(f) = self.projects_folder().filter(|f| f.is_dir()) {
                        d = d.set_directory(f);
                    }
                    d.pick_folder()
                });
                if let Some(dir) = dir {
                    self.open_project(&dir);
                }
            }
        }
    }

    fn save(&mut self) -> bool {
        let Some(p) = self.project.as_ref() else { return true };
        let indices: Vec<_> = (0..p.files.len()).collect();
        let ok = self.save_indices(&indices, !p.loose);
        self.live.saved = ok;
        ok
    }

    fn retry_setup(&mut self, ctx: &Context) {
        let days = self.school.recovery_days;
        self.school = SchoolConfig::load(self.config_arg.as_deref());
        if days != self.school.recovery_days {
            self.recovery.finish();
            self.recovery = crate::recovery::Recovery::new(self.school.recovery_days);
        }
        self.school.apply_booklet_override(self.booklet_arg.as_deref());
        (self.booklet, self.booklet_rx) = setup_booklet(&self.school, &mut self.settings, ctx);
        self.booklet_error = None;
        self.redetect_python(ctx);
    }

    // ── running ───────────────────────────────────────────────────────────

    /// Look for Python again (in the background).
    fn redetect_python(&mut self, ctx: &Context) {
        let custom = if self.school.allow_change { self.settings.python_command.clone() } else { None };
        self.python = None;
        self.preparing_python = crate::runtime::embedded_needs_unpack();
        self.python_rx = self.school.setup_error.is_none().then(|| python::detect_async(self.school.clone(), custom, ctx.clone()));
    }

    fn python_ready(&mut self) -> Option<PythonInfo> {
        if let Some(msg) = self.school.setup_error.clone() {
            self.error(t(&msg));
            return None;
        }
        match &self.python {
            None => {
                self.info(if self.preparing_python {
                    t("Still preparing Python… try again in a moment.")
                } else {
                    t("Still looking for Python… try again in a moment.")
                });
                None
            }
            Some(info) if info.source == Source::NotFound => {
                if self.school.allow_change {
                    self.error(
                        t("No Python 3 interpreter was found. Install Python from python.org, or choose one in File > Python Interpreter…"),
                    );
                } else {
                    self.error(t("No Python 3 interpreter was found. Please tell your teacher."));
                }
                None
            }
            Some(info) => Some(info.clone()),
        }
    }

    /// Run the file that is open in the editor.
    fn run(&mut self, ctx: &Context) {
        self.run_file(self.active, ctx);
    }

    fn run_main(&mut self, ctx: &Context) {
        let Some(p) = self.project.as_mut().filter(|p| !p.loose) else {return};
        match p.member_index(&p.main_file.clone()) {
            Ok(i) => self.run_file(i, ctx),
            Err(e) => self.error(e),
        }
    }

    fn run_file(&mut self, idx: usize, ctx: &Context) {
        if self.is_running() || self.project.is_none() {
            return;
        }
        if !self.save_for_run(idx) {
            return;
        }
        let Some(info) = self.python_ready() else { return };
        let p = self.project.as_ref().unwrap();
        let path = p.path_of(idx);
        let script = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        // Dropped files run in their own folder, so their imports and data files work.
        let dir = path.parent().map(Path::to_path_buf).unwrap_or_else(|| p.dir.clone());
        self.console.clear();
        self.stderr_buf.clear();
        self.error_marker = None;
        self.console.push(Kind::Info, &format!("{} {script}   ({})\n", t("Running"), info.version));
        match Runner::start(&info.exec, &dir, &["--", &script], ctx) {
            Ok(r) => {
                self.runner = Some(r);
                self.run_kind = RunKind::Program;
            }
            Err(e) => self.error(e),
        }
    }

    fn install_pygame(&mut self, ctx: &Context) {
        if self.is_running() || !self.school.allow_install {
            return;
        }
        let Some(info) = self.python_ready() else { return };
        let dir = self.project.as_ref().map(|p| p.dir.clone()).unwrap_or_else(std::env::temp_dir);
        self.console.clear();
        self.info(crate::lang::tr!("Installing pygame-ce for {} …", "Installation de pygame-ce pour {}…", "pygame-ce wird für {} installiert…", info.exec.display()));
        match Runner::start(&info.exec, &dir, &["-m", "pip", "install", "--upgrade", "pygame-ce"], ctx) {
            Ok(r) => {
                self.runner = Some(r);
                self.run_kind = RunKind::PipInstall;
            }
            Err(e) => self.error(e),
        }
    }

    /// Build a stand-alone program of the open file with Nuitka (asks where
    /// to save it). Nuitka's messages appear in the console.
    fn build_exe(&mut self, console: bool, ctx: &Context) {
        if !self.school.allow_build || self.is_running() || self.project.is_none() || !self.save_for_run(self.active) {
            return;
        }
        let Some(info) = self.python_ready() else { return };
        let p = self.project.as_ref().unwrap();
        let idx = self.active.min(p.files.len().saturating_sub(1));
        let path = p.path_of(idx);
        let source = p.files[idx].text.clone();
        let script = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let dir = path.parent().map(Path::to_path_buf).unwrap_or_else(|| p.dir.clone());
        let name = crate::build_exe::program_name(&path);
        let Some(dest) = rfd::FileDialog::new().set_title(t("Save the program as")).set_directory(&dir).set_file_name(&name).save_file()
        else {
            return;
        };
        if dest.extension().is_some_and(|x| x.eq_ignore_ascii_case("py")) || p.index_of_path(&dest).is_some() {
            self.error(t("Choose a destination outside the source files."));
            return;
        }
        let work = crate::build_exe::work_dir();
        let plugin = match crate::build_exe::prepare(&work, console) {
            Ok(p) => p,
            Err(e) => return self.error(e),
        };
        let args = crate::build_exe::nuitka_args(&script, &work, &name, console, &source, plugin.as_deref());
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        self.console.clear();
        self.stderr_buf.clear();
        self.error_marker = None;
        self.console.push(Kind::Info, &crate::lang::tr!("Building {name} from {script} with Nuitka…\n", "Compilation de {name} à partir de {script} avec Nuitka…\n", "{name} wird aus {script} mit Nuitka erstellt…\n"));
        self.console.push(
            Kind::Info,
            t("This takes a few minutes. The first time, Nuitka may also download a C compiler (about 150 MB).\n"),
        );
        match Runner::start(&info.exec, &dir, &args, ctx) {
            Ok(r) => {
                self.runner = Some(r);
                self.run_kind = RunKind::BuildExe;
                self.build = Some(BuildJob { work, name, dest, started: std::time::Instant::now() });
            }
            Err(e) => self.error(e),
        }
    }

    fn after_build(&mut self, code: Option<i32>) {
        let Some(job) = self.build.take() else { return };
        if code != Some(0) {
            let _ = std::fs::remove_dir_all(&job.work);
            // `python -m nuitka` says "No module named nuitka" (no quotes).
            if self.stderr_buf.contains("No module named nuitka") || missing_module(&self.stderr_buf).as_deref() == Some("nuitka") {
                let python = self.python.as_ref().map(|p| p.exec.display()).unwrap_or_else(|| "python".into());
                self.console.push(
                    Kind::Hint,
                    &crate::lang::tr!(
                        "Nuitka is not installed in this Python. The built-in Python of EduPython has it; \
                         otherwise install it with:\n    \"{python}\" -m pip install \"nuitka[onefile]\"\n", "Nuitka est absent de cet interpréteur. Utilise Python intégré ou installe Nuitka avec la commande suivante.\n    \"{python}\" -m pip install \"nuitka[onefile]\"\n", "Nuitka ist in diesem Python nicht installiert. Verwende das mitgelieferte Python von EduPython oder installiere Nuitka mit:\n    \"{python}\" -m pip install \"nuitka[onefile]\"\n"
                    ),
                );
            }
            self.error(if code.is_some() { t("── Building the program failed (see the messages above) ──") } else { t("── Build stopped ──") });
            self.status.clear();
            return;
        }
        match crate::build_exe::finish(&job.work, &job.name, &job.dest) {
            Ok(()) => {
                let secs = job.started.elapsed().as_secs();
                self.info(crate::lang::tr!("── Saved {} (in {}:{:02}) ──", "── {} enregistré (en {}:{:02}) ──", "── {} gespeichert (in {}:{:02}) ──", job.dest.display(), secs / 60, secs % 60));
                self.console.push(
                    Kind::Hint,
                    t("Files the program opens itself (images, sounds, .txt) must be next to it, as they were next to the .py file.\n"),
                );
                self.status = crate::lang::tr!("Program saved: {}", "Programme enregistré dans {}", "Programm gespeichert: {}", job.dest.display());
                crate::build_exe::reveal(&job.dest);
            }
            Err(e) => {
                self.error(e);
                self.status.clear();
            }
        }
    }

    fn stop(&mut self) {
        if let Some(r) = self.runner.as_mut() {
            if r.is_running() {
                r.kill();
                self.console.end_line();
                self.console.push(Kind::Info, t("Stopped\n"));
            }
        }
    }

    fn poll_runner(&mut self, ctx: &Context) {
        // Nuitka is silent for minutes: the clock next to the spinner shows
        // that it still works, so repaint every second.
        if self.build.is_some() && self.is_running() {
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }
        let Some(r) = self.runner.as_mut() else { return };
        let events = r.poll();
        if events.len() == 16 { ctx.request_repaint(); }
        for ev in events {
            match ev {
                RunEvent::Stdout(s) => {
                    self.console.push(Kind::Out, &s);
                    if !s.ends_with('\n') {
                        // probably an input() prompt
                        self.console.focus_input = true;
                    }
                }
                RunEvent::Stderr(s) => {
                    crate::console::append_tail(&mut self.stderr_buf, &s);
                    if self.run_kind == RunKind::BuildExe {
                        // Nuitka writes all its messages to stderr; they are not errors.
                        self.console.push(Kind::Out, &s);
                        if s.contains("Backend C compiler:") {
                            self.console.push(
                                Kind::Hint,
                                crate::lang::pick("Now the C code is compiled. This is the longest step and Nuitka shows no progress \
                                 meanwhile: the first time on a PC it can take 10 minutes or more.\n", "Compilation du code C en cours. Cette étape sans indicateur de progression peut prendre plus de dix minutes la première fois.\n", "Jetzt wird der C-Code kompiliert. Das ist der längste Schritt, und Nuitka zeigt dabei keinen Fortschritt an. Beim ersten Mal kann es 10 Minuten oder länger dauern.\n"),
                            );
                        }
                    } else {
                        self.console.push(Kind::Err, &s);
                    }
                }
                RunEvent::Exit(code) => {
                    self.console.end_line();
                    self.after_exit(code, ctx);
                }
            }
        }
    }

    fn after_exit(&mut self, code: Option<i32>, ctx: &Context) {
        if self.run_kind == RunKind::PipInstall {
            self.info(t("Checking Python again…"));
            self.redetect_python(ctx);
            return;
        }
        if self.run_kind == RunKind::BuildExe {
            self.after_build(code);
            return;
        }
        // Mark the last line of *our* code mentioned in the traceback.
        let mut marker = None;
        let links: Vec<_> = self.stderr_buf.lines().filter_map(parse_traceback_location).collect();
        for (path, l) in links.into_iter().rev() {
            if let Some(idx) = self.project_file_for(&path) {
                marker = Some((self.project.as_ref().unwrap().files[idx].name.clone(), l));
                break;
            }
        }
        if let Some((file, line)) = &marker {
            let msg = self.stderr_buf.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").to_string();
            self.console.push(Kind::Hint, &format!("{} {file}, {} {line}: {}\n", t("Problem in"), t("line"), crate::lang::python_message(&msg)));
            if let Some(hint) = crate::lang::hint(&msg) {
                self.console.push(Kind::Hint, &format!("{hint}\n"));
            }
            if let Some(idx) = self.project.as_ref().unwrap().index_of(file) {
                self.active = idx;
                self.uml_stale = true;
                self.goto = Some((idx, *line));
            }
        }
        if let Some(module) = missing_module(&self.stderr_buf) {
            let tip = if module == "pygame" && self.school.allow_install {
                t("Tip: pygame is not installed. Click the Python version in the toolbar to install it.\n").to_string()
            } else {
                crate::lang::tr!("Tip: the package '{module}' is not installed on this computer. Ask your teacher.\n", "Le module « {module} » est introuvable sur cet ordinateur. Demande à ton professeur.\n", "Tipp: Das Paket „{module}“ ist auf diesem Computer nicht installiert. Frage deine Lehrkraft.\n")
            };
            self.console.push(Kind::Hint, &tip);
        }
        self.error_marker = marker;
        match code {
            Some(0) => self.info(t("── Program finished ──")),
            Some(c) => self.info(crate::lang::tr!("── Program finished with exit code {c} ──", "── Programme terminé avec le code de sortie {c} ──", "── Programm mit Exit-Code {c} beendet ──")),
            None => {}
        }
    }

    /// Map a path printed by Python to one of the project's files.
    fn project_file_for(&mut self, path: &str) -> Option<usize> {
        let p = self.project.as_mut()?;
        let path = Path::new(path);
        let name = path.file_name()?.to_str()?;
        match path.parent().filter(|d| !d.as_os_str().is_empty()) {
            None => p.index_of(name).or_else(|| p.member_index(name).ok()),
            Some(_) => p.index_of_path(path).or_else(|| {
                if path.parent() == Some(p.dir.as_path()) { p.member_index(name).ok() } else { None }
            }),
        }
    }

    // ── UML → code ────────────────────────────────────────────────────────

    fn find_class(&self, name: &str) -> Option<ClassInfo> {
        self.classes.iter().find(|c| c.name == name).cloned()
    }

    /// Apply an edit to the file that defines `class`.
    fn edit_class(
        &mut self,
        class: &str,
        f: impl FnOnce(&str, usize) -> Option<(String, usize)>,
    ) -> Result<(), String> {
        let c = self.find_class(class).ok_or_else(|| crate::lang::tr!("Class {class} not found.", "Classe {class} introuvable.", "Klasse {class} nicht gefunden."))?;
        let p = self.project.as_mut().ok_or(t("No project"))?;
        let idx = if let Some(i) = p.index_of(&c.file) { i } else {
            if !self.check_files(&[], true) { return Err(t("Review the project changes first.").into()); }
            self.project.as_mut().unwrap().member_index(&c.file)?
        };
        if !self.check_files(&[idx], false) { return Err(t("Review the file changes first.").into()); }
        let p = self.project.as_mut().unwrap();
        let (text, line) = f(&p.files[idx].text, c.line).ok_or(t("Could not find the class in the code."))?;
        let info = self.python.as_ref().filter(|i| i.source != Source::NotFound).ok_or(t("Python must be ready to check the proposed changes."))?;
        python::syntax_check(&info.exec, &text)?;
        p.files[idx].text = text;
        self.active = idx;
        self.goto = Some((idx, line));
        self.uml_stale = true;
        Ok(())
    }

    fn add_class(&mut self, name: &str, own_file: bool, add_import: bool) -> Result<(), String> {
        if !codegen::is_valid_identifier(name) {
            return Err(t("The class name must be a valid Python name (letters, digits, _).").into());
        }
        if self.find_class(name).is_some() {
            return Err(crate::lang::tr!("A class called {name} already exists.", "Une classe nommée {name} existe déjà.", "Eine Klasse namens {name} gibt es bereits."));
        }
        let p = self.project.as_mut().ok_or(t("No project"))?;
        let origin = if p.loose || p.files[self.active].external.is_some() {
            self.active
        } else if own_file && add_import {
            let main = p.main_file.clone();
            p.member_index(&main)?
        } else { self.active };
        let dir = p.path_of(origin).parent().ok_or(t("No folder"))?.to_owned();
        let file = python_file_name(&name.to_lowercase());
        let path = if own_file { dir.join(file?) } else { p.path_of(origin) };
        let idx = match p.index_of_path(&path) {
            Some(i) => Some(i),
            None if path.exists() => Some(p.open_file(&path)?),
            None => None,
        };
        let indices = [origin, idx.unwrap_or(origin)];
        if !self.check_files(&indices, false) { return Err(t("Review the file changes first.").into()); }
        let p = self.project.as_mut().unwrap();
        let src = idx.map(|i| p.files[i].text.as_str()).unwrap_or("");
        if parse_project([("target.py",src)]).iter().any(|c|c.name == name) {
            return Err(crate::lang::tr!("This file already contains {name}.", "Ce fichier contient déjà {name}.", "Diese Datei enthält bereits {name}."));
        }
        let (text, line) = codegen::add_class(src, name, None);
        let info = self.python.as_ref().filter(|i| i.source != Source::NotFound).ok_or(t("Python must be ready to check the proposed changes."))?;
        python::syntax_check(&info.exec, &text)?;
        let import = format!("from {} import {name}", name.to_lowercase());
        let target = &p.files[origin].text;
        let with_import = if own_file && add_import && idx != Some(origin) && !target.lines().any(|l| l.trim() == import) {
            let updated = insert_import(target, &import);
            python::syntax_check(&info.exec, &updated)?;
            Some(updated)
        } else { None };
        let idx = match idx {
            Some(i) => i,
            None => {
                crate::project::create_new(&path, b"").map_err(|e| e.to_string())?;
                p.open_file(&path)?
            }
        };
        if let Some(updated) = with_import { p.files[origin].text = updated; }
        p.files[idx].text = text;
        self.active = idx;
        self.goto = Some((idx, line));
        self.uml_stale = true;
        Ok(())
    }

    fn handle_uml_action(&mut self, action: UmlAction) {
        match action {
            UmlAction::Goto { file, line } => {
                if let Some(idx) = self.project.as_mut().and_then(|p| p.index_of(&file).or_else(|| p.member_index(&file).ok())) {
                    self.active = idx;
                    self.goto = Some((idx, line));
                }
            }
            UmlAction::AddClass => {
                self.dialog = Some(Dialog::AddClass {
                    name: String::new(),
                    own_file: true,
                    add_import: true,
                    error: String::new(),
                })
            }
            UmlAction::AddAttribute { class } => {
                self.dialog = Some(Dialog::AddAttribute {
                    class,
                    name: String::new(),
                    ty: String::new(),
                    as_param: false,
                    error: String::new(),
                })
            }
            UmlAction::AddMethod { class } => {
                self.dialog = Some(Dialog::AddMethod {
                    class,
                    name: String::new(),
                    params: String::new(),
                    ret: String::new(),
                    constructor: false,
                    error: String::new(),
                })
            }
            UmlAction::AddConstructor { class } => {
                self.dialog = Some(Dialog::AddMethod {
                    class,
                    name: "__init__".into(),
                    params: String::new(),
                    ret: String::new(),
                    constructor: true,
                    error: String::new(),
                })
            }
            UmlAction::DeleteMethod { class, line, name } => {
                self.dialog = Some(Dialog::ConfirmDeleteMethod { class, line, name })
            }
            UmlAction::ExportSvg => self.export_svg(),
            UmlAction::LayoutChanged => {
                if let Some(p) = self.project.as_mut() {
                    p.mark_meta_dirty();
                    let _ = p.save_meta();
                }
            }
        }
    }

    /// Show a PDF the pupil chose or dropped: copied to the app-data folder
    /// (so it also works offline and when the original is deleted) and remembered.
    fn adopt_booklet(&mut self, src: &Path) -> Result<(), String> {
        if !self.school.can_choose_booklet() {
            return Err(t(BOOKLET_LOCKED).to_owned());
        }
        let path = crate::runtime::adopt_booklet(src, self.school.managed)?;
        let title = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let saved = path.to_string_lossy().into_owned();
        if self.school.managed {
            self.settings.school_booklet = self.school.source.clone().map(|config| (config, saved));
        } else {
            self.settings.booklet_file = Some(saved);
        }
        self.settings.booklet_page = 0;
        self.booklet = Some(Booklet::new(path, title, 0));
        self.booklet_error = None;
        self.school.booklet_error = None;
        self.booklet_rx = None;
        self.set_panel(true, true);
        Ok(())
    }

    fn choose_booklet(&mut self) {
        let mut picker = rfd::FileDialog::new().set_title(t("Open booklet PDF…")).add_filter("PDF", &["pdf"]);
        if let Some(d) = dirs::download_dir() {
            picker = picker.set_directory(d);
        }
        if let Some(path) = picker.pick_file() {
            if let Err(e) = self.adopt_booklet(&path) {
                self.dialog = Some(Dialog::Message(e));
            }
        }
    }

    /// Booklet panel when no booklet was found: download it, drop or choose a
    /// PDF, and (folded) how IT installs it for everybody.
    fn missing_booklet(&mut self, ui: &mut Ui) {
        if let Some(e) = self.school.setup_error.as_ref().or(self.school.booklet_error.as_ref().filter(|_| self.school.booklet_blocked())) {
            ui.label(t(e));
            if ui.button(t("Retry school setup")).clicked() { self.retry_setup(ui.ctx()); }
            return;
        }
        let dragging = ui.ctx().input(|i| i.raw.hovered_files.iter().any(|f| f.path.as_deref().is_some_and(is_booklet_path)));

        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(12.0);
            ui.heading(t("No booklet yet"));
            ui.add_space(6.0);
            ui.label(t("The booklet (Python reference, a PDF) is shown here. Add it once, EduPython keeps it."));
            if self.booklet_rx.is_some() {
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(t("Downloading the booklet…"));
                });
            }
            if let Some(e) = &self.booklet_error {
                ui.add_space(6.0);
                ui.label(RichText::new(t(e.as_str())).color(ui.visuals().warn_fg_color));
            }

            ui.add_space(14.0);
            ui.label(RichText::new(t("Online")).strong());
            if ui
                .add_enabled(self.school.allow_downloads && self.booklet_rx.is_none(), egui::Button::new(t("Download the booklet")))
                .on_hover_text(t("From edupython.lu (or gashi.lu if that does not answer)"))
                .clicked()
            {
                self.booklet_error = None;
                self.booklet_rx = Some(crate::runtime::download_booklet(ui.ctx().clone()));
            }

            ui.add_space(14.0);
            ui.label(RichText::new(t("Offline: you already have the PDF")).strong());
            let stroke_color = if dragging { ui.visuals().selection.stroke.color } else { ui.visuals().widgets.noninteractive.bg_stroke.color };
            let fill = if dragging { ui.visuals().selection.bg_fill.gamma_multiply(0.3) } else { Color32::TRANSPARENT };
            egui::Frame::new()
                .stroke(egui::Stroke::new(if dragging { 2.0 } else { 1.0 }, stroke_color))
                .fill(fill)
                .corner_radius(8)
                .inner_margin(16)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new(if dragging { t("Drop it here") } else { t("Drag the PDF here") }).size(16.0));
                        ui.add_space(6.0);
                        ui.label(RichText::new(t("or")).weak());
                        ui.add_space(6.0);
                        if ui.button(t("Choose the PDF…")).clicked() {
                            self.choose_booklet();
                        }
                    });
                });
            ui.label(RichText::new(t("EduPython keeps a copy, so it also works offline.")).weak());

            ui.add_space(14.0);
            egui::CollapsingHeader::new(t("For IT: install it for all users")).default_open(false).show(ui, |ui| {
                ui.label(t("Any one of these. EduPython checks them at start, so restart it afterwards."));
                ui.add_space(6.0);
                let folder = crate::config::program_folder().filter(|_| self.school.show_paths);
                let store = crate::config::is_store_app();
                ui.label(if store {
                    crate::lang::tr!("1. Put the PDF, named {}, in this folder (with {}, if any):", "1. Placez le PDF nommé {} dans ce dossier avec {} si ce fichier existe.", "1. Legen Sie das PDF mit dem Namen {} in diesen Ordner (neben {}, falls vorhanden):", crate::config::DEFAULT_BOOKLET, crate::config::INI_NAME)
                } else {
                    crate::lang::tr!("1. Put the PDF, named {}, next to EduPython:", "1. Placez le PDF nommé {} à côté d’EduPython.", "1. Legen Sie das PDF mit dem Namen {} neben EduPython:", crate::config::DEFAULT_BOOKLET)
                });
                let where_ = folder.map(|f| f.display().to_string()).unwrap_or_else(|| t("(the folder of EduPython)").into());
                ui.add(egui::Label::new(RichText::new(where_).monospace()).selectable(true));
                ui.add_space(6.0);
                ui.label(if store {
                    crate::lang::tr!("2. Or name it in {} (in that folder or given with --config):", "2. Indiquez son nom dans {} (dans ce dossier ou via --config).", "2. Oder geben Sie es in {} an (in diesem Ordner oder über --config):", crate::config::INI_NAME)
                } else {
                    crate::lang::tr!("2. Or name it in {} (next to EduPython or given with --config):", "2. Indiquez son nom dans {} (à côté d’EduPython ou via --config).", "2. Oder geben Sie es in {} an (neben EduPython oder über --config):", crate::config::INI_NAME)
                });
                ui.add(egui::Label::new(RichText::new("[booklet]\nfile = Python reference.pdf\ntitle = Python Reference Guide").monospace()).selectable(true));
                ui.add_space(6.0);
                ui.label(t("3. Or give it in the shortcut (Target field):"));
                let exe = if store { "edupython.exe" } else { "EduPython.exe" };
                ui.add(
                    egui::Label::new(RichText::new(format!("{exe} --booklet \"\\\\server\\share\\Python reference.pdf\"")).monospace())
                        .selectable(true),
                );
            });
        });
    }

    fn export_svg(&mut self) {
        let Some(p) = self.project.as_ref() else { return };
        let svg = svg::export(&self.classes, &p.uml_positions);
        let Some(path) = rfd::FileDialog::new()
            .set_title(t("Export UML diagram"))
            .add_filter(t("SVG image"), &["svg"])
            .set_directory(&p.dir)
            .set_file_name(format!("{}_uml.svg", p.name()))
            .save_file()
        else {
            return;
        };
        if !path.extension().is_some_and(|x| x.eq_ignore_ascii_case("svg")) {
            self.error(t("Choose an .svg file."));
            return;
        }
        match crate::project::atomic_write(&path, svg.as_bytes()) {
            Ok(()) => self.info(crate::lang::tr!("UML diagram saved to {}", "Diagramme UML enregistré dans {}", "UML-Diagramm gespeichert in {}", path.display())),
            Err(e) => self.error(crate::lang::tr!("Could not save the diagram: {e}", "Impossible d’enregistrer le diagramme. {e}", "Das Diagramm konnte nicht gespeichert werden: {e}")),
        }
    }

    // ── UI: menu / toolbar ────────────────────────────────────────────────

    fn shortcuts(&mut self, ctx: &Context) {
        let cmd = Modifiers::COMMAND;
        let pressed = |s: KeyboardShortcut| ctx.input_mut(|i| i.consume_shortcut(&s));
        if pressed(shortcut(cmd, Key::S)) {
            self.save();
        }
        // Before Ctrl+N, which would also match with Shift.
        if pressed(shortcut(cmd | Modifiers::SHIFT, Key::N)) {
            self.request(Pending::NewProject);
        }
        if pressed(shortcut(cmd, Key::N)) {
            self.new_python_file();
        }
        // Before Ctrl+O, which would also match with Shift.
        if pressed(shortcut(cmd | Modifiers::SHIFT, Key::O)) {
            self.open_file_dialog();
        }
        if pressed(shortcut(cmd, Key::O)) {
            self.request(Pending::OpenProject(None));
        }
        if self.project.is_some() && pressed(shortcut(Modifiers::NONE, Key::F6)) { self.run_main(ctx); }
        if self.project.is_some() && pressed(shortcut(Modifiers::NONE, Key::F11)) { self.focus_code = !self.focus_code; }
        if pressed(shortcut(cmd | Modifiers::SHIFT, Key::F)) || (self.project.is_none() && pressed(shortcut(cmd, Key::F))) {
            self.set_panel(true, true);
            if let Some(b) = self.booklet.as_mut() {
                b.focus_search();
            }
        }
        if self.project.is_some() && (pressed(shortcut(cmd, Key::F)) || pressed(shortcut(cmd, Key::H))) {
            self.search.start();
        }
        if self.project.is_some() && pressed(shortcut(cmd, Key::P)) {
            self.begin_print(false);
        }
        if self.project.is_some() && pressed(shortcut(cmd, Key::T)) {
            self.new_tab_file();
        }
        if self.project.is_some() && pressed(shortcut(cmd, Key::W)) {
            self.dialog = Some(Dialog::ConfirmCloseFile { idx: self.active });
        }
        if pressed(shortcut(Modifiers::SHIFT, Key::F5)) || pressed(shortcut(cmd | Modifiers::SHIFT, Key::Period)) {
            self.stop();
        }
        // Ctrl+F5 / Ctrl+Shift+R used to mean "run this file"; Run now always does that.
        if [shortcut(Modifiers::NONE, Key::F5), shortcut(cmd, Key::R), shortcut(cmd, Key::F5), shortcut(cmd | Modifiers::SHIFT, Key::R)]
            .into_iter()
            .any(|k| pressed(k))
        {
            self.run(ctx);
        }
        if pressed(shortcut(cmd | Modifiers::ALT, Key::Equals)) || pressed(shortcut(cmd | Modifiers::ALT, Key::Plus)) {
            self.settings.editor_font_size = (self.settings.editor_font_size + 1.0).min(40.0);
        }
        if pressed(shortcut(cmd | Modifiers::ALT, Key::Minus)) {
            self.settings.editor_font_size = (self.settings.editor_font_size - 1.0).max(9.0);
        }
    }

    fn menu_bar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let has_project = self.project.is_some();
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button(t("File"), |ui| {
                if ui.add(egui::Button::new(t("New Python File…")).shortcut_text(ctx.format_shortcut(&shortcut(Modifiers::COMMAND, Key::N)))).clicked() {
                    self.new_python_file();
                }
                if ui.add(egui::Button::new(t("Open Python File…")).shortcut_text(ctx.format_shortcut(&shortcut(Modifiers::COMMAND | Modifiers::SHIFT, Key::O)))).clicked() {
                    self.open_file_dialog();
                }
                if ui.add_enabled(self.school.can_choose_booklet(), egui::Button::new(t("Open booklet PDF…")))
                    .on_disabled_hover_text(t(BOOKLET_LOCKED)).clicked() {
                    self.choose_booklet();
                }
                ui.separator();
                if ui.add(egui::Button::new(t("New Project…")).shortcut_text(ctx.format_shortcut(&shortcut(Modifiers::COMMAND | Modifiers::SHIFT, Key::N)))).clicked() {
                    self.request(Pending::NewProject);
                }
                if ui.add(egui::Button::new(t("Open Project…")).shortcut_text(ctx.format_shortcut(&shortcut(Modifiers::COMMAND, Key::O)))).clicked() {
                    self.request(Pending::OpenProject(None));
                }
                let recent_files = self.settings.recent_files.clone();
                let recent_projects = self.settings.recent_projects.clone();
                ui.add_enabled_ui(!recent_files.is_empty() || !recent_projects.is_empty(), |ui| {
                    ui.menu_button(t("Open Recent"), |ui| {
                        for r in &recent_files {
                            if ui.button(recent_label(r, self.school.show_paths)).clicked() {
                                self.open_recent_file(r);
                            }
                        }
                        if !recent_files.is_empty() && !recent_projects.is_empty() {
                            ui.separator();
                        }
                        for r in recent_projects {
                            if ui.button(recent_label(&r, self.school.show_paths)).clicked() {
                                self.request(Pending::OpenProject(Some(PathBuf::from(&r))));
                            }
                        }
                    });
                });
                if (!self.settings.recent_files.is_empty() || !self.settings.recent_projects.is_empty()) && ui.button(t("Clear history")).clicked() {
                    self.settings.clear_history();
                    self.settings.save();
                    self.console.clear();
                }
                if ui.add_enabled(has_project, egui::Button::new(t("Save")).shortcut_text(ctx.format_shortcut(&shortcut(Modifiers::COMMAND, Key::S)))).clicked() {
                    self.save();
                }
                ui.separator();
                // Single files: New Python File does the same (next to the open file).
                if self.project.as_ref().is_some_and(|p| !p.loose)
                    && ui.add(egui::Button::new(t("New File in Project…")).shortcut_text(ctx.format_shortcut(&shortcut(Modifiers::COMMAND, Key::T)))).clicked()
                {
                    self.new_tab_file();
                }
                if ui.add_enabled(has_project, egui::Button::new(t("Print…")).shortcut_text(ctx.format_shortcut(&shortcut(Modifiers::COMMAND, Key::P)))).clicked() {
                    self.begin_print(false);
                }
                if ui.add_enabled(has_project, egui::Button::new(t("Export as PDF…"))).clicked() {
                    self.begin_print(true);
                }
                if ui.add_enabled(has_project, egui::Button::new(t("Export assignment ZIP…"))).clicked() {
                    self.begin_print(true);
                    if let Some(Dialog::Print{zip,..}) = &mut self.dialog { *zip=true; }
                }
                if self.school.allow_build && !self.beginner() && ui.add_enabled(has_project && !self.is_running(), egui::Button::new(crate::build_exe::menu_label())).clicked() {
                    let p = self.project.as_ref().unwrap();
                    let text = p.files.get(self.active).map(|f| f.text.as_str()).unwrap_or("");
                    self.dialog = Some(Dialog::BuildExe { console: crate::build_exe::needs_console(text) });
                }
                ui.separator();
                if ui.button(if self.school.allow_change { t("Python Interpreter…") } else { t("Python Interpreter") }).clicked() {
                    let input = self
                        .settings
                        .python_command
                        .clone()
                        .or_else(|| self.python.as_ref().map(|p| p.exec.command.clone()))
                        .unwrap_or_default();
                    self.dialog = Some(Dialog::Python { input, error: String::new() });
                }
                ui.separator();
                if ui.button(t("Quit")).clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            });
            ui.menu_button(t("Edit"), |ui| {
                if ui.add_enabled(has_project, egui::Button::new(t("Find and replace…")).shortcut_text("Ctrl+F")).clicked() {
                    self.search.start();
                }
                if ui.button(t("Search booklet")).clicked() {
                    self.set_panel(true,true);
                    if let Some(b)=self.booklet.as_mut(){b.focus_search();}
                }
                // No project open (start screen): nothing to undo. `editor_id`
                // needs a project, so only ask for it when there is one.
                let id = self.project.as_ref().and_then(|p| p.files.get(self.active)).map(|_| self.editor_id(self.active));
                let (can_undo, can_redo) = match (&self.project, id) {
                    (Some(p), Some(id)) => p.files.get(self.active).map_or((false, false), |f| editor::can_undo_redo(&ctx, id, &f.text)),
                    _ => (false, false),
                };
                let undo = ui.add_enabled(can_undo, egui::Button::new(t("Undo")).shortcut_text(ctx.format_shortcut(&shortcut(Modifiers::COMMAND, Key::Z)))).clicked();
                let redo = ui
                    .add_enabled(can_redo, egui::Button::new(t("Redo")).shortcut_text(ctx.format_shortcut(&shortcut(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z))))
                    .clicked();
                if (undo || redo)
                    && let Some(id) = id
                    && let Some(f) = self.project.as_mut().and_then(|p| p.files.get_mut(self.active))
                    && editor::undo_redo(&ctx, id, &mut f.text, redo)
                {
                    self.uml_stale = true;
                }
            });
            ui.menu_button(t("View"), |ui| {
                let mut dark = self.settings.dark;
                if ui.checkbox(&mut dark, t("Dark mode")).changed() {
                    self.set_dark(&ctx, dark);
                }
                if self.school.profile == "auto" {
                    ui.menu_button(t("Layout"), |ui| {
                        for (value,label) in [("auto","Automatic"),("beginner","Beginner (2CB)"),("advanced","Advanced (1CB)")] {
                            if ui.selectable_label(self.settings.layout == value, t(label)).clicked() {
                                self.settings.layout=value.into();
                                self.focus_code=false;
                                self.prefer_booklet=false;
                                self.settings.save();
                            }
                        }
                    });
                }
                let (mut uml, mut booklet) = self.panel_prefs();
                if ui.checkbox(&mut uml, t("UML class diagram")).changed() { self.set_panel(false,uml); }
                if ui.checkbox(&mut booklet, t("Booklet")).changed() { self.set_panel(true,booklet); }
                if ui.checkbox(&mut self.settings.uml_grid, t("UML grid")).changed() { self.settings.save(); }
                ui.checkbox(&mut self.focus_code, t("Focus on code (F11)"));
                ui.separator();
                ui.menu_button(t("Language"), |ui| {
                    for (lang, name) in crate::lang::Lang::ALL {
                        if ui.radio(crate::lang::current() == lang, name).clicked() {
                            self.set_language(lang);
                            ui.close();
                        }
                    }
                });
            });
            ui.menu_button(t("Help"), |ui| {
                if ui.button(t("School setup and diagnostics")).clicked() { self.start_diagnostics(&ctx); }
                if ui.button(t("Keyboard Shortcuts")).clicked() {
                    self.dialog = Some(Dialog::Shortcuts);
                }
                if ui.button(t("About EduPython")).clicked() {
                    self.dialog = Some(Dialog::About);
                }
            });
        });
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal_wrapped(|ui| {
            let width=ui.available_width();
            if width > 1100.0 && let Some(logo) = &self.logo {
                ui.add(egui::Image::new((logo.id(), egui::vec2(22.0, 22.0))));
            }
            if width > 1100.0 { ui.label(RichText::new("EduPython").strong().size(16.0)); }
            if width > 1350.0 && let Some(name) = self.shown_name().filter(|name|name.chars().count()<22) {
                ui.label(RichText::new(format!("— {name}")).weak());
            }
            if width > 1100.0 { ui.separator(); }
            let new = ui.add(IconButton::new(Icon::New).text(t("New"))).on_hover_text(t("New Python file or project"));
            egui::Popup::menu(&new).show(|ui| {
                if ui.button(t("Python File…")).clicked() {
                    self.new_python_file();
                }
                if ui.button(t("Project…")).clicked() {
                    self.request(Pending::NewProject);
                }
            });
            let open = ui.add(IconButton::new(Icon::Open).text(t("Open"))).on_hover_text(t("Open a project folder or a Python file"));
            egui::Popup::menu(&open).show(|ui| {
                if ui.button(t("Project…")).clicked() {
                    self.request(Pending::OpenProject(None));
                }
                if ui.button(t("File…")).clicked() {
                    self.open_file_dialog();
                }
            });
            let dirty = self.is_dirty();
            if ui.add_enabled(self.project.is_some(), IconButton::new(Icon::Save).text(if dirty { t("Save •") } else { t("Save") })).clicked() {
                self.save();
            }
            ui.separator();
            let running = self.is_running();
            let has = self.project.is_some();
            let open = self.project.as_ref().and_then(|p| p.files.get(self.active)).map(|f| f.name.clone()).unwrap_or_default();
            let run_btn = IconButton::new(Icon::Run).text(RichText::new(t("Run")).strong()).color(Color32::WHITE).fill(Color32::from_rgb(46, 160, 67));
            if ui.add_enabled(has && !running, run_btn).on_hover_text(crate::lang::tr!("Run {open}, the file open in the editor (F5)", "Exécuter {open}, le fichier ouvert dans l’éditeur (F5)", "{open} ausführen, die im Editor geöffnete Datei (F5)")).clicked() {
                self.run(&ctx);
            }
            let stop_btn = IconButton::new(Icon::Stop)
                .text(t("Stop"))
                .color(if running { Color32::WHITE } else { ui.visuals().weak_text_color() })
                .fill(if running { Color32::from_rgb(200, 60, 60) } else { ui.visuals().widgets.inactive.weak_bg_fill });
            if ui.add_enabled(running, stop_btn).on_hover_text(t("Stop the program (Shift+F5)")).clicked() {
                self.stop();
            }
            if let Some(p) = self.project.as_ref().filter(|p| !p.loose) {
                let label = if width < 1000.0 || p.main_file.chars().count() > 25 { "F6".to_owned() } else { format!("{} {}", t("Run"), p.main_file) };
                if ui.add_enabled(!running, egui::Button::new(label)).on_hover_text(format!("{} {} (F6)", t("Run"), p.main_file)).clicked() {self.run_main(&ctx);}
            }
            if running {
                ui.spinner();
                if let Some(job) = &self.build {
                    let secs = job.started.elapsed().as_secs();
                    ui.label(crate::lang::tr!("Building {}… {}:{:02}", "Compilation de {}… {}:{:02}", "{} wird erstellt… {}:{:02}", job.name, secs / 60, secs % 60));
                    ui.label(RichText::new(t("this takes several minutes")).weak());
                }
            }

            // Keep the display controls against the right edge. On a small
            // screen give the group a full row instead of clipping it.
            if ui.available_size_before_wrap().x < if has { 340.0 } else { 295.0 } {
                ui.end_row();
            }
            ui.with_layout(Layout::right_to_left(Align::Center).with_main_wrap(true), |ui| {
                let dark = self.settings.dark;
                if ui.add(IconButton::new(if dark { Icon::Sun } else { Icon::Moon })).on_hover_text(t("Light / dark mode")).clicked() {
                    self.set_dark(&ctx, !dark);
                }
                let booklet_hint = match &self.booklet {
                    Some(b) => crate::lang::tr!("Show the booklet ({})", "Afficher le livret ({})", "Heft anzeigen ({})", b.title),
                    None => t("No booklet found. Click to see how to get it.").to_string(),
                };
                let (uml,booklet) = self.visible_panels(width);
                if ui.add(egui::Button::selectable(booklet, t("Booklet"))).on_hover_text(booklet_hint).clicked() {
                    self.set_panel(true,!booklet);
                }
                if has && ui.selectable_label(uml, "UML").on_hover_text(t("Show the class diagram (left)")).clicked() {
                    self.set_panel(false,!uml);
                }
                ui.separator();
                match &self.python {
                    None if self.school.setup_error.is_some() => { ui.label(t("Setup required")); }
                    None => {
                        ui.spinner();
                        let text = if self.preparing_python {
                            t("preparing Python…")
                        } else {
                            t("looking for Python…")
                        };
                        ui.label(RichText::new(text).weak());
                    }
                    Some(info) => {
                        let ok = info.source != Source::NotFound;
                        let dot = if ok { Color32::from_rgb(70, 180, 90) } else { Color32::from_rgb(220, 70, 70) };
                        let text = if ok { info.version.clone() } else { t("No Python found").into() };
                        let missing = info.missing();
                        let dot = if ok && !missing.is_empty() { Color32::from_rgb(230, 160, 40) } else { dot };
                        let click = if self.school.allow_change { t("Click to change") } else { t("Click for details") };
                        let click = match info.bundled_error.as_deref().filter(|_| info.source != Source::Bundled) {
                            Some(e) => crate::lang::tr!("Built-in Python not usable: {e}\n{click}", "Python intégré indisponible. {e}\n{click}", "Das mitgelieferte Python ist nicht verwendbar: {e}\n{click}"),
                            None => click.to_string(),
                        };
                        let resp = ui
                            .add(IconButton::new(Icon::Dot).text(text).icon_color(dot).frame(false))
                            .on_hover_text(if self.school.show_paths {
                                format!("{}\n({})\n{}\n{click}", info.exec.display(), info.source.label(), info.packages_summary())
                            } else {
                                format!("Python {} ({})\n{}\n{click}", info.version, info.source.label(), info.packages_summary())
                            });
                        if resp.clicked() {
                            let input = self.settings.python_command.clone().unwrap_or_else(|| info.exec.command.clone());
                            self.dialog = Some(Dialog::Python { input, error: String::new() });
                        }
                    }
                }
            });
        });
    }

    /// One tab per file. Closing a tab (after a confirmation) keeps the file;
    /// project files can also be deleted (right-click > Delete).
    fn file_tabs(&mut self, ui: &mut Ui) {
        let Some(p) = self.project.as_mut() else { return };
        let editor_bg = if self.settings.dark { Color32::from_rgb(40, 44, 52) } else { Color32::from_rgb(253, 253, 253) };
        let accent = ui.visuals().selection.stroke.color;
        let mut new_file = false;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(2.0, 2.0);
            for (i, f) in p.files.iter().enumerate() {
                let active = self.active == i;
                let font = egui::TextStyle::Button.resolve(ui.style());
                let text_color = if active { ui.visuals().strong_text_color() } else { ui.visuals().text_color() };
                let galley = ui.painter().layout_no_wrap(f.name.clone(), font, text_color);
                let size = egui::vec2(galley.size().x + 36.0, ui.spacing().interact_size.y + 4.0);
                let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());
                // Like VS Code: a dot while not saved, an X to close otherwise
                // (and also instead of the dot while the mouse is on it).
                let x_rect = egui::Rect::from_center_size(egui::pos2(rect.right() - 13.0, rect.center().y), egui::vec2(18.0, 18.0));
                let x_resp = ui
                    .interact(x_rect, ui.scope_id().with(("close_tab", &f.name)), egui::Sense::click())
                    .on_hover_text(if f.is_dirty() { t("Close (not saved yet)") } else { t("Close (Ctrl+W)") });
                if ui.is_rect_visible(rect) {
                    let painter = ui.painter();
                    let radius = egui::CornerRadius { nw: 5, ne: 5, sw: 0, se: 0 };
                    let fill = if active {
                        editor_bg
                    } else if resp.hovered() {
                        ui.visuals().widgets.hovered.weak_bg_fill
                    } else {
                        ui.visuals().widgets.inactive.weak_bg_fill
                    };
                    painter.rect_filled(rect, radius, fill);
                    if active {
                        let top = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 2.0));
                        painter.rect_filled(top, radius, accent);
                    }
                    let pos = egui::pos2(rect.left() + 10.0, rect.center().y - galley.size().y / 2.0);
                    painter.galley(pos, galley, text_color);
                    let c = x_rect.center();
                    if x_resp.hovered() {
                        painter.rect_filled(x_rect, 4.0, ui.visuals().widgets.hovered.bg_fill);
                    }
                    if f.is_dirty() && !x_resp.hovered() {
                        painter.circle_filled(c, 4.0, Color32::from_rgb(220, 160, 60));
                    } else {
                        let stroke = egui::Stroke::new(1.5, text_color);
                        painter.line_segment([c + egui::vec2(-3.5, -3.5), c + egui::vec2(3.5, 3.5)], stroke);
                        painter.line_segment([c + egui::vec2(-3.5, 3.5), c + egui::vec2(3.5, -3.5)], stroke);
                    }
                }
                let mut hover = String::new();
                if f.is_dirty() {
                    hover.push_str(t("Not saved yet.\n"));
                }
                if let Some(path) = f.external.as_ref().filter(|_| self.school.show_paths) {
                    hover.push_str(&format!("{}\n", path.display()));
                }
                hover.push_str(if f.external.is_some() { t("Right-click: rename, close") } else { t("Right-click: rename, close, delete") });
                resp.widget_info(||egui::WidgetInfo::labeled(egui::Role::Button,true,&f.name));
                x_resp.widget_info(||egui::WidgetInfo::labeled(egui::Role::Button,true,format!("{} {}", t("Close"),f.name)));
                let resp = resp.on_hover_text(hover);
                if x_resp.clicked() || resp.middle_clicked() {
                    self.dialog = Some(Dialog::ConfirmCloseFile { idx: i });
                } else if resp.clicked() {
                    self.active = i;
                    self.uml_stale = true;
                }
                resp.context_menu(|ui| {
                    if ui.button(t("Rename…")).clicked() {
                        self.dialog = Some(Dialog::RenameFile { idx: i, name: f.name.clone(), error: String::new() });
                    }
                    if ui.button(t("Close…")).clicked() {
                        self.dialog = Some(Dialog::ConfirmCloseFile { idx: i });
                    }
                    if f.external.is_none() && ui.add_enabled(p.files.len() > 1, egui::Button::new(t("Delete…"))).clicked() {
                        self.dialog = Some(Dialog::ConfirmDeleteFile { idx: i });
                    }
                });
            }
            ui.add_space(4.0);
            if ui.add(IconButton::new(Icon::Plus).small()).on_hover_text(crate::lang::t("New file (Ctrl+T)")).clicked() {
                new_file = true;
            }
        });
        if new_file {
            self.new_tab_file();
        }
    }

    /// Close a tab; closing the last one goes back to the welcome screen.
    fn close_tab(&mut self, idx: usize) {
        let Some(p) = self.project.as_mut() else { return };
        if p.files.len() > 1 {
            p.close_file(idx);
            if self.active > idx || self.active >= p.files.len() {
                self.active = self.active.saturating_sub(1);
            }
        } else {
            self.close_project_quietly();
            self.project = None;
            self.active = 0;
            self.console.clear();
            self.error_marker = None;
        }
        self.goto = None;
        self.cursor_position = None;
        self.live.invalidate();
        self.uml_stale = true;
    }

    fn editor_area(&mut self, ui: &mut Ui) {
        if self.project.is_none() {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.welcome(ui));
            return;
        }
        self.active = self.active.min(self.project.as_ref().unwrap().files.len() - 1);
        // Above the code: file tabs (left), line number and code size A− A+ (right).
        // In a narrow editor the right part gets its own row, so tabs never sit under it.
        let narrow = ui.available_width() < 445.0;
        let right_part = |app: &mut Self, ui: &mut Ui| {
            // Right to left: A+ is rightmost.
            if ui.button("A+").on_hover_text(t("Bigger code font (Ctrl+Alt +)")).clicked() {
                app.settings.editor_font_size = (app.settings.editor_font_size + 1.0).min(40.0);
            }
            if ui.button("A−").on_hover_text(t("Smaller code font (Ctrl+Alt −)")).clicked() {
                app.settings.editor_font_size = (app.settings.editor_font_size - 1.0).max(9.0);
            }
            if let Some((l,c)) = app.cursor_position {
                ui.separator();
                ui.label(RichText::new(crate::lang::tr!("Line {l} · Col {c}", "Ligne {l} · Col {c}", "Zeile {l} · Spalte {c}")).weak());
            }
        };
        if narrow {
            ui.horizontal(|ui| ui.with_layout(Layout::right_to_left(Align::Center), |ui| right_part(self, ui)));
            self.file_tabs(ui);
        } else {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    right_part(self, ui);
                    ui.separator();
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| self.file_tabs(ui));
                });
            });
        }
        let idx = self.active.min(self.project.as_ref().unwrap().files.len() - 1);
        self.active = idx;
        let id = self.editor_id(idx);
        let dark = self.settings.dark;
        let p = self.project.as_mut().unwrap();
        let file = &mut p.files[idx];
        let (replaced, selection) = self.search.bar(ui, id, &mut file.text);

        let features = self.school.editor;
        let exec = self.python.as_ref().filter(|info| features.live_syntax_check && info.source != Source::NotFound).map(|info| &info.exec);
        self.live.update(ui.ctx(), id, &file.text, exec);
        if self.live.unavailable {
            ui.weak(t("Syntax check unavailable"));
        }
        let error_line = self.error_marker.as_ref().filter(|(f, _)| *f == file.name).map(|(_, l)| *l);
        let goto_line = self.goto.filter(|(i, _)| *i == idx).map(|(_, l)| l);
        if goto_line.is_some() {
            self.goto = None;
        }
        let bg = if dark { Color32::from_rgb(40, 44, 52) } else { Color32::from_rgb(253, 253, 253) };
        // Ctrl + mouse wheel or trackpad pinch over the code changes the code size.
        let area = ui.available_rect_before_wrap();
        let (zoom, pointer) = ui.input(|i| (i.zoom_delta(), i.pointer.hover_pos()));
        if pointer.is_some_and(|p| area.contains(p)) && (zoom - 1.0).abs() > 1e-4 {
            self.settings.editor_font_size = (self.settings.editor_font_size * zoom).clamp(9.0, 40.0);
        }
        let resp = editor::show(
            ui,
            id,
            &mut file.text,
            EditorOptions { features, check: &self.live.result, font_size: self.settings.editor_font_size, dark, error_line, goto_line, selection, bg },
        );
        self.cursor_position = resp.position;
        if resp.changed || replaced {
            ui.ctx().request_repaint();
            self.uml_stale = true;
            if error_line.is_some() {
                self.error_marker = None;
            }
        }
    }

    fn set_language(&mut self, lang: crate::lang::Lang) {
        self.settings.language = lang.code().into();
        self.settings.save();
    }

    fn welcome(&mut self, ui: &mut Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(16.0);
            if let Some(logo) = &self.logo {
                ui.add(egui::Image::new((logo.id(), egui::vec2(128.0, 128.0))));
                ui.add_space(8.0);
            }
            ui.label(RichText::new("EduPython").size(34.0).strong());
            ui.label(RichText::new(t("Write Python, run it, and see your classes as UML.")).size(15.0).weak());
            for (lang, name) in crate::lang::Lang::ALL {
                if lang != crate::lang::current() && ui.link(name).clicked() { self.set_language(lang); }
            }
            ui.add_space(14.0);
            let big = |text: &str| RichText::new(text).size(16.0);
            let size = egui::vec2(240.0, 36.0);
            if ui.add(IconButton::new(Icon::New).text(big(t("New Python File…"))).min_size(size)).clicked() {
                self.new_python_file();
            }
            ui.add_space(6.0);
            if ui.add(IconButton::new(Icon::Open).text(big(t("Open Python File…"))).min_size(size)).clicked() {
                self.open_file_dialog();
            }
            ui.add_space(4.0);
            let hint = if self.school.can_choose_booklet() { "or drop a Python file or booklet PDF here" } else { "or drag a Python file here" };
            ui.label(RichText::new(t(hint)).weak());
            ui.add_space(14.0);
            ui.label(RichText::new(t("Several files, classes and UML:")).weak());
            if ui.add(IconButton::new(Icon::New).text(big(t("New Project…"))).min_size(size)).clicked() {
                self.request(Pending::NewProject);
            }
            ui.add_space(6.0);
            if ui.add(IconButton::new(Icon::Open).text(big(t("Open Project Folder…"))).min_size(size)).clicked() {
                self.request(Pending::OpenProject(None));
            }

            let files = self.settings.recent_files.clone();
            let projects = self.settings.recent_projects.clone();
            if files.is_empty() && projects.is_empty() {
                return;
            }
            ui.add_space(24.0);
            let name_of = |r: &str| Path::new(r).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(r.to_string());
            let lists = [("Recent files", &files), ("Recent projects", &projects)];
            let shown: Vec<_> = lists.into_iter().filter(|(_, l)| !l.is_empty()).collect();
            let width = 220.0 * shown.len() as f32;
            ui.allocate_ui(egui::vec2(width, 0.0), |ui| {
                ui.columns(shown.len(), |cols| {
                    for (col, (title, list)) in cols.iter_mut().zip(&shown) {
                        col.vertical_centered(|ui| {
                            ui.label(RichText::new(t(title)).strong());
                            for r in list.iter() {
                                if ui.link(name_of(r)).on_hover_text(recent_label(r, self.school.show_paths)).clicked() {
                                    if *title == "Recent files" {
                                        self.open_recent_file(r);
                                    } else {
                                        self.open_project(Path::new(r));
                                    }
                                }
                            }
                        });
                    }
                });
            });
        });
    }

    // ── dialogs ───────────────────────────────────────────────────────────

    fn dialogs(&mut self, ctx: &Context) {
        let Some(mut dialog) = self.dialog.take() else { return };
        let mut keep = true;
        let enter = ctx.input(|i| i.key_pressed(Key::Enter));
        let class_names: Vec<String> = self.classes.iter().map(|c| c.name.clone()).collect();

        let modal = egui::Modal::new(Id::unique("edupython_dialog")).show(ctx, |ui| {
            let screen = ctx.content_rect();
            let width = if matches!(dialog, Dialog::Python { .. } | Dialog::Conflict { .. } | Dialog::Setup) { 680.0 } else { 560.0 };
            ui.set_width((screen.width()-48.0).clamp(240.0,width));
            // The modal shares an area with shorter dialogs. Let its contents
            // grow to fit the screen instead of inheriting the last height.
            ui.set_max_height((screen.height()-48.0).max(120.0));
            egui::ScrollArea::vertical().id_salt(std::mem::discriminant(&dialog))
                .show(ui,|ui| {
            match &mut dialog {
                Dialog::NewProject { name, file, location, template, error } => {
                    ui.heading(t("New Project"));
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add_sized([110.0, 20.0], egui::Label::new(t("Project name:")).halign(Align::Min));
                        let r = ui.add(egui::TextEdit::singleline(name).hint_text(t("e.g. Exercise1")).desired_width(f32::INFINITY));
                        if ui.memory(|m| m.focused().is_none()) {
                            r.request_focus();
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.add_sized([110.0, 20.0], egui::Label::new(t("Location:")).halign(Align::Min));
                        ui.add(egui::TextEdit::singleline(location).desired_width((ui.available_width() - 92.0).max(50.0)));
                        if ui.button(t("Choose…")).clicked() {
                            let mut picker = rfd::FileDialog::new().set_title(t("Where should the project be created?"));
                            if Path::new(location.trim()).is_dir() {
                                picker = picker.set_directory(location.trim());
                            }
                            if let Some(d) = picker.pick_folder() {
                                *location = d.to_string_lossy().into_owned();
                            }
                        }
                    });
                    ui.add_space(6.0);
                    ui.label(t("Start with:"));
                    for t in Template::MAIN {
                        ui.radio_value(template, t, crate::lang::t(t.label()));
                    }
                    ui.add_enabled_ui(template.asks_file_name(), |ui| {
                        ui.horizontal(|ui| {
                            ui.add_sized([110.0, 20.0], egui::Label::new(t("File name:")).halign(Align::Min));
                            ui.add(egui::TextEdit::singleline(file).hint_text(t("e.g. game.py")).desired_width(f32::INFINITY));
                        });
                    });
                    ui.add_space(6.0);
                    ui.separator();
                    ui.strong(t("Examples"));
                    for t in Template::DEMO {
                        ui.radio_value(template, t, crate::lang::t(t.label()));
                    }
                    show_error(ui, error);
                    let (ok, cancel) = ok_cancel(ui, t("Create"), enter);
                    if ok {
                        match Project::create(Path::new(location.trim()), name, *template, file) {
                            Ok(p) => {
                                let offered = self.new_project_location();
                                self.settings.remember_projects_folder(location.trim(), &offered, self.school.projects_folder.as_deref());
                                self.set_project(p); // saves the settings
                                keep = false;
                            }
                            Err(e) => *error = e,
                        }
                    }
                    keep &= !cancel;
                }
                Dialog::NewPythonFile { name, template, folder, offered, error } => {
                    ui.heading(t("New Python File"));
                    ui.add_space(6.0);
                    ui.label(t("File name:"));
                    let r = ui.add(egui::TextEdit::singleline(name).hint_text(t("e.g. ex3_9.py")).desired_width(f32::INFINITY));
                    if ui.memory(|m| m.focused().is_none()) {
                        r.request_focus();
                    }
                    ui.label(t("Start with:"));
                    for t in Template::MAIN {
                        ui.radio_value(template, t, crate::lang::t(t.label()));
                    }
                    ui.label(t("Saved in:"));
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(folder).desired_width(280.0));
                        if ui.button(t("Change…")).clicked() {
                            let mut picker = rfd::FileDialog::new().set_title(t("Where should the file be saved?"));
                            if Path::new(folder.trim()).is_dir() {
                                picker = picker.set_directory(folder.trim());
                            }
                            if let Some(d) = picker.pick_folder() {
                                *folder = d.to_string_lossy().into_owned();
                            }
                        }
                    });
                    show_error(ui, error);
                    let (ok, cancel) = ok_cancel(ui, t("Create"), enter);
                    if ok {
                        match create_python_file(Path::new(folder.trim()), name, *template) {
                            Ok(path) => {
                                self.settings.remember_files_folder(folder.trim(), offered, self.school.projects_folder.as_deref());
                                self.settings.add_recent_file(&path.to_string_lossy());
                                match self.project.as_mut().filter(|p| p.loose) {
                                    // Next to other single files: one more tab.
                                    Some(p) => match p.open_file(&path) {
                                        Ok(i) => self.active = i,
                                        Err(e) => self.error(e),
                                    },
                                    None => match Project::open_single(&path) {
                                        Ok(p) => self.set_project(p),
                                        Err(e) => self.error(e),
                                    },
                                }
                                self.settings.save();
                                self.uml_stale = true;
                                keep = false;
                            }
                            Err(e) => *error = e,
                        }
                    }
                    keep &= !cancel;
                }
                Dialog::NewFile { name, error } => {
                    ui.heading(t("New File"));
                    ui.label(t("File name:"));
                    let r = ui.add(egui::TextEdit::singleline(name).hint_text(t("e.g. player.py")).desired_width(f32::INFINITY));
                    r.request_focus();
                    ui.label(RichText::new(crate::lang::t("Tip for 1CB: put each class in its own file, e.g. ball.py for class Ball.")).weak().small());
                    show_error(ui, error);
                    let (ok, cancel) = ok_cancel(ui, t("Create"), enter);
                    if ok {
                        match self.project.as_mut().unwrap().add_file(name) {
                            Ok(i) => {
                                self.active = i;
                                keep = false;
                            }
                            Err(e) => *error = e,
                        }
                    }
                    keep &= !cancel;
                }
                Dialog::RenameFile { idx, name, error } => {
                    ui.heading(t("Rename File"));
                    let r = ui.add(egui::TextEdit::singleline(name).desired_width(f32::INFINITY));
                    r.request_focus();
                    ui.label(RichText::new(crate::lang::t("Remember to update import lines in other files.")).weak().small());
                    show_error(ui, error);
                    let (ok, cancel) = ok_cancel(ui, t("Rename"), enter);
                    if ok {
                        let p = self.project.as_mut().unwrap();
                        match p.rename_file(*idx, name) {
                            Ok(()) => {
                                let _ = p.save_meta();
                                self.uml_stale = true;
                                keep = false;
                            }
                            Err(e) => *error = e,
                        }
                    }
                    keep &= !cancel;
                }
                Dialog::ConfirmDeleteFile { idx } => {
                    let name = self.project.as_ref().unwrap().files[*idx].name.clone();
                    ui.heading(t("Delete File"));
                    ui.label(crate::lang::tr!("Really delete {name}? This cannot be undone.", "Supprimer définitivement {name} ? Cette action est irréversible.", "{name} wirklich löschen? Das kann nicht rückgängig gemacht werden."));
                    if self.project.as_ref().unwrap().files[*idx].is_dirty() {
                        ui.colored_label(ui.visuals().warn_fg_color, t("Unsaved changes"));
                    }
                    let (ok, cancel) = ok_cancel(ui, t("Delete"), false);
                    if ok {
                        let p = self.project.as_mut().unwrap();
                        match p.delete_file(*idx) {
                            Ok(()) => {
                                let _ = p.save_meta();
                                self.active = 0;
                                self.uml_stale = true;
                            }
                            Err(e) => self.error(e),
                        }
                        keep = false;
                    }
                    keep &= !cancel;
                }
                Dialog::ConfirmCloseFile { idx } => {
                    let p = self.project.as_ref().unwrap();
                    let (name, dirty, last) = (p.files[*idx].name.clone(), p.files[*idx].is_dirty(), p.files.len() == 1);
                    ui.heading(t("Close File"));
                    ui.label(if dirty { crate::lang::tr!("{name} has unsaved changes.", "Les modifications de {name} ne sont pas enregistrées.", "{name} enthält nicht gespeicherte Änderungen.") } else { crate::lang::tr!("Close {name}? The file itself is kept.", "Fermer {name} ? Le fichier sera conservé.", "{name} schließen? Die Datei selbst bleibt erhalten.") });
                    if last {
                        ui.label(RichText::new(t("Return to the start screen.")).weak());
                    }
                    if self.is_running() && last {
                        ui.label(RichText::new(t("The running program is stopped.")).weak());
                    }
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let first = if dirty { t("Save and close") } else { t("Close") };
                        if ui.button(RichText::new(first).strong()).clicked() || enter {
                            match self.project.as_mut().unwrap().save_file(*idx) {
                                Ok(()) => self.close_tab(*idx),
                                Err(e) => self.dialog = Some(Dialog::Conflict { idx: *idx, reason: e, compare: None }),
                            }
                            keep = false;
                        } else if dirty && ui.button(t("Close without saving")).clicked() {
                            self.close_tab(*idx);
                            keep = false;
                        } else if ui.button(t("Cancel")).clicked() {
                            keep = false;
                        }
                    });
                }
                Dialog::Conflict { idx, reason, compare } => {
                    keep = self.conflict_ui(ui, *idx, reason, compare);
                }
                Dialog::Setup => keep = self.setup_ui(ui),
                Dialog::Recovery {confirm,error} => keep = self.recovery_ui(ui,confirm,error),
                Dialog::Print { zip, export, files, identified, author } => {
                    ui.heading(if *zip { t("Export assignment ZIP…") } else if *export { t("Export as PDF") } else { t("Print") });
                    let p = self.project.as_ref().unwrap();
                    ui.label(t("Select files. Includes your current edits."));
                    if ui.button(t("Only current file")).clicked() {
                        for (name, selected) in files.iter_mut() { *selected = *name == p.files[self.active].name; }
                    }
                    egui::ScrollArea::vertical().max_height(155.0).show(ui, |ui| {
                        for (name, selected) in files.iter_mut() {
                            let external = !p.loose && p.index_of(name).is_some_and(|i| p.files[i].external.is_some());
                            let label = if external { crate::lang::tr!("{name} (outside project)", "{name} (hors projet)", "{name} (außerhalb des Projekts)") } else { name.clone() };
                            ui.checkbox(selected, label);
                        }
                    });
                    if *zip {
                        ui.label(t("Python source only. Images, sounds and other assets are excluded."));
                    } else {
                    ui.checkbox(identified, t("Identified hand-in"));
                    if *identified {
                        ui.horizontal(|ui| { ui.label(t("Pupil ID")); ui.text_edit_singleline(author); });
                        ui.label(if self.school.show_paths { t("Includes full paths and pupil ID.") } else { t("Includes file names and pupil ID.") });
                    } else { ui.label(t("Share with file names only. No login or paths.")); }
                    if let Some((name,_))=files.iter().find(|(_,yes)|*yes) {
                        let path=p.index_of(name).map(|i|p.path_of(i)).unwrap_or_else(||p.dir.join(name));
                        let header=if *identified && self.school.show_paths {path.display().to_string()}
                            else {path.file_name().unwrap_or_default().to_string_lossy().to_string()};
                        let user=if *identified {author.as_str()}else{""};
                        ui.weak(format!("{header}  {user}"));
                    }
                    }
                    let (ok, cancel) = ok_cancel(ui, if *export { t("Export…") } else { t("Print…") }, enter);
                    if ok && files.iter().any(|(_,selected)| *selected) && (*zip || !*identified || !author.trim().is_empty()) {
                        self.print_pdf(*zip, *export, files, (!*zip && *identified).then_some(author.as_str()));
                        keep = false;
                    }
                    keep &= !cancel;
                }
                Dialog::BuildExe { console } => {
                    ui.heading(if cfg!(windows) { t("Build .exe") } else { t("Build Program") });
                    ui.add_space(6.0);
                    let current = self.project.as_ref().and_then(|p| p.files.get(self.active)).map(|f| f.name.clone()).unwrap_or_default();
                    ui.label(crate::lang::tr!("Turns {current} (and the files it imports) into one program that runs without Python or EduPython.", "Transforme {current} et les fichiers importés en un programme autonome qui fonctionne sans Python ni EduPython.", "Macht aus {current} und den importierten Dateien ein Programm, das ohne Python und EduPython läuft."));
                    ui.label(RichText::new(t("Keep confidential solutions out of distributed demos.")).weak());
                    ui.add_space(4.0);
                    ui.checkbox(console, t("Show a console window (for print() and input())"));
                    ui.add_space(4.0);
                    if !cfg!(windows) {
                        ui.label(
                            RichText::new(t("This builds a program for this computer's system only. For a Windows .exe, build it on Windows."))
                                .color(Color32::from_rgb(220, 140, 40)),
                        );
                    }
                    ui.label(RichText::new(t("It takes a few minutes; the first build on a computer takes longer.")).weak());
                    let (ok, cancel) = ok_cancel(ui, t("Build…"), enter);
                    if ok {
                        let console = *console;
                        keep = false;
                        self.build_exe(console, ctx);
                    }
                    keep &= !cancel;
                }
                Dialog::Python { input, error } => {
                    let dialog_top = ui.cursor().top();
                    ui.heading(t("Python Interpreter"));
                    let mut install = false;
                    if let Some(info) = &self.python {
                        let show_paths = self.school.show_paths;
                        egui::Grid::new("pyinfo").num_columns(2).max_col_width((ui.available_width() - 165.0).max(120.0)).show(ui, |ui| {
                            if show_paths {
                                ui.label(t("In use:"));
                                ui.label(info.exec.display());
                                ui.end_row();
                            }
                            ui.label(t("Version:"));
                            ui.label(format!("{} ({})", info.version, info.source.label()));
                            ui.end_row();
                            for (name, ok) in &info.packages {
                                ui.label(format!("{name}:"));
                                if *ok {
                                    ui.label(t("installed"));
                                } else if name == "pygame" && self.school.allow_install {
                                    install = ui.add_enabled(!self.is_running(), egui::Button::new(t("Install pygame-ce"))).clicked();
                                } else {
                                    ui.label(RichText::new(t("not installed")).color(Color32::from_rgb(220, 70, 70)));
                                }
                                ui.end_row();
                            }
                            if show_paths && !info.exec.extra_path.is_empty() {
                                ui.label(t("Package folders:"));
                                ui.label(info.exec.extra_path.iter().map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n"));
                                ui.end_row();
                            }
                            if let Some(ini) = self.school.source.as_ref().filter(|_| show_paths) {
                                ui.label(t("School settings:"));
                                ui.label(ini.display().to_string());
                                ui.end_row();
                            }
                        });
                        if !info.installed.is_empty() {
                            ui.add_space(4.0);
                            egui::CollapsingHeader::new(crate::lang::tr!("Installed libraries ({})", "Bibliothèques installées ({})", "Installierte Bibliotheken ({})", info.installed.len()))
                                .id_salt("pylibs")
                                .show(ui, |ui| {
                                    let cols = if ui.available_width() >= 510.0 { 2 } else { 1 };
                                    let rows = info.installed.len().div_ceil(cols);
                                    // Reserve space below the list for the interpreter picker and actions.
                                    let footer = if self.school.allow_change { 168.0 } else { 132.0 };
                                    let remaining = screen.height() - (ui.cursor().top() - dialog_top) - footer;
                                    egui::ScrollArea::vertical().min_scrolled_height(45.0).max_height(remaining.clamp(60.0, 390.0)).show(ui, |ui| {
                                        ui.columns(cols, |columns| {
                                            for (i, (column, items)) in columns.iter_mut().zip(info.installed.chunks(rows)).enumerate() {
                                                egui::Grid::new(("pylibs_grid", i)).num_columns(2).striped(true).show(column, |ui| {
                                                    for (name, version) in items {
                                                        ui.label(name);
                                                        ui.label(RichText::new(version).weak());
                                                        ui.end_row();
                                                    }
                                                });
                                            }
                                        });
                                    });
                                });
                        }
                        ui.separator();
                    }
                    if install {
                        self.install_pygame(ctx);
                        keep = false;
                    }
                    if !self.school.allow_change {
                        ui.label(RichText::new(t("Python is set up by your school and cannot be changed here.")).weak());
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            if ui.button(t("Check again")).clicked() {
                                self.redetect_python(ctx);
                                keep = false;
                            }
                            if ui.button(t("Close")).clicked() || enter {
                                keep = false;
                            }
                        });
                    } else {
                    ui.label(t("Use this interpreter:"));
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(input).hint_text(t("e.g. C:\\Python313\\python.exe or /usr/bin/python3")).desired_width((ui.available_width()-108.0).max(70.0)));
                        if ui.button(t("Browse…")).clicked() {
                            if let Some(f) = rfd::FileDialog::new().set_title(t("Choose the Python program")).pick_file() {
                                *input = f.to_string_lossy().into_owned();
                            }
                        }
                    });
                    show_error(ui, error);
                    ui.horizontal(|ui| {
                        if ui.button(t("Use this")).clicked() {
                            match python::validate(input) {
                                Ok(_) => {
                                    self.settings.python_command = Some(input.trim().to_string());
                                    self.settings.save();
                                    self.redetect_python(ctx);
                                    keep = false;
                                }
                                Err(e) => *error = e,
                            }
                        }
                        if ui.button(t("Find automatically")).clicked() {
                            self.settings.python_command = None;
                            self.settings.save();
                            self.redetect_python(ctx);
                            keep = false;
                        }
                        if ui.button(t("Close")).clicked() {
                            keep = false;
                        }
                    });
                    }
                }
                Dialog::About => {
                    ui.vertical_centered(|ui| {
                        if let Some(logo) = &self.logo {
                            ui.add(egui::Image::new((logo.id(), egui::vec2(72.0, 72.0))));
                            ui.add_space(4.0);
                        }
                        ui.heading("EduPython");
                        ui.label(crate::lang::tr!("Version {VERSION} (native)", "Version {VERSION} (application native)", "Version {VERSION} (nativ)"));
                        ui.add_space(6.0);
                        ui.label(crate::lang::pick("Dren Gashi", "Développé par Dren Gashi", "Entwickelt von Dren Gashi"));
                        ui.hyperlink_to("edupython.lu", "https://edupython.lu");
                        ui.hyperlink_to("github.com/dren413/EduPython", "https://github.com/dren413/EduPython");
                        ui.add_space(6.0);
                        ui.label(RichText::new(t("A Python editor for classes 2CB (code) and 1CB (classes, UML, pygame).")).weak());
                        ui.add_space(8.0);
                        if ui.button(t("Close")).clicked() || enter {
                            keep = false;
                        }
                    });
                }
                Dialog::Message(text) => {
                    ui.heading("EduPython");
                    ui.add_space(6.0);
                    ui.label(text.as_str());
                    ui.add_space(8.0);
                    if ui.button(t("Close")).clicked() || enter {
                        keep = false;
                    }
                }
                Dialog::Shortcuts => {
                    ui.heading(t("Keyboard Shortcuts"));
                    egui::Grid::new("keys").num_columns(2).min_row_height(15.0).spacing([10.0, 2.0]).striped(true).show(ui, |ui| {
                        for (k, v) in [
                            ("F5  /  Ctrl+R", "Run the open file"),
                            ("Shift+F5", t("Stop")),
                            ("Ctrl+S", t("Save")),
                            ("Ctrl+N", "New Python file"),
                            ("Ctrl+Shift+O", "Open Python file"),
                            ("Ctrl+Shift+N / Ctrl+O", "New / open project"),
                            ("Ctrl+T", "New file (next to the open one)"),
                            ("Ctrl+W", "Close file"),
                            ("Ctrl+P", "Print selected files"),
                            ("Ctrl+F / Ctrl+H", "Find and replace in code"),
                            ("Ctrl+Shift+F", "Search the booklet"),
                            ("F6", "Run the main project file"),
                            ("F11", "Focus on code"),
                            ("Ctrl + mouse wheel / pinch", "Zoom the code or the booklet (under the mouse)"),
                            ("Ctrl+/", "Comment / uncomment lines"),
                            ("Tab / Shift+Tab", "Indent / unindent (also several lines)"),
                            ("Ctrl+Z / Ctrl+Shift+Z", "Undo / redo"),
                            ("Ctrl+Alt + / −", "Code font size"),
                            ("Ctrl + / −", "Zoom whole window"),
                        ] {
                            ui.monospace(t(k));
                            ui.label(t(v));
                            ui.end_row();
                        }
                    });
                    ui.label(RichText::new(t("On a Mac, Ctrl and ⌘ both work.")).weak());
                    if ui.button(t("Close")).clicked() || enter {
                        keep = false;
                    }
                }
                Dialog::Unsaved(_) => {
                    ui.heading(t("Unsaved changes"));
                    ui.label(t("Do you want to save your changes first?"));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button(t("Save")).clicked() || enter {
                            if self.save() {
                                keep = false;
                                self.dialog_result = Some(true);
                            }
                        }
                        if ui.button(t("Don't save")).clicked() {
                            keep = false;
                            self.dialog_result = Some(false);
                        }
                        if ui.button(t("Cancel")).clicked() {
                            keep = false;
                        }
                    });
                }
                Dialog::AddClass { name, own_file, add_import, error } => {
                    ui.heading(t("New Class"));
                    ui.label(t("Class name:"));
                    let r = ui.add(egui::TextEdit::singleline(name).hint_text(t("e.g. Player")).desired_width(f32::INFINITY));
                    r.request_focus();
                    ui.checkbox(own_file, crate::lang::tr!("In its own file ({}.py)", "Dans un fichier séparé ({}.py)", "In einer eigenen Datei ({}.py)", if name.is_empty() { "name".into() } else { name.to_lowercase() }));
                    let p = self.project.as_ref().unwrap();
                    let origin = if p.loose || p.files[self.active].external.is_some() { &p.files[self.active].name } else { &p.main_file };
                    ui.add_enabled(*own_file, egui::Checkbox::new(add_import, crate::lang::tr!("Add import to {origin} (reopen if closed)", "Ajouter l’importation à {origin} (rouvrir si nécessaire)", "Import in {origin} einfügen (falls geschlossen, wieder öffnen)")));
                    show_error(ui, error);
                    let (ok, cancel) = ok_cancel(ui, t("Add class"), enter);
                    if ok {
                        let (n, o, a) = (name.trim().to_string(), *own_file, *add_import);
                        match self.add_class(&n, o, a) {
                            Ok(()) => keep = false,
                            Err(e) => *error = e,
                        }
                    }
                    keep &= !cancel;
                }
                Dialog::AddAttribute { class, name, ty, as_param, error } => {
                    ui.heading(crate::lang::tr!("New attribute in {class}", "Nouvel attribut de {class}", "Neues Attribut in {class}"));
                    ui.label(t("Name:"));
                    let r = ui.add(egui::TextEdit::singleline(name).hint_text(t("e.g. score")).desired_width(f32::INFINITY));
                    r.request_focus();
                    ui.label(t("Type:"));
                    type_field(ui, "attr_ty", ty, &class_names);
                    ui.checkbox(as_param, t("Set it from a constructor parameter (__init__)"));
                    preview(ui, &if ty.trim().is_empty() { name.clone() } else { format!("{}: {}", name, ty.trim()) });
                    show_error(ui, error);
                    let (ok, cancel) = ok_cancel(ui, t("Add attribute"), enter);
                    if ok {
                        let n = name.trim().to_string();
                        let t = ty.trim().to_string();
                        let exists = self.find_class(class).is_some_and(|c| c.attributes.iter().any(|a| a.name == n));
                        if !codegen::is_valid_identifier(&n) {
                            *error = crate::lang::t("The name must be a valid Python name (letters, digits, _).").into();
                        } else if exists {
                            *error = crate::lang::tr!("{class} already has an attribute {n}.", "La classe {class} possède déjà un attribut {n}.", "{class} hat bereits ein Attribut {n}.");
                        } else {
                            let as_param = *as_param;
                            match self.edit_class(class, |src, line| {
                                codegen::add_attribute(src, line, &n, Some(t.as_str()).filter(|t| !t.is_empty()), as_param)
                            }) {
                                Ok(()) => keep = false,
                                Err(e) => *error = e,
                            }
                        }
                    }
                    keep &= !cancel;
                }
                Dialog::AddMethod { class, name, params, ret, constructor, error } => {
                    ui.heading(if *constructor { crate::lang::tr!("Constructor of {class}", "Constructeur de {class}", "Konstruktor von {class}") } else { crate::lang::tr!("New method in {class}", "Nouvelle méthode de {class}", "Neue Methode in {class}") });
                    if !*constructor {
                        ui.label(t("Name:"));
                        let r = ui.add(egui::TextEdit::singleline(name).hint_text(t("e.g. move")).desired_width(f32::INFINITY));
                        r.request_focus();
                    }
                    ui.label(t("Parameters (without self):"));
                    let r = ui.add(egui::TextEdit::singleline(params).hint_text(t("e.g. p:(int,int), speed:float")).desired_width(f32::INFINITY));
                    if *constructor {
                        r.request_focus();
                        ui.label(RichText::new(t("Each parameter also becomes an attribute (self.x = x).")).weak().small());
                    } else {
                        ui.label(t("Return type (optional):"));
                        type_field(ui, "ret_ty", ret, &class_names);
                    }
                    let parsed = codegen::parse_param_list(params);
                    let shown: Vec<String> = parsed.iter().map(|p| p.display()).collect();
                    let mut sig = format!("{}({})", if *constructor { "__init__" } else { name.trim() }, shown.join(", "));
                    if !ret.trim().is_empty() && !*constructor {
                        sig.push_str(&format!(": {}", ret.trim()));
                    }
                    preview(ui, &sig);
                    show_error(ui, error);
                    let (ok, cancel) = ok_cancel(ui, if *constructor { t("Add constructor") } else { t("Add method") }, enter);
                    if ok {
                        let n = name.trim().to_string();
                        let exists = self.find_class(class).is_some_and(|c| c.methods.iter().any(|m| m.name == n));
                        if !codegen::is_valid_identifier(&n) {
                            *error = t("The method name must be a valid Python name.").into();
                        } else if exists {
                            *error = crate::lang::tr!("{class} already has a method {n}().", "La classe {class} possède déjà une méthode {n}().", "{class} hat bereits eine Methode {n}().");
                        } else if parsed.iter().any(|p| p.name == "self" || parsed.iter().filter(|q| q.name == p.name).count() > 1) {
                            *error = t("Use unique parameters and leave out self.").into();
                        } else if let Some(bad) = parsed.iter().find(|p| !codegen::is_valid_identifier(&p.name)) {
                            *error = crate::lang::tr!("'{}' is not a valid parameter name.", "« {} » n’est pas un nom de paramètre valide.", "„{}“ ist kein gültiger Parametername.", bad.name);
                        } else {
                            let r = ret.trim().to_string();
                            let c = *constructor;
                            match self.edit_class(class, |src, line| {
                                codegen::add_method(src, line, &n, &parsed, Some(r.as_str()).filter(|r| !r.is_empty()), c)
                            }) {
                                Ok(()) => keep = false,
                                Err(e) => *error = e,
                            }
                        }
                    }
                    keep &= !cancel;
                }
                Dialog::ConfirmDeleteMethod { class, line, name } => {
                    ui.heading(t("Delete method"));
                    ui.label(crate::lang::tr!("Delete {name}() from {class}? Its code will be removed (Ctrl+Z in the editor undoes it).", "Supprimer {name}() de la classe {class} ? Son code sera supprimé. Ctrl+Z dans l’éditeur annule cette action.", "{name}() aus {class} löschen? Der Code wird entfernt (Ctrl+Z im Editor macht es rückgängig)."));
                    let (ok, cancel) = ok_cancel(ui, t("Delete"), false);
                    if ok {
                        let l = *line;
                        if let Err(e) = self.edit_class(class, |src, _| codegen::delete_method(src, l)) {
                            self.error(e);
                        }
                        keep = false;
                    }
                    keep &= !cancel;
                }
            }
            });
        });
        if modal.should_close() {
            keep = false;
        }

        if let Dialog::Unsaved(pending) = dialog {
            if self.dialog_result.take().is_some() {
                self.perform(pending);
            } else if keep && self.dialog.is_none() {
                self.dialog = Some(Dialog::Unsaved(pending));
            }
            return;
        }
        if keep && self.dialog.is_none() {
            self.dialog = Some(dialog);
        }
    }
}

/// No filesystem calls here. A disconnected school share must not block repaint.
fn recent_label(path: &str, show_paths: bool) -> &str {
    if show_paths { path } else { Path::new(path).file_name().and_then(|s| s.to_str()).unwrap_or(t("File")) }
}

fn show_error(ui: &mut Ui, error: &str) {
    if !error.is_empty() {
        ui.colored_label(Color32::from_rgb(230, 80, 80), error);
    }
}

fn preview(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("UML:").weak());
        ui.monospace(text);
    });
}

fn ok_cancel(ui: &mut Ui, ok_label: &str, enter: bool) -> (bool, bool) {
    ui.add_space(8.0);
    let mut ok = false;
    let mut cancel = false;
    ui.horizontal(|ui| {
        ok = ui.button(RichText::new(ok_label).strong()).clicked() || enter;
        cancel = ui.button(t("Cancel")).clicked();
    });
    (ok, cancel)
}

/// Text field for a UML type with a drop-down of common choices.
fn type_field(ui: &mut Ui, id: &str, value: &mut String, classes: &[String]) {
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(value).hint_text("int, str, (int,int), list[Ball] …").desired_width(260.0));
        egui::ComboBox::from_id_salt(id).selected_text(t("pick")).width(70.0).show_ui(ui, |ui| {
            for t in ["", "int", "float", "str", "bool", "list", "dict", "(int,int)", "(int,int,int)"] {
                ui.selectable_value(value, t.to_string(), if t.is_empty() { "(none)" } else { t });
            }
            for c in classes {
                ui.selectable_value(value, c.clone(), c);
                ui.selectable_value(value, format!("list[{c}]"), format!("list[{c}]"));
            }
        });
    });
}

/// Insert an import line after the existing imports at the top of a file.
fn insert_import(src: &str, import: &str) -> String {
    let lines: Vec<&str> = src.lines().collect();
    let last_import = lines
        .iter()
        .take_while(|l| {
            let t = l.trim();
            t.is_empty() || t.starts_with('#') || t.starts_with("import ") || t.starts_with("from ")
        })
        .enumerate()
        .filter(|(_, l)| l.starts_with("import ") || l.starts_with("from "))
        .map(|(i, _)| i)
        .last();
    let mut out: Vec<String> = lines.iter().map(|s| s.to_string()).collect();
    match last_import {
        Some(i) => out.insert(i + 1, import.to_string()),
        None => {
            out.insert(0, import.to_string());
            if out.len() > 1 {
                out.insert(1, String::new());
            }
        }
    }
    let mut s = out.join("\n");
    s.push('\n');
    s
}

/// Show the contents of a side panel without letting them widen it. A panel
/// that is wider than the user drags it leaves an unpainted (black) strip.
fn keep_panel_size<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let rect = ui.available_rect_before_wrap();
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(Layout::top_down(Align::Min)));
    child.shrink_clip_rect(rect);
    let r = add(&mut child);
    ui.advance_cursor_after_rect(rect);
    r
}

impl eframe::App for EduPythonApp {
    /// Anything no panel paints has the window color instead of black.
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        crate::lang::set(self.settings.lang(self.school.language));
        self.recovery.tick(self.project.as_ref(), &ctx);
        if self.recovery.pending().is_some() || self.recovery.error.is_some() {
            egui::Panel::top("recovery").show(ui, |ui| {
                if self.recovery.pending().is_some() && ui.button(t("Review recovered work…")).clicked() {
                    self.dialog = Some(Dialog::Recovery {confirm:false,error:String::new()});
                }
                if self.recovery.error.is_some() {ui.label(t("Recovery unavailable. Save your work regularly."));}
            });
        }
        // background work
        if let Some(rx) = &self.python_rx {
            if let Ok(info) = rx.try_recv() {
                self.python_rx = None;
                self.preparing_python = false;
                if let Some(e) = info.bundled_error.clone().filter(|_| info.source != Source::Bundled) {
                    let instead = match info.source {
                        Source::NotFound => String::new(),
                        _ => crate::lang::tr!(" Using {} ({}) instead.", " Utilisation de {} ({}).", " Stattdessen wird {} ({}) verwendet.", info.version, info.source.label()),
                    };
                    self.error(crate::lang::tr!("The built-in Python could not be prepared: {e}.{instead}", "Impossible de préparer Python intégré. {e}.{instead}", "Das mitgelieferte Python konnte nicht vorbereitet werden: {e}.{instead}"));
                }
                self.python = Some(info);
            }
        }
        if let Some(Ok(result)) = self.booklet_rx.as_ref().map(|rx| rx.try_recv()) {
            self.booklet_rx = None;
            match result {
                Ok(path) if self.booklet.is_none() => {
                    self.booklet = Some(Booklet::new(path, crate::runtime::BUNDLED_BOOKLET_TITLE.to_string(), 0));
                    self.booklet_error = None;
                }
                Ok(_) => {}
                Err(e) => self.booklet_error = Some(e),
            }
        }
        let focused = ctx.input(|i| i.focused);
        if focused && !self.focused && self.dialog.is_none() && let Some(p) = &self.project {
            self.check_files(&(0..p.files.len()).collect::<Vec<_>>(), !p.loose);
        }
        self.focused = focused;
        self.poll_runner(&ctx);
        if self.uml_stale {
            if let Some(p) = &self.project {
                self.classes = if p.loose {
                    let dir = p.path_of(self.active);
                    parse_project(p.files.iter().enumerate().filter(|(i,_)| p.path_of(*i).parent() == dir.parent())
                        .map(|(_,f)| (f.name.as_str(), f.text.as_str())))
                } else {
                    parse_project(p.members().map(|f| (f.name.as_str(), f.text.as_str())))
                };
            } else {
                self.classes.clear();
            }
            self.uml_stale = false;
        }

        // close handling
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.is_dirty() && !self.allow_close {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                if self.dialog.is_none() {
                    self.dialog = Some(Dialog::Unsaved(Pending::Close));
                }
            } else {
                self.close_project_quietly();
                self.settings.ui_zoom = ctx.zoom_factor();
                if let Some(b) = &self.booklet {
                    self.settings.booklet_page = b.page;
                }
                self.settings.save();
            }
        }
        if self.allow_close {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }

        if self.dialog.is_none() {
            self.handle_dropped_files(&ctx);
            self.shortcuts(&ctx);
        }

        // window title
        let title = match &self.project {
            Some(p) => format!("{}{} — EduPython", self.shown_name().unwrap_or_default(), if p.is_dirty() { " •" } else { "" }),
            None => "EduPython".into(),
        };
        if title != self.window_title {
            ctx.send_viewport_cmd(ViewportCommand::Title(title.clone()));
            self.window_title = title;
        }

        egui::Panel::top("menu").show(ui, |ui| self.menu_bar(ui));
        egui::Panel::top("toolbar").show(ui, |ui| {
            ui.add_space(3.0);
            self.toolbar(ui);
            ui.add_space(3.0);
        });

        if self.school.setup_error.is_some() || self.school.booklet_error.is_some() {
            egui::Panel::top("setup_problem").show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(ui.visuals().warn_fg_color, t(self.school.setup_error.as_ref().or(self.school.booklet_error.as_ref()).unwrap()));
                    if ui.button(t("Retry")).clicked() { self.retry_setup(&ctx); }
                });
            });
        }
        let width = ui.available_width();
        let (show_uml, show_booklet) = self.visible_panels(width);
        let side_limit = ((width - 490.0) / if show_uml && show_booklet {2.0} else {1.0}).max(230.0);
        if show_booklet {
            if let Some(b) = self.booklet.as_mut() {
                egui::Panel::right("booklet").resizable(true).default_size(440.0).min_size(220.0).max_size(side_limit).show(ui, |ui| keep_panel_size(ui, |ui| b.show(ui)));
            } else {
                egui::Panel::right("booklet").resizable(true).default_size(360.0).min_size(220.0).max_size(side_limit).show(ui, |ui| keep_panel_size(ui, |ui| self.missing_booklet(ui)));
            }
        }

        if self.project.is_some() {
            let running = self.is_running();
            let font = self.settings.editor_font_size;
            let dark = self.settings.dark;
            let height_limit = (ui.available_height()*0.43).max(85.0);
            egui::Panel::bottom("console").resizable(true).default_size(175.0).min_size(80.0).max_size(height_limit).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.strong(t("Console"));
                    if self.console.truncated { ui.label(t("Output shortened")); }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button(t("Clear")).clicked() {
                            self.console.clear();
                        }
                        if ui.small_button(t("Copy")).clicked() {
                            ui.ctx().copy_text(self.console.all_text());
                        }
                    });
                });
                match self.console.show(ui, running, font, dark) {
                    ConsoleAction::None => {}
                    ConsoleAction::SendInput(line) => {
                        self.console.end_line();
                        self.console.push(Kind::Input, &format!("{line}\n"));
                        if let Some(r) = self.runner.as_mut() {
                            if !r.send_line(&line) { self.error(t("Input busy. Please try again.")); }
                        }
                    }
                    ConsoleAction::Goto(path, line) => match self.project_file_for(&path) {
                        Some(idx) => {
                            self.active = idx;
                            self.uml_stale = true;
                            self.goto = Some((idx, line));
                        }
                        None => self.status = crate::lang::tr!("{path} is not part of this project", "{path} ne fait pas partie de ce projet", "{path} gehört nicht zu diesem Projekt"),
                    },
                }
            });

            if show_uml {
                let mut action = None;
                egui::Panel::left("uml").resizable(true).default_size(360.0).min_size(220.0).max_size(side_limit).show(ui, |ui| {
                    let p = self.project.as_mut().unwrap();
                    self.uml.show_grid = self.settings.uml_grid;
                    action = keep_panel_size(ui, |ui| self.uml.show(ui, &self.classes, &mut p.uml_positions, self.settings.dark));
                });
                if let Some(a) = action {
                    self.handle_uml_action(a);
                }
            }
        }

        egui::CentralPanel::default().show(ui, |ui| self.editor_area(ui));
        self.dialogs(&ctx);
        self.drop_hint(&ctx);
    }

    /// On a Mac, Ctrl works like Cmd for every shortcut (Ctrl+S, Ctrl+Z,
    /// Ctrl+C/V/X, Ctrl+A, …), because pupils also use Windows at school.
    #[cfg(target_os = "macos")]
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        ctrl_as_cmd(raw);
    }

    fn on_exit(&mut self) {
        self.close_project_quietly();
        if let Some(b) = &self.booklet {
            self.settings.booklet_page = b.page;
        }
        self.settings.save();
    }
}

/// The module name from "ModuleNotFoundError: No module named 'x'" (top-level package).
fn missing_module(stderr: &str) -> Option<String> {
    let rest = stderr.split("No module named '").nth(1)?;
    let name = rest.split('\'').next()?;
    Some(name.split('.').next().unwrap_or(name).to_string())
}

/// Rewrite Ctrl (without Cmd) into Cmd in all input of this frame, and turn
/// Ctrl+C / Ctrl+X / Ctrl+V into copy / cut / paste like egui does for Cmd.
#[cfg(target_os = "macos")]
fn ctrl_as_cmd(raw: &mut egui::RawInput) {
    fn fix(m: &mut Modifiers) -> bool {
        if m.ctrl && !m.mac_cmd {
            m.ctrl = false;
            m.mac_cmd = true;
            m.command = true;
            true
        } else {
            false
        }
    }
    let mut events = Vec::with_capacity(raw.events.len());
    for mut ev in std::mem::take(&mut raw.events) {
        match &mut ev {
            egui::Event::Key { key, pressed, modifiers, .. } => {
                let was_ctrl = fix(modifiers);
                let plain = !modifiers.shift && !modifiers.alt;
                if was_ctrl && *pressed && plain {
                    match key {
                        Key::C => {
                            events.push(egui::Event::Copy);
                            continue;
                        }
                        Key::X => {
                            events.push(egui::Event::Cut);
                            continue;
                        }
                        Key::V => {
                            let text = arboard::Clipboard::new().and_then(|mut c| c.get_text()).unwrap_or_default();
                            if !text.is_empty() {
                                events.push(egui::Event::Paste(text.replace("\r\n", "\n")));
                            }
                            continue;
                        }
                        _ => {}
                    }
                }
            }
            egui::Event::PointerButton { modifiers, .. }
            | egui::Event::MouseWheel { modifiers, .. }
            | egui::Event::ModifiersChanged(modifiers) => {
                fix(modifiers);
            }
            _ => {}
        }
        events.push(ev);
    }
    raw.events = events;
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn ctrl_works_like_cmd_on_mac() {
        let ctrl = Modifiers { ctrl: true, ..Default::default() };
        let key = |k: Key| egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: ctrl };
        let mut raw = egui::RawInput { events: vec![key(Key::Z), key(Key::C), egui::Event::ModifiersChanged(ctrl)], ..Default::default() };
        ctrl_as_cmd(&mut raw);
        match &raw.events[0] {
            egui::Event::Key { modifiers, .. } => assert!(modifiers.command && modifiers.mac_cmd && !modifiers.ctrl),
            e => panic!("{e:?}"),
        }
        assert!(matches!(raw.events[1], egui::Event::Copy));
        assert!(matches!(raw.events[2], egui::Event::ModifiersChanged(m) if m.command));
    }
}

#[cfg(test)]
mod panel_tests {
    use super::*;

    /// While the edge is dragged, the next panel must start at the mouse.
    #[test]
    fn uml_panel_follows_the_mouse() {
        let ctx = Context::default();
        let mut uml = UmlView::default();
        let mut positions = Default::default();
        let mut frame = |events: Vec<egui::Event>| {
            let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 600.0));
            let mut left = 0.0;
            let input = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                egui::Panel::left("uml").resizable(true).default_size(460.0).min_size(220.0).show(ui, |ui| {
                    keep_panel_size(ui, |ui| uml.show(ui, &[], &mut positions, false));
                });
                left = ui.available_rect_before_wrap().left();
            });
            out.textures_delta.clear();
            left
        };
        let button = |x: f32, pressed| egui::Event::PointerButton {
            pos: egui::pos2(x, 300.0),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let at = |x: f32| egui::Event::PointerMoved(egui::pos2(x, 300.0));
        let start = frame(vec![]);
        frame(vec![at(start)]);
        frame(vec![button(start, true)]);
        for x in [400.0, 320.0, 250.0] {
            frame(vec![at(x)]);
            let left = frame(vec![at(x)]);
            assert!((left - x).abs() < 3.0, "dragged to {x}, but the next panel starts at {left}");
        }
        frame(vec![button(250.0, false)]);
        let left = frame(vec![]);
        assert!((left - 250.0).abs() < 3.0, "after release: {left}");
    }
}
