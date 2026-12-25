//! What the mic page can call, and the mute hotkey that works in every app.

use std::collections::BTreeSet;
use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::jobs::lock;
use crate::mic::{self, Devices, MicSettings, MicState, Monitor, Tone};
use crate::{change_settings, Settings};

#[derive(Default)]
pub struct Mic {
    monitor: Mutex<Option<Monitor>>,
    /// The mics that this app muted. Closing asks about them.
    muted_here: Mutex<BTreeSet<String>>,
    /// Why the saved hotkey did not work when the app opened.
    pub hotkey_problem: Option<String>,
}

impl Mic {
    pub fn new(hotkey_problem: Option<String>) -> Mic {
        Mic { hotkey_problem, ..Default::default() }
    }
}

fn settings(app: &AppHandle) -> MicSettings {
    lock(&app.state::<Mutex<Settings>>()).mic.clone()
}

#[derive(Serialize)]
pub struct Now {
    #[serde(flatten)]
    mic: MicState,
    hearing: bool,
    /// Why hearing yourself stopped by itself.
    problem: Option<String>,
}

#[tauri::command(async)]
pub fn mic_devices() -> Result<Devices, String> {
    mic::devices()
}

#[tauri::command(async)]
pub fn mic_state(app: AppHandle, mic: State<Mic>) -> Result<Now, String> {
    let monitor = lock(&mic.monitor);
    let problem = monitor.as_ref().and_then(Monitor::problem);
    let hearing = monitor.is_some() && problem.is_none();
    drop(monitor);
    Ok(Now { mic: mic::state(&settings(&app).mic)?, hearing, problem })
}

#[tauri::command(async)]
pub fn set_mic_volume(app: AppHandle, volume: u8) -> Result<(), String> {
    mic::set_volume(&settings(&app).mic, volume)
}

#[tauri::command(async)]
pub fn set_mic_muted(app: AppHandle, muted: bool) -> Result<(), String> {
    let now = mic::state(&settings(&app).mic)?;
    mic::set_muted(&now.id, muted)?;
    let state = app.state::<Mic>();
    let mut muted_here = lock(&state.muted_here);
    if !muted {
        muted_here.remove(&now.id);
    } else if !now.muted {
        muted_here.insert(now.id);
    }
    Ok(())
}

#[tauri::command(async)]
pub fn hear_myself(app: AppHandle, mic: State<Mic>, on: bool) {
    let mut monitor = lock(&mic.monitor);
    *monitor = None; // stops the old one first
    if on {
        *monitor = Some(Monitor::start(&settings(&app)));
    }
}

#[tauri::command(async)]
pub fn save_mic_settings(app: AppHandle, mic: State<Mic>, settings: MicSettings) -> Result<(), String> {
    let before = self::settings(&app);
    if settings.hotkey != before.hotkey {
        if let Err(problem) = use_hotkey(&app, &settings.hotkey) {
            let _ = use_hotkey(&app, &before.hotkey);
            return Err(problem);
        }
    }
    let new = settings.clone();
    change_settings(&app, |all| all.mic = new)?;
    let mut monitor = lock(&mic.monitor);
    if let Some(running) = monitor.as_ref() {
        running.set_loudness(settings.loudness);
        if (&settings.mic, &settings.output) != (&before.mic, &before.output) {
            *monitor = None;
            *monitor = Some(Monitor::start(&settings));
        }
    }
    Ok(())
}

/// Makes this the only hotkey. An empty one switches it off.
pub fn use_hotkey(app: &AppHandle, hotkey: &str) -> Result<(), String> {
    let hotkeys = app.global_shortcut();
    hotkeys.unregister_all().map_err(|error| error.to_string())?;
    if hotkey.is_empty() {
        return Ok(());
    }
    let pressed = |app: &AppHandle, _: &_, event: tauri_plugin_global_shortcut::ShortcutEvent| {
        if event.state == ShortcutState::Pressed {
            let app = app.clone();
            std::thread::spawn(move || toggle(app));
        }
    };
    hotkeys.on_shortcut(hotkey, pressed).map_err(|_| "Another app already uses that hotkey. Pick a different one.".into())
}

/// What the hotkey does.
fn toggle(app: AppHandle) {
    let settings = settings(&app);
    let muted = mic::state(&settings.mic).map(|now| !now.muted);
    let result = muted.and_then(|muted| set_mic_muted(app.clone(), muted).map(|()| muted));
    if settings.sounds {
        mic::play(match result {
            Ok(true) => Tone::Muted,
            Ok(false) => Tone::Unmuted,
            Err(_) => Tone::Problem,
        });
    }
    let _ = app.emit("mic", result.err());
}

/// The mics that this app muted and that are still muted.
pub fn still_muted(app: &AppHandle) -> Vec<String> {
    let muted_here = lock(&app.state::<Mic>().muted_here).clone();
    muted_here.into_iter().filter(|id| mic::state(id).is_ok_and(|now| now.muted)).collect()
}
