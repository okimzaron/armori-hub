// Listing the commands here switches on permission checks for them, so the page
// can only call what `capabilities/main.json` allows.
const COMMANDS: &[&str] = &[
    "load_state",
    "pick_files",
    "check_files",
    "pick_folder",
    "open_folder",
    "start_convert",
    "start_download",
    "cancel_job",
    "retry_job",
    "show_job_file",
    "update_downloader",
    "retry_setup",
    "mic_devices",
    "mic_state",
    "set_mic_volume",
    "set_mic_muted",
    "hear_myself",
    "save_mic_settings",
    "voice_now",
    "find_cable",
    "save_voice_settings",
    "play_sound",
    "open_help",
    "find_keyboards",
    "read_keyboard",
    "set_key",
    "set_knob",
    "set_macros",
    "set_lights",
    "reset_keys",
    "save_keyboard_copy",
    "load_keyboard_copy",
    "look_for_update",
    "install_update",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS))
            .windows_attributes(tauri_build::WindowsAttributes::new().app_manifest(include_str!("app-manifest.xml"))),
    )
    .expect("tauri build script failed");
}
