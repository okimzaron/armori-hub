//! The hotkeys that work in every app: one for mute, and one for every sound that has one.

use std::collections::HashSet;
use std::path::PathBuf;

use tauri::{AppHandle, Emitter};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutEvent, ShortcutState};

use crate::{mic, mic_page, voice_page, Settings};

const TAKEN: &str = "That hotkey is already used, here or by another app. Pick a different one.";

#[derive(Clone, PartialEq, Debug)]
enum Action {
    Mute,
    Play(PathBuf),
}

/// The hotkeys that did not work when the app opened. The page says so.
pub struct Off(pub Vec<String>);

fn wanted(settings: &Settings) -> Vec<(String, Action)> {
    let mute = (settings.mic.hotkey.clone(), Action::Mute);
    let sounds = settings.voice.sounds.iter().map(|sound| (sound.hotkey.clone(), Action::Play(sound.path.clone())));
    std::iter::once(mute).chain(sounds).filter(|(hotkey, _)| !hotkey.is_empty()).collect()
}

/// Makes these the only hotkeys. Gives back the ones that did not work.
fn register(app: &AppHandle, hotkeys: Vec<(String, Action)>) -> Vec<String> {
    let shortcuts = app.global_shortcut();
    let _ = shortcuts.unregister_all();
    let mut off = Vec::new();
    for (hotkey, action) in hotkeys {
        let pressed = move |app: &AppHandle, _: &_, event: ShortcutEvent| {
            if event.state == ShortcutState::Pressed {
                let (app, action) = (app.clone(), action.clone());
                std::thread::spawn(move || act(app, action));
            }
        };
        if shortcuts.on_shortcut(hotkey.as_str(), pressed).is_err() {
            off.push(hotkey);
        }
    }
    off
}

pub fn start(app: &AppHandle, settings: &Settings) -> Off {
    Off(register(app, wanted(settings)))
}

/// Goes from the hotkeys of `before` to those of `after`. When a new one does not work, nothing changes.
pub fn change(app: &AppHandle, before: &Settings, after: &Settings) -> Result<(), String> {
    let (old, new) = (wanted(before), wanted(after));
    if old == new {
        return Ok(());
    }
    if has_double(&new) {
        return Err(TAKEN.into());
    }
    let off = register(app, new);
    // One that was off already must not stop you from changing something else.
    if off.iter().any(|hotkey| !old.iter().any(|(known, _)| known == hotkey)) {
        register(app, old);
        return Err(TAKEN.into());
    }
    Ok(())
}

fn has_double(hotkeys: &[(String, Action)]) -> bool {
    let mut seen = HashSet::new();
    !hotkeys.iter().all(|(hotkey, _)| seen.insert(hotkey))
}

fn act(app: AppHandle, action: Action) {
    match action {
        Action::Mute => mic_page::toggle(app),
        Action::Play(path) => {
            if let Err(problem) = voice_page::play_sound(app.clone(), path) {
                mic::play(mic::Tone::Problem);
                let _ = app.emit("voice", problem);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voice::Sound;

    #[test]
    fn every_hotkey_is_there_once() {
        let sound = |path: &str, hotkey: &str| Sound { path: path.into(), hotkey: hotkey.into(), ..Default::default() };
        let mut settings = Settings::default();
        assert!(wanted(&settings).is_empty());
        settings.mic.hotkey = "F9".into();
        settings.voice.sounds = vec![sound("a.mp3", "Control+Digit1"), sound("b.mp3", "")];
        let hotkeys = wanted(&settings);
        assert_eq!(hotkeys, [("F9".into(), Action::Mute), ("Control+Digit1".into(), Action::Play("a.mp3".into()))]);
        assert!(!has_double(&hotkeys));
        settings.voice.sounds[1].hotkey = "F9".into();
        assert!(has_double(&wanted(&settings)));
    }
}
