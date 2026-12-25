//! Armori Hub: the window, and the commands its page can call.

mod convert;
mod download;
mod jobs;
mod output;
mod process;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use convert::{kind_of, Kind, Quality};
use jobs::{lock, Jobs, Work};
use process::{Problem, Tools};

type Hub<'a> = State<'a, Arc<Jobs>>;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    folder: Option<PathBuf>,
}

/// Where the settings are. Tests use their own folder.
fn settings_file(app: &AppHandle) -> Result<PathBuf, String> {
    let folder = match std::env::var_os("ARMORI_HUB_DATA_DIR") {
        Some(folder) => PathBuf::from(folder),
        None => app.path().app_config_dir().map_err(|error| error.to_string())?,
    };
    Ok(folder.join("settings.json"))
}

fn load_settings(path: &Path) -> Settings {
    fs::read(path).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default()
}

fn save_settings(path: &Path, settings: &Settings) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let new = path.with_extension("new");
    fs::write(&new, serde_json::to_vec_pretty(settings)?)?;
    fs::rename(new, path)
}

/// What the page needs when it opens.
#[tauri::command]
fn load_state(jobs: Hub) -> Value {
    json!({
        "folder": lock(&jobs.folder).as_path(),
        "jobs": jobs.all(),
        "formats": { "video": convert::VIDEO_OUT, "audio": convert::AUDIO_OUT, "picture": convert::PICTURE_OUT },
    })
}

#[derive(Serialize)]
struct PickedFile {
    path: PathBuf,
    name: String,
    kind: Option<Kind>,
}

/// Looks at dropped files. A dropped folder counts as the files right inside it.
#[tauri::command(async)]
fn check_files(paths: Vec<PathBuf>) -> Vec<PickedFile> {
    let mut files = Vec::new();
    for path in paths {
        if path.is_dir() {
            let inside = fs::read_dir(&path).into_iter().flatten().flatten().map(|entry| entry.path());
            files.extend(inside.filter(|path| path.is_file() && kind_of(path).is_some()));
        } else {
            files.push(path);
        }
    }
    let describe = |path: PathBuf| PickedFile {
        name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        kind: kind_of(&path),
        path,
    };
    files.into_iter().map(describe).collect()
}

#[tauri::command(async)]
fn pick_files(app: AppHandle) -> Vec<PickedFile> {
    let picked = app.dialog().file().set_title("Pick files to convert").blocking_pick_files();
    check_files(picked.into_iter().flatten().filter_map(|file| file.into_path().ok()).collect())
}

/// Lets the user choose where new files go. Gives back the folder in use after that.
#[tauri::command(async)]
fn pick_folder(app: AppHandle, jobs: Hub) -> Result<PathBuf, String> {
    let picked = app.dialog().file().set_title("Save new files here").blocking_pick_folder();
    if let Some(folder) = picked.and_then(|folder| folder.into_path().ok()) {
        let settings = Settings { folder: Some(folder.clone()) };
        save_settings(&settings_file(&app)?, &settings).map_err(|error| error.to_string())?;
        *lock(&jobs.folder) = folder;
    }
    Ok(lock(&jobs.folder).clone())
}

#[tauri::command(async)]
fn open_folder(jobs: Hub) -> Result<(), String> {
    let folder = lock(&jobs.folder).clone();
    fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    explorer(&folder, false)
}

#[tauri::command(async)]
fn show_job_file(jobs: Hub, id: u32) -> Result<(), String> {
    let file = jobs.file(id).filter(|file| file.exists()).ok_or("That file was moved or deleted.")?;
    explorer(&file, true)
}

/// Opens a folder in File Explorer, or the folder of a file with that file selected.
fn explorer(path: &Path, select: bool) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let mut command = std::process::Command::new("explorer.exe");
    // Explorer wants the quotes around the path only, not around "/select,".
    command.raw_arg(format!("{}\"{}\"", if select { "/select," } else { "" }, path.display()));
    command.spawn().map(drop).map_err(|error| error.to_string())
}

#[tauri::command(async)]
fn start_convert(jobs: Hub, paths: Vec<PathBuf>, format: String, quality: Quality) {
    for path in paths {
        jobs.add(Work::Convert { path, format: format.clone(), quality });
    }
}

#[tauri::command(async)]
fn start_download(jobs: Hub, links: Vec<String>, format: String, quality: String) -> Result<(), String> {
    for link in &links {
        download::check_link(link).map_err(plain)?;
    }
    for link in links {
        jobs.add(Work::Download { link, format: format.clone(), quality: quality.clone() });
    }
    Ok(())
}

#[tauri::command(async)]
fn cancel_job(jobs: Hub, id: u32) {
    jobs.cancel(id);
}

#[tauri::command(async)]
fn retry_job(jobs: Hub, id: u32) {
    jobs.retry(id);
}

#[tauri::command(async)]
fn update_downloader(tools: State<Tools>) -> Result<String, String> {
    download::update(&tools).map_err(plain)
}

fn plain(problem: Problem) -> String {
    problem.text
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    // Windows gives this path with \\?\ in front, and yt-dlp does not understand that.
    let resources = app.path().resource_dir()?.join("bin");
    let bin = resources.to_string_lossy().trim_start_matches(r"\\?\").to_string();
    let tools = Tools(PathBuf::from(bin));
    let folder = match load_settings(&settings_file(&handle)?).folder {
        Some(folder) => folder,
        None => app.path().download_dir()?.join("Armori Hub"),
    };
    output::clean_up(&folder);
    let tell = Box::new(move |update: &jobs::Update| drop(handle.emit("job", update)));
    app.manage(Jobs::start(tools.clone(), folder, tell));
    app.manage(tools);
    Ok(())
}

/// Asks before closing while something is still being made.
fn on_window_event(window: &tauri::Window, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else { return };
    let jobs = window.state::<Arc<Jobs>>().inner().clone();
    if !jobs.busy() {
        return;
    }
    api.prevent_close();
    let app = window.app_handle().clone();
    let buttons = MessageDialogButtons::OkCancelCustom("Stop and close".into(), "Keep going".into());
    let dialog = app.dialog().message("I'm still working on your files. Close anyway?");
    dialog.title("Armori Hub").kind(MessageDialogKind::Warning).buttons(buttons).parent(window).show(move |close| {
        if close {
            jobs.cancel_all();
            // Gives the tools a moment to stop, so no work folder stays behind.
            std::thread::sleep(std::time::Duration::from_millis(600));
            app.exit(0);
        }
    });
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(setup)
        .on_window_event(on_window_event)
        .invoke_handler(tauri::generate_handler![
            load_state,
            pick_files,
            check_files,
            pick_folder,
            open_folder,
            start_convert,
            start_download,
            cancel_job,
            retry_job,
            show_job_file,
            update_downloader,
        ])
        .run(tauri::generate_context!())
        .expect("Armori Hub could not start");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_a_restart_and_a_broken_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("new").join("settings.json");
        assert!(load_settings(&path).folder.is_none());
        save_settings(&path, &Settings { folder: Some("D:\\Videos".into()) }).unwrap();
        assert_eq!(load_settings(&path).folder, Some("D:\\Videos".into()));
        fs::write(&path, "{ broken").unwrap();
        assert!(load_settings(&path).folder.is_none());
    }

    #[test]
    fn dropped_folders_are_opened() {
        let folder = tempfile::tempdir().unwrap();
        for name in ["a.HEIC", "b.txt", "c.mp4"] {
            fs::write(folder.path().join(name), "").unwrap();
        }
        let files = check_files(vec![folder.path().into(), folder.path().join("b.txt")]);
        let mut kinds: Vec<_> = files.iter().map(|file| (file.name.as_str(), file.kind)).collect();
        kinds.sort_by_key(|(name, _)| *name);
        assert_eq!(kinds, [("a.HEIC", Some(Kind::Picture)), ("b.txt", None), ("c.mp4", Some(Kind::Video))]);
    }
}
