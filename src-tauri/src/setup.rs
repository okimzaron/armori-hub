//! Gets FFmpeg, Node and yt-dlp from their official pages the first time the app opens.
//! They are far bigger than the app itself, so the installer does not carry them.

use std::fs::{self, File};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::jobs::lock;
use crate::process::{Problem, Tools, CANCELLED};

/// One download. Its size and hash are fixed here, so a changed file is never used.
struct Package {
    /// Also the name of the file that marks it as finished. A new version needs a new name.
    name: &'static str,
    url: String,
    size: u64,
    sha256: String,
    /// The folder inside the zip that holds `files`. None: the download is the file itself.
    zip_folder: Option<&'static str>,
    files: &'static [&'static str],
}

fn packages() -> Vec<Package> {
    vec![
        Package {
            name: "ffmpeg-9.1",
            url: "https://github.com/GyanD/codexffmpeg/releases/download/9.1/ffmpeg-9.1-full_build-shared.zip".into(),
            size: 104_990_867,
            sha256: "d010a19b78d5eae62dca8d4c7f195acd56dae8ed6fb85f72821edd9437da2898".into(),
            zip_folder: Some("ffmpeg-9.1-full_build-shared/bin/"),
            files: &[
                "ffmpeg.exe",
                "ffprobe.exe",
                "avcodec-63.dll",
                "avdevice-63.dll",
                "avfilter-12.dll",
                "avformat-63.dll",
                "avutil-61.dll",
                "swresample-7.dll",
                "swscale-10.dll",
            ],
        },
        Package {
            name: "node-24.20.0",
            url: "https://nodejs.org/dist/v24.20.0/node-v24.20.0-win-x64.zip".into(),
            size: 37_539_751,
            sha256: "6cac9ffbca8f6a47091e4b5c772e0606049c3871cb67d900c0cedde630e545ba".into(),
            zip_folder: Some("node-v24.20.0-win-x64/"),
            files: &["node.exe"],
        },
        // No version in the name: yt-dlp updates itself later, and that must not be undone.
        Package {
            name: "yt-dlp",
            url: "https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp.exe".into(),
            size: 23_676_803,
            sha256: "4ecf269cf8d492df9a1e5c8b52658a2b531bb18cb7739045229707fa3d8c76b6".into(),
            zip_folder: None,
            files: &["yt-dlp.exe"],
        },
    ]
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Working,
    Ready,
    Failed,
}

/// How far it is, as the page shows it.
#[derive(Clone, PartialEq, Debug, Serialize)]
pub struct Progress {
    pub state: State,
    pub text: String,
    pub percent: u64,
}

type Tell = Box<dyn Fn(&Progress) + Send + Sync>;

pub struct Setup {
    folder: PathBuf,
    packages: Vec<Package>,
    progress: Mutex<Progress>,
    tell: Tell,
}

/// A connection that gives nothing for this long is seen as broken.
const PATIENCE: Duration = Duration::from_secs(30);
const NOT_READY: &str = "The converter and downloads are not set up yet. Press Try again at the top.";

impl Setup {
    pub fn start(tools: &Tools, tell: Tell) -> Arc<Setup> {
        Setup::start_with(tools, packages(), tell)
    }

    fn start_with(tools: &Tools, packages: Vec<Package>, tell: Tell) -> Arc<Setup> {
        let progress = Mutex::new(Progress { state: State::Failed, text: String::new(), percent: 0 });
        let setup = Arc::new(Setup { folder: tools.0.clone(), packages, progress, tell });
        setup.begin();
        setup
    }

    /// For tests that bring their own programs.
    #[cfg(test)]
    pub fn done() -> Arc<Setup> {
        Setup::start_with(&Tools(PathBuf::new()), Vec::new(), Box::new(|_| {}))
    }

    /// Starts, or tries again after a problem. Does nothing while it runs or when all is there.
    pub fn begin(self: &Arc<Self>) {
        let mut progress = lock(&self.progress);
        if progress.state != State::Failed {
            return;
        }
        let missing = self.packages.iter().any(|package| !package.is_ready(&self.folder));
        progress.state = if missing { State::Working } else { State::Ready };
        progress.text = if missing { "Getting the converter and downloads ready".into() } else { String::new() };
        progress.percent = 0;
        (self.tell)(&progress);
        if missing {
            let setup = self.clone();
            std::thread::spawn(move || setup.work());
        }
    }

    pub fn progress(&self) -> Progress {
        lock(&self.progress).clone()
    }

    /// Waits until the programs are there. Every job does this before it starts.
    pub fn wait(&self, cancel: &AtomicBool) -> Result<(), Problem> {
        loop {
            if cancel.load(Ordering::SeqCst) {
                return Err(CANCELLED.into());
            }
            match self.progress().state {
                State::Ready => return Ok(()),
                State::Failed => return Err(NOT_READY.into()),
                State::Working => std::thread::sleep(Duration::from_millis(100)),
            }
        }
    }

    fn change(&self, edit: impl FnOnce(&mut Progress)) {
        let mut progress = lock(&self.progress);
        let before = progress.clone();
        edit(&mut progress);
        if *progress != before {
            (self.tell)(&progress);
        }
    }

    fn work(&self) {
        let missing: Vec<_> = self.packages.iter().filter(|package| !package.is_ready(&self.folder)).collect();
        let total: u64 = missing.iter().map(|package| package.size).sum();
        let mut finished = 0;
        for package in missing {
            let on_bytes = |bytes: u64| {
                // 100 is for when everything is unpacked too.
                self.change(|progress| progress.percent = ((finished + bytes) * 100 / total).min(99));
            };
            // A lost connection is often back a moment later.
            let result = package.get(&self.folder, on_bytes).or_else(|_| {
                std::thread::sleep(Duration::from_secs(2));
                package.get(&self.folder, on_bytes)
            });
            if let Err(text) = result {
                return self.change(|progress| {
                    progress.state = State::Failed;
                    progress.text = text;
                });
            }
            finished += package.size;
        }
        self.change(|progress| *progress = Progress { state: State::Ready, text: String::new(), percent: 100 });
    }
}

impl Package {
    fn marker(&self, folder: &Path) -> PathBuf {
        folder.join(format!("{}.ok", self.name))
    }

    fn is_ready(&self, folder: &Path) -> bool {
        self.marker(folder).exists() && self.files.iter().all(|file| folder.join(file).exists())
    }

    /// Downloads into a side folder, checks, unpacks, and only then moves the files in place.
    fn get(&self, folder: &Path, on_bytes: impl Fn(u64)) -> Result<(), String> {
        let side = folder.join(".new");
        let _ = fs::remove_dir_all(&side);
        fs::create_dir_all(&side).map_err(disk_problem)?;
        let result = self.download(&side.join("download"), on_bytes).and_then(|()| {
            self.unpack(&side).map_err(disk_problem)?;
            self.move_in(&side, folder).map_err(disk_problem)
        });
        let _ = fs::remove_dir_all(&side);
        result
    }

    fn download(&self, to: &Path, on_bytes: impl Fn(u64)) -> Result<(), String> {
        let offline = |_| "Could not download the tools. Check your internet and try again.".to_string();
        // For reading, this timeout counts from the last bytes, not from the start.
        let client = reqwest::blocking::Client::builder().timeout(PATIENCE).build().map_err(offline)?;
        let reply = client.get(&self.url).send().and_then(|reply| reply.error_for_status());
        let mut reply = reply.map_err(offline)?;
        let mut file = File::create(to).map_err(disk_problem)?;
        let mut hash = Sha256::new();
        let mut done = 0;
        let mut buffer = vec![0; 256 * 1024];
        loop {
            let count = reply.read(&mut buffer).map_err(|_| "The connection was lost. Try again.".to_string())?;
            if count == 0 {
                break;
            }
            file.write_all(&buffer[..count]).map_err(disk_problem)?;
            hash.update(&buffer[..count]);
            done += count as u64;
            if done > self.size {
                break; // not the right file, so the hash will not match either
            }
            on_bytes(done);
        }
        if format!("{:x}", hash.finalize()) == self.sha256 {
            Ok(())
        } else {
            Err("The download came out broken, so I threw it away. Try again.".into())
        }
    }

    fn unpack(&self, side: &Path) -> std::io::Result<()> {
        let download = side.join("download");
        let Some(inside) = self.zip_folder else {
            return fs::rename(download, side.join(self.files[0]));
        };
        let mut zip = zip::ZipArchive::new(File::open(&download)?)?;
        for name in self.files {
            let mut packed = zip.by_name(&format!("{inside}{name}"))?;
            std::io::copy(&mut packed, &mut File::create(side.join(name))?)?;
        }
        Ok(())
    }

    fn move_in(&self, side: &Path, folder: &Path) -> std::io::Result<()> {
        for name in self.files {
            fs::rename(side.join(name), folder.join(name))?;
        }
        fs::write(self.marker(folder), "")
    }
}

fn disk_problem(error: std::io::Error) -> String {
    match error.kind() {
        ErrorKind::StorageFull => "Your disk is full. The tools need about 500 MB. Make some room and try again.".into(),
        _ => format!("Could not save the tools. Your antivirus may be in the way. ({error})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::time::Instant;

    /// A tiny web server that gives these answers in order, then stops.
    fn serve(answers: Vec<Vec<u8>>) -> String {
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/file", server.local_addr().unwrap());
        std::thread::spawn(move || {
            for answer in answers {
                let (mut line, _) = server.accept().unwrap();
                let _ = line.read(&mut [0; 2048]);
                let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", answer.len());
                let _ = line.write_all(head.as_bytes()).and_then(|()| line.write_all(&answer));
            }
        });
        address
    }

    fn sha(data: &[u8]) -> String {
        format!("{:x}", Sha256::digest(data))
    }

    fn make_zip() -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, text) in [("tool/bin/a.exe", "one"), ("tool/bin/b.dll", "two"), ("tool/readme.txt", "no")] {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    fn package(url: String, data: &[u8]) -> Package {
        let files = &["a.exe", "b.dll"];
        Package { name: "tool-1", url, size: data.len() as u64, sha256: sha(data), zip_folder: Some("tool/bin/"), files }
    }

    fn finish(setup: &Setup) -> Progress {
        let start = Instant::now();
        while setup.progress().state == State::Working {
            assert!(start.elapsed() < Duration::from_secs(20));
            std::thread::sleep(Duration::from_millis(20));
        }
        setup.progress()
    }

    /// Not a real test. It fills `src-tauri\bin` with the same programs the app gets, for all other tests.
    #[test]
    #[ignore]
    fn get_the_tools() {
        let setup = Setup::start(&crate::process::test_tools(), Box::new(|_| {}));
        while setup.progress().state == State::Working {
            std::thread::sleep(Duration::from_millis(200));
        }
        assert_eq!(setup.progress().state, State::Ready, "{:?}", setup.progress());
    }

    #[test]
    fn a_broken_download_is_tried_again_and_the_right_one_is_unpacked() {
        let folder = tempfile::tempdir().unwrap();
        let tools = Tools(folder.path().join("tools"));
        let data = make_zip();
        let url = serve(vec![b"something else".to_vec(), data.clone()]);
        let setup = Setup::start_with(&tools, vec![package(url, &data)], Box::new(|_| {}));
        assert!(setup.wait(&AtomicBool::new(true)).is_err(), "cancel does not wait for the download");
        assert!(setup.wait(&AtomicBool::new(false)).is_ok());
        assert_eq!(fs::read(tools.path("a.exe")).unwrap(), b"one");
        let mut names: Vec<_> = fs::read_dir(&tools.0).unwrap().map(|entry| entry.unwrap().file_name()).collect();
        names.sort();
        assert_eq!(names, ["a.exe", "b.dll", "tool-1.ok"]);

        // The next start finds everything and downloads nothing: the server is gone.
        let again = Setup::start_with(&tools, vec![package("http://127.0.0.1:9/".into(), &data)], Box::new(|_| {}));
        assert_eq!(again.progress().state, State::Ready);
        // A file that disappeared is noticed.
        fs::remove_file(tools.path("b.dll")).unwrap();
        assert!(!package(String::new(), &data).is_ready(&tools.0));
    }

    #[test]
    fn a_wrong_file_is_never_used_and_try_again_works() {
        let folder = tempfile::tempdir().unwrap();
        let tools = Tools(folder.path().join("tools"));
        let data = make_zip();
        let url = serve(vec![b"bad".to_vec(), vec![7; data.len() * 3], data.clone()]);
        let setup = Setup::start_with(&tools, vec![package(url, &data)], Box::new(|_| {}));
        let failed = finish(&setup);
        assert_eq!(failed.state, State::Failed);
        assert!(failed.text.contains("broken"), "{failed:?}");
        assert_eq!(fs::read_dir(&tools.0).unwrap().count(), 0);
        assert_eq!(setup.wait(&AtomicBool::new(false)).unwrap_err().text, NOT_READY);
        setup.begin();
        assert_eq!(finish(&setup).state, State::Ready);
    }
}
