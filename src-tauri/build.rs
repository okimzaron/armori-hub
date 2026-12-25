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
];

fn main() {
    if !std::path::Path::new("bin/ffmpeg.exe").exists() {
        panic!("Run `tools\\get-tools.ps1` first: it fills src-tauri\\bin");
    }
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS))
            .windows_attributes(tauri_build::WindowsAttributes::new().app_manifest(include_str!("app-manifest.xml"))),
    )
    .expect("tauri build script failed");
}
