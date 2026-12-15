//! Per-account crash drafts. A separate lock prevents a second window from
//! offering a live session. Restoring always creates a new file.
use crate::project::{Project, atomic_write, create_new};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Deserialize, Serialize, PartialEq, Clone)]
pub struct Draft {
    pub name: String,
    pub text: String,
}

struct Session {
    path: PathBuf,
    _lock: File,
    drafts: Vec<Draft>,
}

impl Session {
    fn store(&self) -> io::Result<()> {
        if self.drafts.is_empty() {
            match fs::remove_file(&self.path) {
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
                result => result,
            }
        } else {
            atomic_write(&self.path, &serde_json::to_vec(&self.drafts)?)
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if !self.path.exists() {
            let _ = fs::remove_file(self.path.with_extension("lock"));
        }
    }
}

#[derive(Default)]
pub struct Recovery {
    live: Option<Session>,
    previous: Vec<Session>,
    last: Option<Instant>,
    pub error: Option<String>,
}

impl Recovery {
    pub fn new(days: u32) -> Self {
        if days == 0 {
            return Self::default();
        }
        let result = crate::config::user_dir()
            .ok_or(io::ErrorKind::NotFound.into())
            .and_then(|d| Self::open(&d.join("recovery"), days));
        result.unwrap_or_else(|e: io::Error| Self {
            error: Some(e.to_string()),
            ..Self::default()
        })
    }

    fn open(root: &Path, days: u32) -> io::Result<Self> {
        fs::create_dir_all(root)?;
        let mut previous = vec![];
        for item in fs::read_dir(root)?.flatten() {
            let path = item.path();
            if path.extension().is_none_or(|s| s != "json") || !path.is_file() || path.is_symlink() {
                continue;
            }
            let Ok(lock) = File::options().read(true).write(true).open(path.with_extension("lock")) else {
                continue;
            };
            if lock.try_lock().is_err() {
                continue;
            }
            let age = item.metadata()?.modified()?.elapsed().unwrap_or_default();
            if age > Duration::from_secs(u64::from(days) * 86400) {
                let _ = fs::remove_file(&path);
                let _ = fs::remove_file(path.with_extension("lock"));
                continue;
            }
            if let Ok(drafts) = serde_json::from_slice::<Vec<Draft>>(&fs::read(&path)?) {
                previous.push(Session {
                    path,
                    _lock: lock,
                    drafts,
                });
            }
        }
        let lock = tempfile::Builder::new()
            .prefix("session-")
            .suffix(".lock")
            .tempfile_in(root)?;
        lock.as_file().try_lock().map_err(io::Error::other)?;
        let (file, path) = lock.keep().map_err(|e| e.error)?;
        let live = Some(Session {
            path: path.with_extension("json"),
            _lock: file,
            drafts: vec![],
        });
        Ok(Self {
            live,
            previous,
            ..Default::default()
        })
    }

    pub fn tick(&mut self, project: Option<&Project>, ctx: &eframe::egui::Context) {
        let Some(live) = self.live.as_mut() else { return };
        let dirty = project.is_some_and(Project::is_dirty);
        if !dirty && live.drafts.is_empty() {
            return;
        }
        if dirty {
            let interval = Duration::from_secs(4);
            let remaining = interval.saturating_sub(self.last.map_or(interval, |t| t.elapsed()));
            if !remaining.is_zero()
                && project.is_some_and(|p| p.files.iter().filter(|f| f.is_dirty()).count() == live.drafts.len())
            {
                ctx.request_repaint_after(remaining);
                return;
            }
            ctx.request_repaint_after(interval);
        }
        self.last = Some(Instant::now());
        let next: Vec<_> = project
            .into_iter()
            .flat_map(|p| p.files.iter())
            .filter(|f| f.is_dirty())
            .map(|f| Draft {
                name: f.name.clone(),
                text: f.text.clone(),
            })
            .collect();
        if live.drafts == next && self.error.is_none() {
            return;
        }
        live.drafts = next;
        self.error = live.store().err().map(|e| e.to_string());
    }

    pub fn finish(&mut self) {
        if let Some(live) = self.live.as_mut() {
            live.drafts.clear();
            self.error = live.store().err().map(|e| e.to_string());
        }
    }

    pub fn pending(&self) -> Option<&Draft> {
        self.previous.iter().find_map(|s| s.drafts.last())
    }

    pub fn resolve(&mut self, dest: Option<&Path>) -> io::Result<()> {
        let Some(session) = self.previous.iter_mut().find(|s| !s.drafts.is_empty()) else {
            return Ok(());
        };
        let draft = session.drafts.last().unwrap();
        if let Some(path) = dest {
            create_new(path, draft.text.as_bytes())?;
        }
        let draft = session.drafts.pop().unwrap();
        if let Err(e) = session.store() {
            session.drafts.push(draft);
            return Err(e);
        }
        Ok(())
    }
}

#[test]
fn crash_recovery_skips_live_windows_and_never_overwrites() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.py");
    fs::write(&path, "old").unwrap();
    let mut p = Project::open_single(&path).unwrap();
    p.files[0].text = "draft".into();
    let mut first = Recovery::open(dir.path(), 1).unwrap();
    first.tick(Some(&p), &eframe::egui::Context::default());
    assert!(Recovery::open(dir.path(), 1).unwrap().pending().is_none());
    drop(first);
    // A process started by a parallel test can inherit the lock for a moment.
    let start = Instant::now();
    let mut after = loop {
        let after = Recovery::open(dir.path(), 1).unwrap();
        if after.pending().is_some() || start.elapsed() > Duration::from_secs(5) { break after; }
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(after.pending().unwrap().text, "draft");
    assert!(after.resolve(Some(&path)).is_err());
    let copy = dir.path().join("restored.py");
    after.resolve(Some(&copy)).unwrap();
    assert_eq!(fs::read_to_string(path).unwrap(), "old");
    assert_eq!(fs::read_to_string(copy).unwrap(), "draft");
    assert!(after.pending().is_none());
}
