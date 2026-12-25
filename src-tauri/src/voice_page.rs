//! What the voice page can call.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::jobs::lock;
use crate::mic_page::Mic;
use crate::process::Tools;
use crate::setup::{self, Setup};
use crate::sound::{self, Cable};
use crate::voice::{warm_up, Clip, Engine, Mix, VoiceSettings};
use crate::{change_settings, Settings};

/// The voice changer, while it is on.
#[derive(Default)]
pub struct Changing(Mutex<Option<Engine>>);

#[derive(Default, Serialize)]
pub struct Now {
    on: bool,
    problem: Option<String>,
    level: f32,
    playing: Option<PathBuf>,
}

#[tauri::command(async)]
pub fn voice_now(changing: State<Changing>) -> Now {
    match lock(&changing.0).as_ref() {
        Some(engine) => Now { on: true, problem: engine.problem(), level: engine.level(), playing: engine.playing() },
        None => Now::default(),
    }
}

/// Nothing: VB-CABLE is not installed.
#[tauri::command(async)]
pub fn find_cable() -> Option<Cable> {
    sound::cable()
}

#[tauri::command(async)]
pub fn save_voice_settings(app: AppHandle, mic: State<Mic>, settings: VoiceSettings) -> Result<(), String> {
    if settings.on && settings.hear {
        mic.stop_hearing(); // or you would hear yourself twice
    }
    change_settings(&app, |all| all.voice = settings)?;
    follow_settings(&app);
    Ok(())
}

/// Starts, stops or changes the voice, so that it does what the settings say.
pub fn follow_settings(app: &AppHandle) {
    let settings = lock(&app.state::<Mutex<Settings>>()).clone();
    let changing = app.state::<Changing>();
    let mut engine = lock(&changing.0);
    if !settings.voice.on {
        *engine = None;
        return;
    }
    let mix = Mix {
        mic: settings.mic.mic,
        output: settings.mic.output,
        voice: settings.voice.voice,
        pitch: settings.voice.pitch,
        hear: settings.voice.hear,
        loudness: settings.mic.loudness,
        sound_volume: settings.voice.sound_volume,
    };
    match engine.as_ref() {
        Some(engine) => engine.set(mix),
        None => {
            *engine = Some(Engine::start(mix));
            warm_up(&app.state::<Tools>());
        }
    }
}

/// Plays a sound file for you and everybody who listens. When it already plays, it stops.
#[tauri::command(async)]
pub fn play_sound(app: AppHandle, path: PathBuf) -> Result<(), String> {
    let changing = app.state::<Changing>();
    let engine = lock(&changing.0);
    let engine = engine.as_ref().ok_or("Turn the voice changer on first, then play sounds.")?;
    if let Some(problem) = engine.problem() {
        return Err(problem);
    }
    if engine.playing().is_some_and(|playing| playing == path) {
        engine.play(None);
        return Ok(());
    }
    if !path.is_file() {
        return Err("That sound was moved or deleted.".into());
    }
    if app.state::<Arc<Setup>>().progress().state != setup::State::Ready {
        return Err("Sounds need the tools that the bar on top is about.".into());
    }
    let page = app.clone();
    let tell = move |text| drop(page.emit("voice", text));
    engine.play(Some(Clip::start(&app.state::<Tools>(), &path, tell)));
    Ok(())
}

/// Opens one of the two pages that the voice page talks about.
#[tauri::command(async)]
pub fn open_help(page: &str) -> Result<(), String> {
    let address = match page {
        "cable" => "https://vb-audio.com/Cable/",
        "sound" => "ms-settings:sound",
        _ => return Err("There is no such page.".into()),
    };
    crate::explorer(Path::new(address), false)
}
