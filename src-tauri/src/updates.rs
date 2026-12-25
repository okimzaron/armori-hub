//! The app keeps itself up to date. In the background it looks for a newer version, downloads it and
//! checks its signature. It goes in when the user presses "Update", or else when they close the app.
//! Where it looks, and the public key, are in `tauri.conf.json`.

use std::sync::Mutex;
use std::time::Duration;

use tauri::async_runtime::{block_on, Mutex as AsyncMutex};
use tauri::{AppHandle, Emitter, Manager, Window};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::jobs::lock;

const FIRST_LOOK: Duration = Duration::from_secs(10); // lets the app start first
const LOOK_AGAIN: Duration = Duration::from_secs(4 * 60 * 60);

#[derive(Default)]
pub struct Updates {
    /// The installer that was downloaded and checked, once there is one.
    ready: Mutex<Option<(Update, Vec<u8>)>>,
    /// Held while looking, so the same version is never downloaded twice at once.
    looking: AsyncMutex<()>,
}

/// An update goes into the installed app, so a test copy must leave it alone.
fn is_test_copy() -> bool {
    cfg!(debug_assertions) || crate::test_folder().is_some()
}

pub fn watch(app: AppHandle) {
    if is_test_copy() {
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(FIRST_LOOK);
        loop {
            // No internet is normal. The next look will find the update.
            if let Err(error) = block_on(look(&app)) {
                eprintln!("could not get an update: {error}");
            }
            std::thread::sleep(LOOK_AGAIN);
        }
    });
}

/// Gives back the newer version, if there is one. By then it is downloaded.
async fn look(app: &AppHandle) -> tauri_plugin_updater::Result<Option<String>> {
    let updates = app.state::<Updates>();
    let _one_at_a_time = updates.looking.lock().await;
    let Some(update) = app.updater()?.check().await? else { return Ok(None) };
    let version = update.version.clone();
    let have = lock(&updates.ready).as_ref().is_some_and(|(ready, _)| ready.version == version);
    if !have {
        let installer = update.download(|_, _| {}, || {}).await?; // refuses a wrong signature
        *lock(&updates.ready) = Some((update, installer));
    }
    let _ = app.emit("update-ready", &version);
    Ok(Some(version))
}

/// Starts the installer and ends the app. So this only returns when there is nothing to install, or when it went wrong.
pub fn install(app: &AppHandle, restart: bool) -> Result<(), String> {
    let ready = lock(&app.state::<Updates>().ready).clone();
    let (update, installer) = ready.ok_or("There is no update to install.")?;
    if is_test_copy() {
        return Err("This is a test copy, so it does not update.".into());
    }
    update.restart_after_install(restart).install(installer).map_err(|error| format!("The update did not start. ({error})"))
}

#[tauri::command]
pub async fn look_for_update(app: AppHandle) -> Result<Option<String>, String> {
    look(&app).await.map_err(|_| "Could not look for a new version. Check your internet and try again.".into())
}

/// Closes the app like the X does, with the same questions, and opens the new version.
#[tauri::command(async)]
pub fn install_update(window: Window) -> Result<(), String> {
    if crate::may_close(&window) {
        install(window.app_handle(), true)?;
    }
    Ok(())
}
