//! The icon by the clock. The X only hides the window, so your voice, hotkeys and downloads go on.
//! "Quit" in the menu of the icon really closes the app.

use std::sync::Mutex;

use tauri::include_image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Window, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};

use crate::jobs::lock;
use crate::{change_settings, may_close, updates, Settings};

pub fn add(app: &tauri::App) -> tauri::Result<()> {
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let menu = Menu::with_items(app, &[&item("open", "Open")?, &item("quit", "Quit")?])?;
    TrayIconBuilder::new()
        .icon(include_image!("icons/32x32.png"))
        .tooltip("Armori Hub")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_window(app),
            "quit" => quit(app.clone()),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                show_window(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

pub fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    let WindowEvent::CloseRequested { api, .. } = event else { return };
    api.prevent_close();
    let window = window.clone();
    std::thread::spawn(move || {
        explain_once(&window);
        let _ = window.hide();
    });
}

/// Without this it would look like the app closed, while your voice is still on.
fn explain_once(window: &Window) {
    let app = window.app_handle();
    if lock(&app.state::<Mutex<Settings>>()).knows_tray {
        return;
    }
    let text = "Armori Hub stays open by the clock, so your voice, hotkeys and downloads keep working.\n\n\
        Click its icon there to get it back. To close it for real, right-click the icon and pick Quit.";
    let dialog = window.dialog().message(text).title("Armori Hub").parent(window);
    dialog.buttons(MessageDialogButtons::OkCustom("Got it".into())).blocking_show();
    let _ = change_settings(app, |settings| settings.knows_tray = true);
}

fn quit(app: AppHandle) {
    std::thread::spawn(move || {
        if may_close(&app) {
            let _ = updates::install(&app, false); // ends the app when an update is waiting
            app.exit(0);
        }
    });
}
