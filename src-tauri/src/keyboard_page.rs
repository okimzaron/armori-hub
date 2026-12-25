//! What the keyboard page can call.

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::jobs::lock;
use crate::keyboard::{self, Contents, Found, Keyboard, Lights};

/// The keyboard, while the app talks to it.
#[derive(Default)]
pub struct Desk(Mutex<Option<Keyboard>>);

impl Desk {
    /// Does something with the keyboard. If that fails, it may have been plugged in again since, so it is opened anew for a second try.
    fn with<T>(&self, job: impl Fn(&mut Keyboard) -> Result<T, String>) -> Result<T, String> {
        let mut open = lock(&self.0);
        if let Some(mut keyboard) = open.take() {
            if let Ok(result) = job(&mut keyboard) {
                *open = Some(keyboard);
                return Ok(result);
            }
        }
        let mut keyboard = Keyboard::connect(&keyboard::find())?;
        let result = job(&mut keyboard)?;
        *open = Some(keyboard);
        Ok(result)
    }
}

/// A copy of the settings in a file. `board` tells the versions of the R75 apart.
#[derive(Serialize, Deserialize)]
struct Copy {
    board: String,
    #[serde(flatten)]
    contents: Contents,
}

/// Only looks what is plugged in. The page asks this again and again while it is open.
#[tauri::command(async)]
pub fn find_keyboards() -> Vec<Found> {
    keyboard::find()
}

#[tauri::command(async)]
pub fn read_keyboard(desk: State<Desk>) -> Result<Contents, String> {
    lock(&desk.0).take(); // maybe it was plugged in again, or it is another one now
    desk.with(Keyboard::read)
}

#[tauri::command(async)]
pub fn set_key(desk: State<Desk>, layer: u8, row: u8, col: u8, code: u16) -> Result<(), String> {
    desk.with(|keyboard| keyboard.set_key(layer, row, col, code))
}

#[tauri::command(async)]
pub fn set_knob(desk: State<Desk>, layer: u8, way: u8, code: u16) -> Result<(), String> {
    desk.with(|keyboard| keyboard.set_knob(layer, way, code))
}

#[tauri::command(async)]
pub fn set_macros(desk: State<Desk>, macros: Vec<Vec<u8>>) -> Result<(), String> {
    desk.with(|keyboard| keyboard.set_macros(&macros))
}

/// `keep` also stores them, so they survive without power.
#[tauri::command(async)]
pub fn set_lights(desk: State<Desk>, lights: Lights, keep: bool) -> Result<(), String> {
    desk.with(|keyboard| {
        keyboard.set_lights(lights)?;
        if keep { keyboard.save_lights() } else { Ok(()) }
    })
}

#[tauri::command(async)]
pub fn reset_keys(desk: State<Desk>) -> Result<(), String> {
    desk.with(Keyboard::reset_keys)
}

/// Gives back the name of the new file, or nothing when the user changed their mind.
#[tauri::command(async)]
pub fn save_keyboard_copy(app: AppHandle, desk: State<Desk>, board: String) -> Result<Option<String>, String> {
    let dialog = app.dialog().file().set_title("Save a copy of your keyboard settings");
    let picked = dialog.set_file_name("R75 settings.json").add_filter("Keyboard settings", &["json"]).blocking_save_file();
    let Some(path) = picked.and_then(|file| file.into_path().ok()) else { return Ok(None) };
    let copy = Copy { board, contents: desk.with(Keyboard::read)? };
    let text = serde_json::to_vec(&copy).map_err(|error| error.to_string())?;
    fs::write(&path, text).map_err(|error| format!("Could not save the copy. ({error})"))?;
    Ok(path.file_name().map(|name| name.to_string_lossy().into_owned()))
}

/// Gives back how many keys changed, or nothing when the user changed their mind.
#[tauri::command(async)]
pub fn load_keyboard_copy(app: AppHandle, desk: State<Desk>, board: String) -> Result<Option<usize>, String> {
    let picked = app.dialog().file().set_title("Pick a saved copy").add_filter("Keyboard settings", &["json"]).blocking_pick_file();
    let Some(path) = picked.and_then(|file| file.into_path().ok()) else { return Ok(None) };
    let copy = read_copy(path, &board)?;
    desk.with(|keyboard| keyboard.restore(&copy)).map(Some)
}

fn read_copy(path: PathBuf, board: &str) -> Result<Contents, String> {
    let text = fs::read(path).map_err(|error| format!("Could not open that file. ({error})"))?;
    let copy: Copy = serde_json::from_slice(&text).map_err(|_| "That file is not a copy from Armori Hub.")?;
    if copy.board != board {
        return Err("That copy is from another kind of keyboard.".into());
    }
    Ok(copy.contents)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_come_back_the_same_and_other_files_are_refused() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("copy.json");
        let contents = Contents { product: 1, layers: vec![vec![4, 0x7c00]], knob: vec![[1, 2]], macros: vec![vec![1, 1, 4]], macro_room: 9, lights: None };
        fs::write(&path, serde_json::to_vec(&Copy { board: "wired-us".into(), contents: contents.clone() }).unwrap()).unwrap();
        assert_eq!(read_copy(path.clone(), "wired-us").unwrap(), contents);
        assert!(read_copy(path.clone(), "wired-uk").unwrap_err().contains("another kind"));
        fs::write(&path, "{\"layers\":[]}").unwrap();
        assert!(read_copy(path.clone(), "wired-us").unwrap_err().contains("not a copy"));
        assert!(read_copy(folder.path().join("gone.json"), "wired-us").is_err());
    }
}
