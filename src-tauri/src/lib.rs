//! Armori Hub: the window, and the commands its page can call.

mod convert;
mod download;
mod effects;
mod hotkeys;
mod jobs;
mod keyboard;
mod keyboard_page;
mod keyboard_pretend;
mod mic;
mod mic_page;
mod output;
mod process;
mod setup;
mod sound;
mod throat;
mod tray;
mod updates;
mod voice;
mod voice_page;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

use convert::{kind_of, Kind, Quality};
use jobs::{lock, Jobs, Work};
use mic_page::Mic;
use process::{Problem, Tools};
use setup::Setup;
use voice_page::Changing;

type Hub<'a> = State<'a, Arc<Jobs>>;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    folder: Option<PathBuf>,
    mic: mic::MicSettings,
    voice: voice::VoiceSettings,
    /// The user was told once that the X only hides the window.
    knows_tray: bool,
}

/// Tests keep everything in their own folder.
fn test_folder() -> Option<PathBuf> {
    std::env::var_os("ARMORI_HUB_DATA_DIR").map(PathBuf::from)
}

fn settings_file(app: &AppHandle) -> Result<PathBuf, String> {
    let folder = match test_folder() {
        Some(folder) => folder,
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

/// Changes some settings, and saves them all. When that does not work, everything stays as it was.
/// Hotkeys are set on the main thread, so never call this from there: it would wait for itself.
fn change_settings(app: &AppHandle, edit: impl FnOnce(&mut Settings)) -> Result<(), String> {
    let state = app.state::<Mutex<Settings>>();
    let mut settings = lock(&state);
    let mut new = settings.clone();
    edit(&mut new);
    hotkeys::change(app, &settings, &new)?;
    if let Err(error) = save_settings(&settings_file(app)?, &new) {
        let _ = hotkeys::change(app, &new, &settings);
        return Err(format!("Could not save that setting. ({error})"));
    }
    *settings = new;
    Ok(())
}

/// What the page needs when it opens.
#[tauri::command(async)]
fn load_state(app: AppHandle, jobs: Hub, setup: State<Arc<Setup>>, settings: State<Mutex<Settings>>, off: State<hotkeys::Off>) -> Value {
    let settings = lock(&settings).clone();
    json!({
        "version": app.package_info().version.to_string(),
        "folder": lock(&jobs.folder).as_path(),
        "jobs": jobs.all(),
        "formats": { "video": convert::VIDEO_OUT, "audio": convert::AUDIO_OUT, "picture": convert::PICTURE_OUT },
        "setup": setup.progress(),
        "mic": settings.mic,
        "voice": settings.voice,
        "hotkeysOff": off.0,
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
fn pick_files(app: AppHandle, title: &str) -> Vec<PickedFile> {
    let picked = app.dialog().file().set_title(title).blocking_pick_files();
    check_files(picked.into_iter().flatten().filter_map(|file| file.into_path().ok()).collect())
}

/// Lets the user choose where new files go. Gives back the folder in use after that.
#[tauri::command(async)]
fn pick_folder(app: AppHandle, jobs: Hub) -> Result<PathBuf, String> {
    let picked = app.dialog().file().set_title("Save new files here").blocking_pick_folder();
    if let Some(folder) = picked.and_then(|folder| folder.into_path().ok()) {
        change_settings(&app, |settings| settings.folder = Some(folder.clone()))?;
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
fn update_downloader(tools: State<Tools>, setup: State<Arc<Setup>>) -> Result<String, String> {
    setup.wait(&AtomicBool::new(false)).map_err(plain)?;
    download::update(&tools).map_err(plain)
}

/// Tries again to get FFmpeg, Node and yt-dlp.
#[tauri::command]
fn retry_setup(setup: State<Arc<Setup>>) {
    setup.begin();
}

fn plain(problem: Problem) -> String {
    problem.text
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    let settings = load_settings(&settings_file(&handle)?);
    let folder = match &settings.folder {
        Some(folder) => folder.clone(),
        None => app.path().download_dir()?.join("Armori Hub"),
    };
    output::clean_up(&folder);
    let data = match test_folder() {
        Some(folder) => folder,
        None => app.path().app_local_data_dir()?,
    };
    let tools = Tools(data.join("tools"));

    let page = handle.clone();
    let setup = Setup::start(&tools, Box::new(move |progress| drop(page.emit("setup", progress))));
    let page = handle.clone();
    app.manage(Jobs::start(tools.clone(), setup.clone(), folder, Box::new(move |update| drop(page.emit("job", update)))));
    app.manage(setup);
    app.manage(tools);

    app.manage(Mic::default());
    app.manage(Changing::default());
    app.manage(keyboard_page::Desk::default());
    // Another app may have taken a hotkey in the meantime. Then the page says so.
    app.manage(hotkeys::start(&handle, &settings));
    app.manage(Mutex::new(settings));
    voice_page::follow_settings(&handle);
    updates::watch(handle);
    tray::add(app)?;
    Ok(())
}

/// Asks before closing while something is still being made, and when the mic is still muted.
/// False means the user wants to stay. Never call this on the main thread: the question would freeze the window.
fn may_close(app: &AppHandle) -> bool {
    static ASKING: AtomicBool = AtomicBool::new(false);
    if ASKING.swap(true, Ordering::SeqCst) {
        return false; // "Quit" was clicked again while the question is still open
    }
    let close = ask_before_closing(app);
    ASKING.store(false, Ordering::SeqCst);
    close
}

fn ask_before_closing(app: &AppHandle) -> bool {
    let ask = |text: &str, yes: &str, no: &str| {
        let Some(window) = app.get_webview_window("main") else { return true };
        tray::show_window(app); // or the question could be behind other windows
        let buttons = MessageDialogButtons::OkCancelCustom(yes.into(), no.into());
        let dialog = window.dialog().message(text).title("Armori Hub").kind(MessageDialogKind::Warning);
        dialog.buttons(buttons).parent(&window).blocking_show()
    };
    let jobs = app.state::<Arc<Jobs>>();
    if jobs.busy() {
        if !ask("I'm still working on your files. Close anyway?", "Stop and close", "Keep going") {
            return false;
        }
        jobs.cancel_all();
        // Gives the tools a moment to stop, so no work folder stays behind.
        std::thread::sleep(std::time::Duration::from_millis(600));
    }
    let muted = mic_page::still_muted(app);
    let text = "Your mic is still muted in Windows, so no app can hear you.";
    if !muted.is_empty() && ask(text, "Unmute and close", "Keep it muted") {
        for mic in muted {
            let _ = mic::set_muted(&mic, false);
        }
    }
    true
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| tray::show_window(app)))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(updates::Updates::default())
        .setup(setup)
        .on_window_event(tray::on_window_event)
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
            retry_setup,
            mic_page::mic_devices,
            mic_page::mic_state,
            mic_page::set_mic_volume,
            mic_page::set_mic_muted,
            mic_page::hear_myself,
            mic_page::save_mic_settings,
            voice_page::voice_now,
            voice_page::find_cable,
            voice_page::save_voice_settings,
            voice_page::play_sound,
            voice_page::open_help,
            keyboard_page::find_keyboards,
            keyboard_page::read_keyboard,
            keyboard_page::set_key,
            keyboard_page::set_knob,
            keyboard_page::set_macros,
            keyboard_page::set_lights,
            keyboard_page::reset_keys,
            keyboard_page::save_keyboard_copy,
            keyboard_page::load_keyboard_copy,
            updates::look_for_update,
            updates::install_update,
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
        let settings = Settings { folder: Some("D:\\Videos".into()), mic: mic::MicSettings { hotkey: "F9".into(), ..Default::default() }, ..Default::default() };
        save_settings(&path, &settings).unwrap();
        assert_eq!(load_settings(&path).folder, settings.folder);
        assert_eq!(load_settings(&path).mic, settings.mic);
        // The file of version 0.1.0 had only the folder.
        fs::write(&path, r#"{"folder":"D:\\Videos"}"#).unwrap();
        assert_eq!(load_settings(&path).folder, settings.folder);
        assert!(load_settings(&path).mic.sounds && !load_settings(&path).knows_tray);
        // The one of 0.2.0 had no voice. Later versions may forget things about a sound.
        fs::write(&path, r#"{"mic":{"hotkey":"F9"},"voice":{"voice":"robot","sounds":[{"path":"a.mp3"}]}}"#).unwrap();
        let settings = load_settings(&path);
        assert_eq!((settings.mic.hotkey.as_str(), settings.voice.voice), ("F9", effects::Voice::Robot));
        assert_eq!((settings.voice.sound_volume, settings.voice.sounds.len()), (70, 1));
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
