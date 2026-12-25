//! Saves a video, or only its sound, from a link with yt-dlp.
//! No sign-ins and no cookies: it only gets what everybody can open.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;

use crate::output;
use crate::process::{run, Problem, Tools, CANCELLED};

pub const VIDEO_SIZES: &[&str] = &["2160", "1080", "720", "360"];
pub const SOUND_RATES: &[&str] = &["320", "192", "128"];

/// Checks a pasted link before anything goes online.
pub fn check_link(link: &str) -> Result<(), Problem> {
    let lower = link.to_ascii_lowercase();
    let site = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://"));
    let Some(site) = site.filter(|site| site.contains('.') && !site.contains(char::is_whitespace)) else {
        return Err("That is not a link. It should start with https://".into());
    };
    if site.contains("youtube.com/playlist") {
        return Err("That is a whole playlist. Paste the link of one video.".into());
    }
    Ok(())
}

/// What the progress line of yt-dlp said.
#[derive(Debug, PartialEq)]
pub struct Step {
    pub percent: Option<f64>,
    pub text: &'static str,
    pub title: String,
}

const MARK: &str = "HUB|";

fn read_step(line: &str) -> Option<Step> {
    let mut parts = line.strip_prefix(MARK)?.splitn(3, '|');
    let percent = parts.next()?.trim().trim_end_matches('%').parse().ok();
    // Good quality comes as two parts, first the picture and then the sound.
    let text = if parts.next()? == "none" { "Getting the sound" } else { "Downloading" };
    Some(Step { percent, text, title: parts.next()?.to_string() })
}

fn yt_dlp_args(format: &str, quality: &str, second_try: bool) -> Vec<String> {
    let mut args: Vec<String> = Vec::new();
    let mut add = |list: &[&str]| args.extend(list.iter().map(|arg| arg.to_string()));
    add(&["--ignore-config", "--no-playlist", "--playlist-items", "1", "--no-remote-components", "--windows-filenames"]);
    add(&["--encoding", "utf-8", "--no-colors", "--newline", "--progress-delta", "0.3"]);
    add(&["--progress-template", "download:HUB|%(progress._percent_str)s|%(info.vcodec)s|%(info.title)s"]);
    add(&["--socket-timeout", "20", "--retries", "3", "--fragment-retries", "3", "--concurrent-fragments", "4"]);
    add(&["--abort-on-unavailable-fragments", "--match-filter", "!is_live", "-o", "%(title).100s.%(ext)s"]);
    if second_try {
        // One ready-made file, and only formats that really open.
        add(&["--check-formats"]);
    }
    if format == "mp3" {
        add(&["-f", if second_try { "b/ba" } else { "ba/b" }, "-x", "--audio-format", "mp3"]);
        add(&["--audio-quality", &format!("{quality}K"), "--embed-metadata", "--embed-thumbnail", "--convert-thumbnails", "jpg"]);
    } else {
        // The biggest picture up to the chosen size. H.264 and AAC play on everything.
        add(&["-f", if second_try { "b/bv*+ba" } else { "bv*+ba/b" }]);
        add(&["-S", &format!("res:{quality},vcodec:h264,acodec:aac"), "--merge-output-format", "mp4", "--remux-video", "mp4"]);
    }
    args
}

fn command(tools: &Tools, link: &str, format: &str, quality: &str, second_try: bool, work: &Path) -> Command {
    let mut command = tools.command("yt-dlp.exe");
    command.current_dir(work).args(yt_dlp_args(format, quality, second_try));
    command.arg("--ffmpeg-location").arg(&tools.0);
    // YouTube needs a program that can run JavaScript.
    command.arg("--js-runtimes").arg(format!("node:{}", tools.path("node.exe").display()));
    command.args(["--", link]);
    command
}

/// Downloads `link` and returns the new file.
pub fn download(
    tools: &Tools,
    link: &str,
    format: &str,
    quality: &str,
    folder: &Path,
    cancel: &AtomicBool,
    mut on_step: impl FnMut(Step),
) -> Result<PathBuf, Problem> {
    check_link(link)?;
    let sizes = if format == "mp3" { SOUND_RATES } else { VIDEO_SIZES };
    if !matches!(format, "mp3" | "mp4") || !sizes.contains(&quality) {
        return Err("That quality does not exist.".into());
    }
    let mut problem = Problem::default();
    for second_try in [false, true] {
        let work = output::work_folder(folder)?;
        let mut last_percent = 0.0;
        let result = run(command(tools, link, format, quality, second_try, work.path()), cancel, |line| {
            if let Some(step) = read_step(line) {
                last_percent = step.percent.unwrap_or(last_percent);
                on_step(step);
            } else if last_percent >= 100.0 && line.starts_with('[') && !line.starts_with("[download]") {
                on_step(Step { percent: None, text: "Finishing up", title: String::new() });
            }
        });
        match result {
            Ok(()) => {
                let made = finished_file(work.path(), format)
                    .ok_or("Nothing to save there. A live stream only works after it ends.")?;
                let name = made.file_stem().unwrap_or_default().to_string_lossy().trim().to_string();
                return output::deliver(&made, folder, &name);
            }
            Err(error) if error.text == CANCELLED => return Err(error),
            Err(error) => {
                let (text, is_final) = explain(&error.detail);
                problem = Problem { text: text.into(), detail: error.detail };
                if is_final {
                    break;
                }
            }
        }
    }
    Err(problem)
}

fn finished_file(work: &Path, format: &str) -> Option<PathBuf> {
    let files = fs::read_dir(work).ok()?.flatten().map(|entry| entry.path());
    files.filter(|path| path.extension().is_some_and(|ext| ext == format)).find(|path| path.is_file())
}

pub const OUTDATED: &str = "This did not work. Sites change a lot, so update the downloader and try again.";

/// Plain words for yt-dlp's error, and whether a second try is pointless.
fn explain(detail: &str) -> (&'static str, bool) {
    let lower = detail.to_lowercase();
    let known: &[(&[&str], &str)] = &[
        (&["private video", "video is private", "is private"], "This video is private."),
        (&["drm"], "This video is copy-protected, so it can't be saved."),
        (&["http error 429", "too many requests", "not a bot"], "The site is blocking downloads right now. Wait a while and try again."),
        (&["confirm your age", "age-restricted", "sign in", "log in", "login required", "logged-in", "--cookies"], "You have to sign in to watch this, so it can't be saved here."),
        (&["not available in your country", "in your country"], "This video is not available in your country."),
        (&["copyright", "removed by", "has been removed", "video unavailable", "video is unavailable", "http error 404", "does not exist"], "This video is gone, or it never was public."),
        (&["no video could be found", "no video in this", "there's no video", "there is no video"], "There is no video in that post."),
        (&["unsupported url"], "This site is not supported."),
        (&["getaddrinfo", "failed to resolve", "name resolution"], "Can't reach that site. Check the link and your internet."),
        (&["no space left", "disk full"], "The disk is full."),
        (&["permission denied", "access is denied"], "Can't save to that folder. Pick another one on the left."),
    ];
    match known.iter().find(|(signs, _)| signs.iter().any(|sign| lower.contains(sign))) {
        Some((_, text)) => (text, true),
        None => (OUTDATED, false),
    }
}

/// Lets yt-dlp replace itself with its newest official version. Returns that version.
pub fn update(tools: &Tools) -> Result<String, Problem> {
    let never = AtomicBool::new(false);
    let mut command = tools.command("yt-dlp.exe");
    command.args(["--ignore-config", "-U"]);
    run(command, &never, |_| {}).map_err(|problem| Problem {
        text: "The update did not work. Check your internet and try again.".into(),
        detail: problem.detail,
    })?;
    version(tools)
}

pub fn version(tools: &Tools) -> Result<String, Problem> {
    let mut command = tools.command("yt-dlp.exe");
    command.args(["--ignore-config", "--version"]);
    let mut version = String::new();
    run(command, &AtomicBool::new(false), |line| version = line.into())?;
    Ok(version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links() {
        for good in ["https://youtu.be/abc", "http://x.com/a/status/1", "HTTPS://www.twitch.tv/videos/1"] {
            assert!(check_link(good).is_ok(), "{good}");
        }
        for bad in ["", "hello", "file:///C:/secret.txt", "--exec calc", "https://nodots", "https://a.com --exec calc"] {
            assert!(check_link(bad).is_err(), "{bad}");
        }
        assert!(check_link("https://www.youtube.com/playlist?list=PL1").unwrap_err().text.contains("playlist"));
        assert!(check_link("https://www.youtube.com/watch?v=a&list=PL1").is_ok());
    }

    #[test]
    fn progress_lines() {
        let step = read_step("HUB|  45.3%|avc1.64|Me | You: live").unwrap();
        assert_eq!(step, Step { percent: Some(45.3), text: "Downloading", title: "Me | You: live".into() });
        assert_eq!(read_step("HUB|100%|none|A").unwrap().text, "Getting the sound");
        assert_eq!(read_step("HUB|N/A|NA|A").unwrap().percent, None);
        assert!(read_step("[Merger] Merging formats").is_none());
    }

    #[test]
    fn errors_in_plain_words() {
        assert_eq!(explain("ERROR: [youtube] x: Private video. Sign in if you've been granted access"), ("This video is private.", true));
        assert_eq!(explain("ERROR: [youtube] AAA: This video is unavailable").0, "This video is gone, or it never was public.");
        assert_eq!(explain("ERROR: Unsupported URL: https://example.com").1, true);
        assert_eq!(explain("ERROR: unable to extract player version"), (OUTDATED, false));
    }

    #[test]
    fn sizes_go_to_yt_dlp() {
        assert!(yt_dlp_args("mp4", "720", false).contains(&"res:720,vcodec:h264,acodec:aac".to_string()));
        assert!(yt_dlp_args("mp3", "192", false).contains(&"192K".to_string()));
        let folder = tempfile::tempdir().unwrap();
        let tools = crate::process::test_tools();
        let wrong = download(&tools, "https://a.com/v", "mp4", "9999", folder.path(), &AtomicBool::new(false), |_| {});
        assert!(wrong.is_err());
    }
}
