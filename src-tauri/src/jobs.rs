//! The list of things to do. Jobs wait in a line and run in the background, and the
//! page hears about every change through the "job" event.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};

use serde::Serialize;

use crate::convert::{convert, Quality};
use crate::download::{download, OUTDATED};
use crate::process::{Problem, Tools, CANCELLED};
use crate::setup::Setup;

#[derive(Clone)]
pub enum Work {
    Convert { path: PathBuf, format: String, quality: Quality },
    Download { link: String, format: String, quality: String },
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Waiting,
    Working,
    Done,
    Failed,
    Cancelled,
}

/// One job as the page shows it.
#[derive(Clone, Debug, Serialize)]
pub struct Update {
    pub id: u32,
    /// The page of the hub it belongs to: "convert" or "download".
    pub tool: &'static str,
    pub state: State,
    pub name: String,
    pub format: String,
    pub text: String,
    /// The tool's own error, for whoever wants to know more.
    pub detail: String,
    pub percent: Option<f64>,
    /// A newer downloader may fix this one.
    pub outdated: bool,
}

struct Job {
    work: Work,
    cancel: Arc<AtomicBool>,
    update: Update,
    file: Option<PathBuf>,
}

type Tell = Box<dyn Fn(&Update) + Send + Sync>;

pub struct Jobs {
    jobs: Mutex<HashMap<u32, Job>>,
    next_id: AtomicU32,
    converts: Sender<u32>,
    downloads: Sender<u32>,
    tools: Tools,
    setup: Arc<Setup>,
    pub folder: Mutex<PathBuf>,
    tell: Tell,
}

/// How many jobs of one kind run together. FFmpeg already uses the whole processor.
const AT_ONCE: usize = 2;

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Jobs {
    pub fn start(tools: Tools, setup: Arc<Setup>, folder: PathBuf, tell: Tell) -> Arc<Jobs> {
        let (converts, convert_line) = channel();
        let (downloads, download_line) = channel();
        let jobs = Arc::new(Jobs {
            jobs: Mutex::default(),
            next_id: AtomicU32::new(1),
            converts,
            downloads,
            tools,
            setup,
            folder: Mutex::new(folder),
            tell,
        });
        for line in [convert_line, download_line] {
            let line = Arc::new(Mutex::new(line));
            for _ in 0..AT_ONCE {
                let (jobs, line) = (jobs.clone(), line.clone());
                std::thread::spawn(move || jobs.work_through(&line));
            }
        }
        jobs
    }

    pub fn add(&self, work: Work) {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let (tool, name, format) = match &work {
            Work::Convert { path, format, .. } => {
                ("convert", path.file_name().unwrap_or_default().to_string_lossy().into_owned(), format)
            }
            Work::Download { link, format, .. } => ("download", link.clone(), format),
        };
        let update = Update {
            id,
            tool,
            state: State::Waiting,
            name,
            format: format.clone(),
            text: String::new(),
            detail: String::new(),
            percent: None,
            outdated: false,
        };
        lock(&self.jobs).insert(id, Job { work, cancel: Arc::default(), update, file: None });
        self.queue(id);
    }

    pub fn retry(&self, id: u32) {
        let stopped = |job: &mut Job| matches!(job.update.state, State::Failed | State::Cancelled);
        if lock(&self.jobs).get_mut(&id).is_some_and(stopped) {
            self.queue(id);
        }
    }

    fn queue(&self, id: u32) {
        let mut is_download = false;
        self.change(id, |job| {
            job.cancel = Arc::default();
            is_download = matches!(job.work, Work::Download { .. });
            set(&mut job.update, State::Waiting, "Waiting");
        });
        let line = if is_download { &self.downloads } else { &self.converts };
        let _ = line.send(id);
    }

    pub fn cancel(&self, id: u32) {
        self.change(id, |job| {
            job.cancel.store(true, Ordering::SeqCst);
            if job.update.state == State::Waiting {
                set(&mut job.update, State::Cancelled, CANCELLED);
            }
        });
    }

    pub fn file(&self, id: u32) -> Option<PathBuf> {
        lock(&self.jobs).get(&id)?.file.clone()
    }

    pub fn all(&self) -> Vec<Update> {
        let mut list: Vec<_> = lock(&self.jobs).values().map(|job| job.update.clone()).collect();
        list.sort_by_key(|update| update.id);
        list
    }

    pub fn busy(&self) -> bool {
        lock(&self.jobs).values().any(|job| matches!(job.update.state, State::Waiting | State::Working))
    }

    /// Stops everything. Used when the app closes.
    pub fn cancel_all(&self) {
        for job in lock(&self.jobs).values() {
            job.cancel.store(true, Ordering::SeqCst);
        }
    }

    /// Changes one job and tells the page. The page is told while the list is locked,
    /// so two changes can never arrive in the wrong order.
    fn change(&self, id: u32, edit: impl FnOnce(&mut Job)) {
        if let Some(job) = lock(&self.jobs).get_mut(&id) {
            edit(job);
            (self.tell)(&job.update);
        }
    }

    fn work_through(&self, line: &Mutex<Receiver<u32>>) {
        loop {
            let Ok(id) = lock(line).recv() else { return };
            let mut order = None;
            self.change(id, |job| {
                // A job that was cancelled while it waited is still in the line.
                if job.update.state == State::Waiting {
                    set(&mut job.update, State::Working, "Starting");
                    order = Some((job.work.clone(), job.cancel.clone()));
                }
            });
            let Some((work, cancel)) = order else { continue };
            let result = self.carry_out(id, work, &cancel);
            self.change(id, |job| match result {
                Ok(file) => {
                    job.update.name = file.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    job.file = Some(file);
                    set(&mut job.update, State::Done, "Done");
                }
                Err(problem) if problem.text == CANCELLED => set(&mut job.update, State::Cancelled, CANCELLED),
                Err(problem) => {
                    set(&mut job.update, State::Failed, &problem.text);
                    job.update.outdated = problem.text == OUTDATED;
                    job.update.detail = problem.detail;
                }
            });
        }
    }

    fn carry_out(&self, id: u32, work: Work, cancel: &AtomicBool) -> Result<PathBuf, Problem> {
        if self.setup.progress().state == crate::setup::State::Working {
            self.change(id, |job| job.update.text = "Waiting for the tools".into());
        }
        self.setup.wait(cancel)?;
        let folder = lock(&self.folder).clone();
        match work {
            Work::Convert { path, format, quality } => {
                convert(&self.tools, &path, &format, quality, &folder, cancel, |percent| {
                    self.change(id, |job| {
                        job.update.text = "Converting".into();
                        job.update.percent = Some(percent);
                    });
                })
            }
            Work::Download { link, format, quality } => {
                download(&self.tools, &link, &format, &quality, &folder, cancel, |step| {
                    self.change(id, |job| {
                        job.update.text = step.text.into();
                        job.update.percent = step.percent;
                        if !step.title.is_empty() {
                            job.update.name = step.title;
                        }
                    });
                })
            }
        }
    }
}

fn set(update: &mut Update, state: State, text: &str) {
    update.state = state;
    update.text = text.into();
    update.percent = None;
    update.detail.clear();
    update.outdated = false;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process::test_tools;
    use std::time::{Duration, Instant};

    fn start(folder: PathBuf, tell: Tell) -> Arc<Jobs> {
        Jobs::start(test_tools(), Setup::done(), folder, tell)
    }

    fn wait_for(jobs: &Jobs, id: u32, state: State) -> Update {
        let start = Instant::now();
        loop {
            let update = jobs.all().into_iter().find(|update| update.id == id).unwrap();
            if update.state == state {
                return update;
            }
            assert!(start.elapsed() < Duration::from_secs(20), "still {update:?}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn a_job_runs_fails_and_can_be_tried_again() {
        let folder = tempfile::tempdir().unwrap();
        let seen: Arc<Mutex<Vec<State>>> = Arc::default();
        let log = seen.clone();
        let tell: Tell = Box::new(move |update| lock(&log).push(update.state));
        let jobs = start(folder.path().join("out"), tell);
        let path = folder.path().join("a.ppm");
        jobs.add(Work::Convert { path: path.clone(), format: "png".into(), quality: Quality::Normal });
        assert!(wait_for(&jobs, 1, State::Failed).text.contains("gone"));
        std::fs::write(&path, "P3 2 1 255  255 0 0  0 0 255\n").unwrap();
        jobs.retry(1);
        assert_eq!(wait_for(&jobs, 1, State::Done).name, "a.png");
        assert!(jobs.file(1).unwrap().exists() && !jobs.busy());
        jobs.retry(1); // a finished job is not done twice
        assert!(!jobs.busy());
        use State::*;
        lock(&seen).dedup(); // `Working` comes again with every percent
        assert_eq!(*lock(&seen), [Waiting, Working, Failed, Waiting, Working, Done]);
    }

    #[test]
    fn a_waiting_job_can_be_cancelled() {
        let folder = tempfile::tempdir().unwrap();
        let jobs = start(folder.path().join("out"), Box::new(|_| {}));
        for number in 0..8 {
            let path = folder.path().join(format!("{number}.png"));
            jobs.add(Work::Convert { path, format: "jpg".into(), quality: Quality::Normal });
        }
        jobs.cancel(8);
        wait_for(&jobs, 7, State::Failed);
        wait_for(&jobs, 8, State::Cancelled);
    }
}
