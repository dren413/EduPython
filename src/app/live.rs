//! One check at a time. A new edit replaces the queued snapshot, and
//! results belong only to the tab, interpreter and text that requested them.
use crate::python::{CheckResult, PythonExec, compile_source};
use eframe::egui::{Context, Id};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct LiveCheck {
    target: Option<(Id, PythonExec, String)>,
    revision: u64,
    due: Option<Instant>,
    running: Option<(u64, Receiver<Result<CheckResult, String>>)>,
    pub result: CheckResult,
    pub unavailable: bool,
    pub saved: bool,
}

impl LiveCheck {
    pub fn invalidate(&mut self) {
        self.target = None;
        self.revision += 1;
        self.result = CheckResult::default();
        self.unavailable = false;
        self.due = None;
        self.saved = false;
    }

    fn poll(&mut self) {
        let Some((revision, rx)) = &self.running else { return };
        let result = match rx.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(String::new()),
            Ok(result) => result,
        };
        if *revision == self.revision {
            self.unavailable = result.is_err();
            self.result = result.unwrap_or_default();
        }
        self.running = None;
    }

    pub fn update(&mut self, ctx: &Context, id: Id, text: &str, exec: Option<&PythonExec>) {
        let Some(exec) = exec.filter(|_| !text.is_empty()) else {
            if self.target.is_some() {
                self.invalidate();
            }
            self.poll();
            return;
        };
        let now = Instant::now();
        let saved = std::mem::take(&mut self.saved);
        if !self
            .target
            .as_ref()
            .is_some_and(|(key, python, code)| *key == id && python == exec && code == text)
        {
            self.invalidate();
            self.target = Some((id, exec.clone(), text.to_owned()));
            self.due = Some(now + Duration::from_secs(1));
        }
        self.poll();
        if saved {
            self.due = Some(now);
        }
        let Some(due) = self.due else { return };
        if due > now {
            ctx.request_repaint_after(due - now);
            return;
        }
        if self.running.is_some() {
            return;
        }
        self.due = None;
        let (tx, rx) = mpsc::channel();
        let (exec, code, ctx) = (exec.clone(), text.to_owned(), ctx.clone());
        self.running = Some((self.revision, rx));
        if std::thread::Builder::new()
            .name("syntax".into())
            .spawn(move || {
                let _ = tx.send(compile_source(&exec, &code, true));
                ctx.request_repaint();
            })
            .is_err()
        {
            self.running = None;
            self.unavailable = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::SchoolConfig, python};

    #[test]
    fn only_latest_result_is_used() {
        let ctx = Context::default();
        let exec = PythonExec {
            command: "unused".into(),
            pre_args: vec![],
            extra_path: vec![],
            isolated: false,
        };
        let mut live = LiveCheck::default();
        let id = Id::unique("first");
        live.update(&ctx, id, "if x", Some(&exec));
        let due = live.due;
        assert!(due.is_some() && live.running.is_none());
        live.update(&ctx, id, "if x", Some(&exec));
        assert_eq!(live.due, due);
        let (tx, rx) = mpsc::channel();
        live.running = Some((live.revision, rx));
        tx.send(Ok(CheckResult {
            error: Some(python::SyntaxIssue {
                line: 1,
                column: 5,
                message: "old".into(),
            }),
            warnings: vec![],
        }))
        .unwrap();
        live.update(&ctx, id, "if x: pass", Some(&exec));
        assert!(live.result.error.is_none());
        let rev = live.revision;
        live.update(&ctx, Id::unique("second"), "if x: pass", Some(&exec));
        assert_ne!(live.revision, rev);
        live.update(&ctx, id, "if x", None);
        assert!(live.due.is_none() && live.result.error.is_none());
    }

    #[test]
    fn save_checks_without_executing_and_clears_after_fix() {
        let info = python::detect(&SchoolConfig::default(), None);
        if info.source == python::Source::NotFound {
            return;
        }
        let ctx = Context::default();
        let mut live = LiveCheck::default();
        let id = Id::unique("sample");
        let mut save = |text: &str| {
            live.saved = true;
            live.update(&ctx, id, text, Some(&info.exec));
            assert!(live.running.is_some() && live.due.is_none());
            let start = Instant::now();
            while live.running.is_some() {
                assert!(start.elapsed() < Duration::from_secs(10));
                std::thread::sleep(Duration::from_millis(10));
                live.poll();
            }
            assert!(!live.unavailable);
            live.result.error.as_ref().map(|issue| (issue.line, issue.column))
        };
        assert_eq!(save("âge = 18\nif âge > 10\n    pass"), Some((2, 12)));
        assert_eq!(save("âge = 18\nif âge > 10:\n    raise RuntimeError()"), None);
        assert_eq!(save("return 1").unwrap().0, 1);
        assert_eq!(save("if True:\npass").unwrap().0, 2);
    }
}
