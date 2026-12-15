//! Finding a Python interpreter and running student programs.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, SyncSender, channel, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::config::SchoolConfig;

/// On Windows, never flash a console window for the child process.
#[cfg(windows)]
pub fn hide_window(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW);
}
#[cfg(not(windows))]
pub fn hide_window(_cmd: &mut Command) {}

#[derive(Clone, Debug, PartialEq)]
pub struct PythonExec {
    pub command: String,
    pub pre_args: Vec<String>,
    /// Extra package folders (school config), put in front of `PYTHONPATH`.
    pub extra_path: Vec<PathBuf>,
    /// The built-in Python: ignore packages and settings of other Pythons on
    /// this computer (`pip install --user`, `PYTHONPATH`, `PYTHONHOME`).
    pub isolated: bool,
}

impl PythonExec {
    fn new(command: impl Into<String>) -> Self {
        Self { command: command.into(), pre_args: Vec::new(), extra_path: Vec::new(), isolated: false }
    }

    fn bundled(path: &std::path::Path) -> Self {
        Self { isolated: true, ..Self::new(path.to_string_lossy()) }
    }

    fn with_extra_path(mut self, extra: &[PathBuf]) -> Self {
        self.extra_path = extra.to_vec();
        self
    }

    pub fn display(&self) -> String {
        if self.pre_args.is_empty() {
            self.command.clone()
        } else {
            format!("{} {}", self.command, self.pre_args.join(" "))
        }
    }

    fn command(&self) -> Command {
        let mut cmd = Command::new(&self.command);
        cmd.args(&self.pre_args);
        cmd.env("PYGAME_HIDE_SUPPORT_PROMPT", "1");
        if self.isolated {
            cmd.env("PYTHONNOUSERSITE", "1").env_remove("PYTHONPATH").env_remove("PYTHONHOME");
        }
        if !self.extra_path.is_empty() {
            let mut paths = self.extra_path.clone();
            if let Some(old) = std::env::var_os("PYTHONPATH").filter(|_| !self.isolated) {
                paths.extend(std::env::split_paths(&old));
            }
            if let Ok(joined) = std::env::join_paths(paths) {
                cmd.env("PYTHONPATH", joined);
            }
        }
        hide_window(&mut cmd);
        cmd
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    /// From the school's edupython.ini
    School,
    Bundled,
    Custom,
    Auto,
    NotFound,
}

impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Source::School => crate::lang::t("set by your school"),
            Source::Bundled => crate::lang::t("bundled"),
            Source::Custom => crate::lang::t("chosen by you"),
            Source::Auto => crate::lang::t("found automatically"),
            Source::NotFound => crate::lang::t("not found"),
        }
    }
}

#[derive(Clone, Debug)]
pub struct PythonInfo {
    pub exec: PythonExec,
    pub source: Source,
    pub version: String,
    /// Packages to check (school config, default: pygame) and whether they are installed.
    pub packages: Vec<(String, bool)>,
    /// Every installed library as (name, version), sorted by name.
    pub installed: Vec<(String, String)>,
    /// Why the built-in Python could not be used (when another one was taken instead).
    pub bundled_error: Option<String>,
}

impl PythonInfo {
    pub fn missing(&self) -> Vec<&str> {
        self.packages.iter().filter(|(_, ok)| !ok).map(|(p, _)| p.as_str()).collect()
    }

    /// One line per package, e.g. "pygame: installed".
    pub fn packages_summary(&self) -> String {
        self.packages
            .iter()
            .map(|(p, ok)| format!("{p}: {}", if *ok { crate::lang::t("installed") } else { crate::lang::t("not installed") }))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Returns the Python version (e.g. "Python 3.12.1") if `exec` is Python 3.
fn probe(exec: &PythonExec) -> Option<String> {
    let out = exec
        .command()
        .args(["-c", "import sys; print('ok', sys.version.split()[0], sys.version_info[0])"])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let s = String::from_utf8_lossy(&out.stdout);
    let mut parts = s.split_whitespace();
    if parts.next()? != "ok" {
        return None;
    }
    let version = parts.next()?.to_string();
    (parts.next()? == "3").then(|| format!("Python {version}"))
}

/// Which of `packages` can be imported (one Python call for all of them).
pub fn check_packages(exec: &PythonExec, packages: &[String]) -> Vec<(String, bool)> {
    if packages.is_empty() {
        return Vec::new();
    }
    let script = "import sys, importlib.util\nfor n in sys.argv[1:]:\n    try:\n        ok = importlib.util.find_spec(n) is not None\n    except Exception:\n        ok = False\n    print(n, 'yes' if ok else 'no')\n";
    let out = exec.command().arg("-c").arg(script).args(packages).stdin(Stdio::null()).output();
    let text = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    packages
        .iter()
        .map(|p| {
            let ok = text.lines().any(|l| l.trim() == format!("{p} yes"));
            (p.clone(), ok)
        })
        .collect()
}

/// Tools pupils never import; left out of the list.
const HIDDEN_LIBRARIES: [&str; 4] = ["pip", "setuptools", "wheel", "distribute"];

/// All installed libraries (name, version), sorted by name, ignoring case.
/// Includes the school's `packages_path` folders (they are on `PYTHONPATH`).
pub fn list_installed(exec: &PythonExec) -> Vec<(String, String)> {
    let script = "import importlib.metadata as m\nfor d in m.distributions():\n    try:\n        print(d.metadata['Name'] + '\\t' + (d.version or ''))\n    except Exception:\n        pass\n";
    let Ok(out) = exec.command().arg("-c").arg(script).stdin(Stdio::null()).output() else { return Vec::new() };
    parse_installed(&String::from_utf8_lossy(&out.stdout))
}

fn parse_installed(text: &str) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = text
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(n, ver)| (n.trim().to_string(), ver.trim().to_string()))
        .filter(|(n, _)| !n.is_empty() && !HIDDEN_LIBRARIES.iter().any(|h| h.eq_ignore_ascii_case(n)))
        .collect();
    v.sort_by_key(|(n, _)| n.to_lowercase());
    // The same library can be found twice (e.g. user and system site-packages): keep the first.
    v.dedup_by(|a, b| a.0.eq_ignore_ascii_case(&b.0));
    v
}

/// The built-in Python, or why it could not be unpacked.
fn bundled_candidates() -> Result<Vec<PythonExec>, String> {
    match crate::runtime::embedded_python() {
        Some(Ok(p)) => return Ok(vec![PythonExec::bundled(&p)]),
        Some(Err(e)) => return Err(e),
        None => {}
    }
    let Ok(exe) = std::env::current_exe() else { return Ok(vec![]) };
    let Some(dir) = exe.parent() else { return Ok(vec![]) };
    // A `python-runtime` folder next to the program also works (portable folder).
    let mut roots: Vec<PathBuf> = vec![dir.join("python-runtime")];
    // macOS .app bundle: Contents/MacOS/edupython → Contents/Resources
    roots.push(dir.join("../Resources/python-runtime"));
    Ok(roots
        .into_iter()
        .map(|r| {
            if cfg!(windows) {
                r.join("python.exe")
            } else {
                r.join("bin").join("python3")
            }
        })
        .filter(|p| p.exists())
        .map(|p| PythonExec::bundled(&p))
        .collect())
}

fn system_candidates() -> Vec<PythonExec> {
    if cfg!(windows) {
        let mut v = vec![
            PythonExec { command: "py".into(), pre_args: vec!["-3".into()], extra_path: Vec::new(), isolated: false },
            PythonExec::new("python"),
            PythonExec::new("python3"),
        ];
        if let Some(local) = dirs::data_local_dir() {
            for ver in ["314", "313", "312", "311", "310"] {
                v.push(PythonExec::new(
                    local.join(format!("Programs/Python/Python{ver}/python.exe")).to_string_lossy(),
                ));
            }
        }
        v
    } else {
        [
            "/opt/homebrew/bin/python3",
            "/usr/local/bin/python3",
            "/Library/Frameworks/Python.framework/Versions/Current/bin/python3",
            "python3",
            "/usr/bin/python3",
            "python",
        ]
        .into_iter()
        .map(PythonExec::new)
        .collect()
    }
}

/// Find an interpreter. Order:
/// 1. the school's edupython.ini paths (always first)
/// 2. if the ini allows it (or there is none): user choice → bundled → automatic search
pub fn detect(cfg: &SchoolConfig, custom: Option<&str>) -> PythonInfo {
    let extra = &cfg.packages_path;
    let mut found: Option<(PythonExec, Source, String)> = None;
    for p in &cfg.python_paths {
        let c = PythonExec::new(p).with_extra_path(extra);
        if let Some(v) = probe(&c) {
            found = Some((c, Source::School, v));
            break;
        }
    }
    let search = cfg.python_paths.is_empty() || cfg.fallback_search;
    if found.is_none() && search && cfg.allow_change {
        if let Some(cmd) = custom.filter(|c| !c.trim().is_empty()) {
            let c = PythonExec::new(cmd.trim()).with_extra_path(extra);
            if let Some(v) = probe(&c) {
                found = Some((c, Source::Custom, v));
            }
        }
    }
    let mut bundled_error = None;
    if found.is_none() && search {
        match bundled_candidates() {
            Ok(candidates) => {
                for c in candidates {
                    let c = c.with_extra_path(extra);
                    if let Some(v) = probe(&c) {
                        found = Some((c, Source::Bundled, v));
                        break;
                    }
                    bundled_error = Some(crate::lang::tr!("{} does not start (blocked by antivirus?)", "{} ne démarre pas. Vérifie l’antivirus.", "{} startet nicht (vom Virenscanner blockiert?)", c.display()));
                }
            }
            Err(e) => bundled_error = Some(e),
        }
    }
    if found.is_none() && search {
        for c in system_candidates() {
            let c = c.with_extra_path(extra);
            if let Some(v) = probe(&c) {
                found = Some((c, Source::Auto, v));
                break;
            }
        }
    }
    match found {
        Some((exec, source, version)) => {
            let packages = check_packages(&exec, &cfg.packages);
            let installed = list_installed(&exec);
            PythonInfo { exec, source, version, packages, installed, bundled_error }
        }
        None => PythonInfo {
            exec: PythonExec::new(if cfg!(windows) { "python" } else { "python3" }),
            source: Source::NotFound,
            version: "—".into(),
            packages: cfg.packages.iter().map(|p| (p.clone(), false)).collect(),
            installed: Vec::new(),
            bundled_error,
        },
    }
}

/// Python reports one-based source positions. Never execute pupil code or
/// load the project, site packages or user startup hooks during a check.
#[derive(Debug, serde::Deserialize)]
pub struct SyntaxIssue {
    pub line: usize,
    pub column: usize,
    pub message: String,
}

#[derive(Debug, serde::Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ExitReason {
    Return,
    Break,
    Continue,
    Raise,
    Branches,
}

#[derive(Debug, serde::Deserialize)]
pub struct Unreachable {
    pub line: usize,
    pub column: usize,
    pub reason: ExitReason,
}

#[derive(Default, Debug, serde::Deserialize)]
pub struct CheckResult {
    pub error: Option<SyntaxIssue>,
    pub warnings: Vec<Unreachable>,
}

pub fn compile_source(exec: &PythonExec, text: &str, live: bool) -> Result<CheckResult, String> {
    compile_within(exec, text, live, Duration::from_secs(10))
}

/// A Python that hangs is stopped after `limit`, so that later checks still run.
fn compile_within(exec: &PythonExec, text: &str, live: bool, limit: Duration) -> Result<CheckResult, String> {
    const CHECK: &str = include_str!("check_source.py");
    let mode = if live { "live" } else { "syntax" };
    let mut child = exec.command()
        .args(["-I", "-S", "-W", "ignore", "-c", CHECK, mode])
        .stdin(Stdio::piped()).stderr(Stdio::null()).stdout(Stdio::piped())
        .spawn().map_err(|e| e.to_string())?;
    let (mut stdin, mut stdout) = (child.stdin.take().unwrap(), child.stdout.take().unwrap());
    let source = text.to_owned();
    let (tx, rx) = channel();
    // Not joined: after a timeout, a grandchild (Windows `py`) may keep the pipes open.
    thread::spawn(move || {
        let mut out = Vec::new();
        let result = stdin.write_all(source.as_bytes());
        drop(stdin);
        let _ = tx.send(result.and_then(|()| stdout.read_to_end(&mut out)).map(|_| out));
    });
    let out = rx.recv_timeout(limit);
    if out.is_err() {
        let _ = child.kill();
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    match out {
        Ok(Ok(out)) if status.success() => serde_json::from_slice(&out).map_err(|e| e.to_string()),
        _ => Err(crate::lang::t("Syntax check unavailable").into()),
    }
}

pub fn syntax_check(exec: &PythonExec, text: &str) -> Result<(), String> {
    if let Some(issue) = compile_source(exec, text, false)?.error {
        let detail = crate::lang::python_message(&issue.message);
        return Err(crate::lang::tr!("No code changed. Check the Python syntax. {detail}", "Le code reste inchangé. Vérifie la syntaxe Python. {detail}", "Der Code wurde nicht geändert. Prüfe die Python-Syntax. {detail}"));
    }
    Ok(())
}

/// Check a user-entered interpreter path.
pub fn validate(command: &str) -> Result<String, String> {
    probe(&PythonExec::new(command.trim()))
        .ok_or_else(|| crate::lang::tr!("'{}' is not a working Python 3 interpreter.", "« {} » ne fonctionne pas comme interpréteur Python 3.", "„{}“ ist kein funktionierender Python-3-Interpreter.", command.trim()))
}

/// Detect in the background so the window opens instantly.
pub fn detect_async(cfg: SchoolConfig, custom: Option<String>, ctx: eframe::egui::Context) -> Receiver<PythonInfo> {
    let (tx, rx) = channel();
    let lang = crate::lang::current();
    thread::spawn(move || {
        crate::lang::set(lang);
        let info = detect(&cfg, custom.as_deref());
        let _ = tx.send(info);
        ctx.request_repaint();
    });
    rx
}

// ─────────────────────────────────────────────────────────────────────────────
// Running programs
// ─────────────────────────────────────────────────────────────────────────────

pub enum RunEvent {
    Stdout(String),
    Stderr(String),
    Exit(Option<i32>),
}

pub struct Runner {
    child: Arc<Mutex<Option<Child>>>,
    stdin: Option<SyncSender<String>>,
    #[cfg(windows)]
    job: Option<std::os::windows::io::OwnedHandle>,
    rx: Receiver<RunEvent>,
    finished: bool,
}

fn spawn_reader(mut src: impl Read + Send + 'static, tx: SyncSender<RunEvent>, ctx: eframe::egui::Context, err: bool) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut buf = [0u8; 4096];
        let mut pending: Vec<u8> = Vec::new();
        loop {
            match src.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    pending.extend_from_slice(&buf[..n]);
                    // Only emit complete UTF-8 sequences; keep a split char for later.
                    let valid = match std::str::from_utf8(&pending) {
                        Ok(_) => pending.len(),
                        Err(e) if e.error_len().is_none() => e.valid_up_to(),
                        Err(_) => pending.len(),
                    };
                    let chunk: Vec<u8> = pending.drain(..valid).collect();
                    let text = String::from_utf8_lossy(&chunk).into_owned();
                    let ev = if err { RunEvent::Stderr(text) } else { RunEvent::Stdout(text) };
                    if tx.send(ev).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            }
        }
        if !pending.is_empty() {
            let text = String::from_utf8_lossy(&pending).into_owned();
            let _ = tx.send(if err { RunEvent::Stderr(text) } else { RunEvent::Stdout(text) });
        }
    })
}

fn input_writer(mut pipe: ChildStdin) -> SyncSender<String> {
    let (tx, rx) = sync_channel::<String>(8);
    thread::spawn(move || {
        for line in rx {
            if writeln!(pipe, "{line}").and_then(|_| pipe.flush()).is_err() { break; }
        }
    });
    tx
}

#[cfg(windows)]
fn windows_job(child: &Child) -> Option<std::os::windows::io::OwnedHandle> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::System::JobObjects::*;
    // SAFETY: the new handle has exactly one owner. The information struct
    // stays alive during the synchronous call. The process handle is borrowed.
    unsafe {
        let raw = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if raw.is_null() { return None; }
        let job = OwnedHandle::from_raw_handle(raw);
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        if SetInformationJobObject(raw, JobObjectExtendedLimitInformation, &info as *const _ as *const std::ffi::c_void,
            std::mem::size_of_val(&info) as u32) != 0 && AssignProcessToJobObject(raw, child.as_raw_handle()) != 0 {
            Some(job)
        } else { None }
    }
}

impl Runner {
    /// Run `python -u <args>` in `dir`.
    pub fn start(exec: &PythonExec, dir: &Path, args: &[&str], ctx: &eframe::egui::Context) -> Result<Runner, String> {
        let mut cmd = exec.command();
        cmd.arg("-u")
            .args(args)
            .current_dir(dir)
            .env("PYTHONUNBUFFERED", "1")
            .env("PYTHONIOENCODING", "utf-8")
            .env("PYTHONUTF8", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }
        let mut child = cmd.spawn().map_err(|e| crate::lang::tr!("Could not start Python ({}): {e}", "Impossible de démarrer Python ({}). {e}", "Python konnte nicht gestartet werden ({}): {e}", exec.display()))?;

        #[cfg(windows)]
        let job = windows_job(&child);
        // Backpressure in both directions. Neither a fast print loop nor
        // a program ignoring stdin should exhaust memory or block the UI.
        let (tx, rx) = sync_channel(64);
        let stdin = child.stdin.take().map(input_writer);
        let out = spawn_reader(child.stdout.take().unwrap(), tx.clone(), ctx.clone(), false);
        let err = spawn_reader(child.stderr.take().unwrap(), tx.clone(), ctx.clone(), true);

        let child = Arc::new(Mutex::new(Some(child)));
        let watch = Arc::clone(&child);
        let ctx = ctx.clone();
        thread::spawn(move || {
            let code = loop {
                thread::sleep(Duration::from_millis(40));
                let mut lock = watch.lock().unwrap();
                match lock.as_mut().map(|c| c.try_wait()) {
                    Some(Ok(Some(status))) => break status.code(),
                    Some(Ok(None)) => continue,
                    _ => break None,
                }
            };
            // Let the readers flush everything before reporting the exit.
            let _ = out.join();
            let _ = err.join();
            let _ = tx.send(RunEvent::Exit(code));
            ctx.request_repaint();
        });

        Ok(Runner { child, stdin, rx, finished: false, #[cfg(windows)] job })
    }

    pub fn poll(&mut self) -> Vec<RunEvent> {
        let events: Vec<RunEvent> = self.rx.try_iter().take(16).collect();
        if events.iter().any(|e| matches!(e, RunEvent::Exit(_))) {
            self.finished = true;
        }
        events
    }

    pub fn is_running(&self) -> bool {
        !self.finished
    }

    pub fn send_line(&mut self, line: &str) -> bool {
        self.stdin.as_ref().is_some_and(|s| s.try_send(line.to_string()).is_ok())
    }

    pub fn kill(&mut self) {
        if self.finished { return; }
        self.stdin = None;
        #[cfg(windows)]
        { self.job.take(); }
        if let Some(child) = self.child.lock().unwrap().as_mut() {
            #[cfg(unix)]
            // SAFETY: the child was started in its own new process group.
            unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL); }
            let _ = child.kill();
        }
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        if !self.finished {
            self.kill();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_python_is_isolated() {
        let env = |e: &PythonExec| -> std::collections::HashMap<String, Option<String>> {
            e.command()
                .get_envs()
                .map(|(k, v)| (k.to_string_lossy().into_owned(), v.map(|v| v.to_string_lossy().into_owned())))
                .collect()
        };
        let b = env(&PythonExec::bundled(std::path::Path::new("python3")));
        assert_eq!(b["PYTHONNOUSERSITE"].as_deref(), Some("1"));
        assert_eq!((&b["PYTHONPATH"], &b["PYTHONHOME"]), (&None, &None), "removed");
        assert!(!env(&PythonExec::new("python3")).contains_key("PYTHONNOUSERSITE"));
        // The school's package folders still work.
        let b = env(&PythonExec::bundled(std::path::Path::new("python3")).with_extra_path(&["libs".into()]));
        assert_eq!(b["PYTHONPATH"].as_deref(), Some("libs"));
    }

    #[test]
    fn run_with_input_and_error() {
        let info = detect(&SchoolConfig::default(), None);
        if info.source == Source::NotFound {
            return; // no Python on this machine
        }
        let dir = std::env::temp_dir().join(format!("edupython-run-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("main.py"), "n = input('Name? ')\nprint('Hi', n, 'é')\nraise ValueError('boom')\n").unwrap();
        let ctx = eframe::egui::Context::default();
        let mut r = Runner::start(&info.exec, &dir, &["main.py"], &ctx).unwrap();
        r.send_line("Bob");
        let (mut out, mut err, mut code) = (String::new(), String::new(), None);
        for _ in 0..250 {
            for ev in r.poll() {
                match ev {
                    RunEvent::Stdout(s) => out.push_str(&s),
                    RunEvent::Stderr(s) => err.push_str(&s),
                    RunEvent::Exit(c) => code = Some(c),
                }
            }
            if code.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        // Windows Python writes "\r\n"; the console strips "\r" the same way.
        assert_eq!(out.replace("\r\n", "\n"), "Name? Hi Bob é\n");
        assert!(err.contains("ValueError: boom"), "{err}");
        assert!(err.contains("line 3"));
        assert_eq!(code, Some(Some(1)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn kill_stops_program() {
        let info = detect(&SchoolConfig::default(), None);
        if info.source == Source::NotFound {
            return;
        }
        let dir = std::env::temp_dir();
        let ctx = eframe::egui::Context::default();
        let mut r = Runner::start(&info.exec, &dir, &["-c", "while True: pass"], &ctx).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        assert!(r.is_running());
        r.kill();
        for _ in 0..100 {
            r.poll();
            if !r.is_running() {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("program was not stopped");
    }

    #[test]
    fn installed_list_is_sorted_and_clean() {
        let text = "pygame\t2.6.1\nnumpy\t2.1.0\npip\t24.0\nNumPy\t1.0\nbroken line\nAttrs\t23.1\n";
        assert_eq!(
            parse_installed(text),
            [("Attrs".to_string(), "23.1".to_string()), ("numpy".into(), "2.1.0".into()), ("pygame".into(), "2.6.1".into())]
        );
    }

    #[test]
    fn school_paths_come_first_and_packages_are_checked() {
        let auto = detect(&SchoolConfig::default(), None);
        if auto.source == Source::NotFound {
            return;
        }
        let cfg = SchoolConfig {
            source: Some(PathBuf::from("edupython.ini")),
            python_paths: vec!["/no/such/python".into(), auto.exec.command.clone()],
            fallback_search: false,
            packages: vec!["json".into(), "no_such_module_xyz".into()],
            ..SchoolConfig::default()
        };
        let info = detect(&cfg, Some("/also/not/python"));
        assert_eq!(info.source, Source::School);
        assert_eq!(info.packages, [("json".to_string(), true), ("no_such_module_xyz".to_string(), false)]);
        assert_eq!(info.missing(), ["no_such_module_xyz"]);
        assert!(info.installed.iter().all(|(n, _)| n != "pip"), "pip is hidden");

        // Nothing from the ini works and searching is off → not found.
        let cfg = SchoolConfig { python_paths: vec!["/no/such/python".into()], ..cfg };
        assert_eq!(detect(&cfg, None).source, Source::NotFound);
    }
}

/// Wizard only. Import requested packages in a child away from the work folder.
pub fn import_checks(exec: &PythonExec, packages: &[String]) -> Vec<(String, bool)> {
    let code = "import importlib,sys\nfor name in sys.argv[1:]:\n try:\n  importlib.import_module(name)\n  print('OK',name)\n except Exception: pass";
    let result = exec.command().current_dir(std::env::temp_dir()).env("MPLBACKEND", "Agg")
        .args(["-B","-c",code]).args(packages).stdin(Stdio::null()).output();
    let output=result.map(|o|String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    packages.iter().map(|name|(name.clone(),output.lines().any(|l|l==format!("OK {name}")))).collect()
}

#[cfg(all(test,feature="bundled-python"))]
#[test]
fn packaged_python_imports_teaching_libraries() {
    let path=crate::runtime::embedded_python().unwrap().unwrap();
    let e=PythonExec::bundled(&path);
    let pkgs=["pygame", "numpy", "matplotlib.pyplot", "tkinter", "nuitka", "zstandard"].map(String::from);
    for (name,ok) in import_checks(&e,&pkgs){assert!(ok,"failed to import {name}");}
}

#[test]
fn fast_output_stays_bounded_and_can_be_stopped() {
    let info=detect(&SchoolConfig::default(),None);
    if info.source==Source::NotFound {return;}
    let ctx=eframe::egui::Context::default();
    let mut run=Runner::start(&info.exec,&std::env::temp_dir(),
        &["-c","import sys\nwhile True: sys.stdout.write('x'*4096)"],&ctx).unwrap();
    let deadline=std::time::Instant::now()+Duration::from_secs(8);
    let mut saw_output=false;
    while run.is_running() && std::time::Instant::now()<deadline {
        let batch=run.poll();
        assert!(batch.len()<=16);
        if !saw_output && batch.iter().any(|e|matches!(e,RunEvent::Stdout(_))){
            saw_output=true;
            run.kill();
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(saw_output && !run.is_running());
}

#[test]
fn unreachable_marks_only_the_first_statement_after_each_exit() {
    use ExitReason::*;
    let info = detect(&SchoolConfig::default(), None);
    if info.source == Source::NotFound { return; }
    let code = "def example(items):
    for x in items:
        if x:
            break
            print(1)
        continue
        print(2)
    if items:
        raise ValueError()
        print(3)
    return 'é'; print(4)
    print(5)

def sign(x):
    if x > 0:
        return 1
    elif x == 0:
        return 0
    else:
        return -1
    print(6)
";
    let result = compile_source(&info.exec, code, true).unwrap();
    assert!(result.error.is_none());
    let marks: Vec<_> = result.warnings.into_iter().map(|w| (w.line, w.column, w.reason)).collect();
    assert_eq!(marks, vec![(5,13,Break), (7,9,Continue), (10,9,Raise), (11,17,Return), (21,5,Branches)]);
    assert!(syntax_check(&info.exec, code).is_ok(), "warnings must not block UML edits");
    let broken = compile_source(&info.exec, &format!("{code}if x"), true).unwrap();
    assert!(broken.error.is_some() && broken.warnings.is_empty());
}

#[test]
fn conditional_exits_and_separate_blocks_stay_clear() {
    let info = detect(&SchoolConfig::default(), None);
    if info.source == Source::NotFound { return; }
    let code = "def example(items):
    if items:
        return True
    for x in items:
        if x:
            continue
        print(x)
        break
    else:
        print('empty')
    try:
        raise ValueError()
    except ValueError:
        print('caught')
    finally:
        print('cleanup')
    if not items:
        return 0
    else:
        print('still here')
    return False

print('return, break, continue, raise')
";
    let result = compile_source(&info.exec, code, true).unwrap();
    assert!(result.error.is_none() && result.warnings.is_empty());
}

#[cfg(unix)]
#[test]
fn a_hanging_check_is_stopped() {
    let exec = PythonExec {
        command: "/bin/sh".into(), pre_args: vec!["-c".into(), "exec sleep 30".into()], extra_path: vec![], isolated: false,
    };
    let start = std::time::Instant::now();
    // More source than fits in the pipe: writing must not block either.
    assert!(compile_within(&exec, &"x = 1\n".repeat(50_000), true, Duration::from_millis(200)).is_err());
    assert!(start.elapsed() < Duration::from_secs(5));
}

#[test]
fn mixed_exits_are_marked() {
    let info = detect(&SchoolConfig::default(), None);
    if info.source == Source::NotFound { return; }
    let check = |code: &str| -> Vec<_> {
        let result = compile_source(&info.exec, code, true).unwrap();
        assert!(result.error.is_none());
        result.warnings.into_iter().map(|w| (w.line, w.reason)).collect()
    };
    assert_eq!(check("def f(x):\n    if x:\n        return 1\n    else:\n        raise ValueError\n    print(1)"), [(6, ExitReason::Branches)]);
    assert_eq!(check("for x in y:\n    if x:\n        break\n    else:\n        continue\n    print(1)\nprint(2)"), [(6, ExitReason::Branches)]);
    assert_eq!(check("def f(x):\n    if x:\n        return 1\n    elif x is None:\n        raise ValueError\n    print(1)"), []);
}

#[test]
fn long_elif_chains_are_checked() {
    let info = detect(&SchoolConfig::default(), None);
    if info.source == Source::NotFound { return; }
    let chain: String = (1..600).map(|i| format!("    elif x == {i}: return {i}\n")).collect();
    let code = format!("def f(x):\n    if x == 0: return 0\n{chain}    else: return -1\n    print(1)");
    let result = compile_source(&info.exec, &code, true).unwrap();
    assert!(result.error.is_none());
    assert_eq!(result.warnings.into_iter().map(|w| (w.line, w.reason)).collect::<Vec<_>>(), [(603, ExitReason::Branches)]);
}
