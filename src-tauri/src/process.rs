//! Runs the programs that do the heavy work (FFmpeg, yt-dlp) without a window.

use std::io::{BufRead, BufReader, Read};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::Duration;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};

const NO_WINDOW: u32 = 0x0800_0000;
const BELOW_NORMAL_PRIORITY: u32 = 0x0000_4000; // a game in front stays smooth

/// What went wrong: `text` is for the user, `detail` is the tool's own last words.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Problem {
    pub text: String,
    pub detail: String,
}

impl From<&str> for Problem {
    fn from(text: &str) -> Self {
        Problem { text: text.into(), detail: String::new() }
    }
}

/// The folder with ffmpeg.exe, ffprobe.exe, yt-dlp.exe and node.exe.
#[derive(Clone)]
pub struct Tools(pub PathBuf);

impl Tools {
    pub fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    pub fn command(&self, name: &str) -> Command {
        let mut command = Command::new(self.path(name));
        command.creation_flags(NO_WINDOW | BELOW_NORMAL_PRIORITY).stdin(Stdio::null());
        command
    }
}

/// Windows closes every program in this group when the group is dropped. yt-dlp starts
/// more programs, and all of them must stop when the user cancels or closes the app.
struct Group(HANDLE);

impl Group {
    fn around(child: &Child) -> Option<Group> {
        // SAFETY: plain Win32 calls. The handle is checked, and closed once, in `drop`.
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return None;
            }
            let group = Group(job);
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let size = std::mem::size_of_val(&limits) as u32;
            let set = SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size);
            let added = AssignProcessToJobObject(job, child.as_raw_handle() as HANDLE);
            (set != 0 && added != 0).then_some(group)
        }
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        // SAFETY: `Group` is the only owner of this handle.
        unsafe { CloseHandle(self.0) };
    }
}

pub const CANCELLED: &str = "Cancelled";

fn name_of(command: &Command) -> String {
    Path::new(command.get_program()).file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn start(command: &mut Command) -> Result<(Child, Option<Group>), Problem> {
    let child = command.stdout(Stdio::piped()).spawn().map_err(|error| Problem {
        text: format!("{} is missing or blocked. Close Armori Hub and open it again to get it back.", name_of(command)),
        detail: error.to_string(),
    })?;
    let group = Group::around(&child);
    Ok((child, group))
}

/// Runs `command` and gives what it prints in parts of `size` bytes. Stops it when `each` says false.
pub fn stream(mut command: Command, size: usize, mut each: impl FnMut(&[u8]) -> bool) -> Result<(), Problem> {
    let (mut child, _group) = start(command.stderr(Stdio::null()))?;
    let mut stdout = child.stdout.take().expect("stdout is piped");
    let mut part = Vec::with_capacity(size);
    while matches!(stdout.by_ref().take(size as u64).read_to_end(&mut part), Ok(count) if count > 0) {
        if !each(&part) {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(());
        }
        part.clear();
    }
    match child.wait() {
        Ok(status) if status.success() => Ok(()),
        _ => Err(format!("{} stopped with an error.", name_of(&command)).as_str().into()),
    }
}

/// Runs `command` to its end and gives every line it prints to `on_line`.
/// When it fails, `detail` holds the last lines of its error output.
pub fn run(mut command: Command, cancel: &AtomicBool, mut on_line: impl FnMut(&str)) -> Result<(), Problem> {
    let name = name_of(&command);
    let (mut child, mut group) = start(command.stderr(Stdio::piped()))?;

    let stderr = child.stderr.take().expect("stderr is piped");
    let errors = std::thread::spawn(move || {
        let mut last: Vec<String> = Vec::new();
        read_lines(stderr, |line| {
            if last.len() == 20 {
                last.remove(0);
            }
            last.push(line);
        });
        last.join("\n")
    });
    let stdout = child.stdout.take().expect("stdout is piped");
    let (send, lines) = channel();
    std::thread::spawn(move || read_lines(stdout, |line| drop(send.send(line))));

    loop {
        if cancel.load(Ordering::SeqCst) {
            drop(group.take());
            let _ = child.kill();
            let _ = child.wait();
            return Err(CANCELLED.into());
        }
        match lines.recv_timeout(Duration::from_millis(100)) {
            Ok(line) => on_line(&line),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    let status = child.wait().map_err(|error| Problem { text: format!("{name} stopped."), detail: error.to_string() })?;
    let detail = errors.join().unwrap_or_default();
    if status.success() {
        Ok(())
    } else {
        Err(Problem { text: format!("{name} stopped with an error."), detail })
    }
}

fn read_lines(from: impl Read, mut each: impl FnMut(String)) {
    let mut reader = BufReader::new(from);
    let mut line = Vec::new();
    while matches!(reader.read_until(b'\n', &mut line), Ok(count) if count > 0) {
        let text = String::from_utf8_lossy(&line).trim().to_string();
        if !text.is_empty() {
            each(text);
        }
        line.clear();
    }
}

#[cfg(test)]
pub fn test_tools() -> Tools {
    Tools(Path::new(env!("CARGO_MANIFEST_DIR")).join("bin"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::time::Instant;

    #[test]
    fn cancel_stops_the_tool_quickly() {
        let mut command = test_tools().command("ffmpeg.exe");
        command.args(["-v", "error", "-re", "-f", "lavfi", "-i", "sine=duration=60", "-f", "null", "-"]);
        let cancel = Arc::new(AtomicBool::new(false));
        let later = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(800));
            later.store(true, Ordering::SeqCst);
        });
        let start = Instant::now();
        assert_eq!(run(command, &cancel, |_| {}).unwrap_err().text, CANCELLED);
        assert!(start.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn errors_keep_the_words_of_the_tool() {
        let mut command = test_tools().command("ffmpeg.exe");
        command.args(["-v", "error", "-i", "no-such-file.mp4", "-f", "null", "-"]);
        let problem = run(command, &AtomicBool::new(false), |_| {}).unwrap_err();
        assert!(problem.detail.contains("no-such-file.mp4"), "{problem:?}");
    }
}
