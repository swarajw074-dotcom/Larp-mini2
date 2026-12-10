#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod bindings;
mod config;
mod hardware;
mod pcsetup;
mod process;
mod profiles;
mod runtimes;
mod settings;
mod transfer;
mod updater;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use anyhow::{Context, Result, ensure};
use config::{Config, LaunchOptions, validate_path};
use serde::Serialize;
use settings::Values;
use tauri::{AppHandle, Manager, State, WindowEvent, async_runtime};

#[derive(Clone)]
struct Launcher {
    base: PathBuf,
    operations: Arc<Mutex<()>>,
    settings_io: Arc<Mutex<()>>,
    runner: process::Runner,
}

type Reply<T> = std::result::Result<T, String>;

fn reply<T>(result: Result<T>) -> Reply<T> {
    result.map_err(|error| format!("{error:#}"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bootstrap {
    app_version: String,
    config: Config,
    config_path: PathBuf,
    default_launch: LaunchOptions,
    definitions: Vec<settings::Definition>,
    notice: Option<String>,
}

#[tauri::command]
fn bootstrap(state: State<'_, Launcher>) -> Bootstrap {
    let (config, notice) = match Config::load(&state.base) {
        Ok(config) => (config, None),
        Err(error) => (Config::initial(&state.base), Some(format!("{error:#}"))),
    };
    Bootstrap {
        app_version: updater::CURRENT_VERSION.to_owned(),
        config,
        config_path: state.base.join("launcher-config.json"),
        default_launch: LaunchOptions::default(),
        definitions: settings::definitions(),
        notice,
    }
}

#[tauri::command]
fn hardware_info() -> hardware::Hardware {
    hardware::detect()
}

#[tauri::command]
fn check_path(key: String, path: PathBuf) -> Reply<()> {
    reply(validate_path(&key, &path))
}

#[tauri::command]
fn save_config(state: State<'_, Launcher>, config: Config) -> Reply<()> {
    let _lock = state.settings_io.lock().unwrap();
    reply(config.save(&state.base))
}

#[tauri::command]
fn load_settings(state: State<'_, Launcher>, data_dir: PathBuf, profile: Option<String>) -> Reply<Values> {
    let _lock = state.settings_io.lock().unwrap();
    reply(config::data_dir(&data_dir).and_then(|dir| settings::load(&dir, profile.as_deref().unwrap_or_default())))
}

#[tauri::command]
fn save_settings(
    state: State<'_, Launcher>,
    data_dir: PathBuf,
    profile: Option<String>,
    changes: Values,
) -> Reply<Values> {
    let _lock = state.settings_io.lock().unwrap();
    reply(
        config::data_dir(&data_dir)
            .and_then(|dir| settings::save(&dir, profile.as_deref().unwrap_or_default(), &changes)),
    )
}

#[tauri::command]
fn load_bindings(
    state: State<'_, Launcher>,
    bindings_path: PathBuf,
    game_dir: PathBuf,
) -> Reply<bindings::BindingsPayload> {
    let _lock = state.settings_io.lock().unwrap();
    let target = bindings::resolve_path(&bindings_path, &game_dir, &state.base);
    reply(bindings::load(&target))
}

#[tauri::command]
fn save_bindings(
    state: State<'_, Launcher>,
    bindings_path: PathBuf,
    game_dir: PathBuf,
    bindings: bindings::Bindings,
) -> Reply<bindings::BindingsPayload> {
    let _lock = state.settings_io.lock().unwrap();
    let target = bindings::resolve_path(&bindings_path, &game_dir, &state.base);
    reply(bindings::save(&target, bindings))
}

#[tauri::command]
fn reset_bindings(
    state: State<'_, Launcher>,
    bindings_path: PathBuf,
    game_dir: PathBuf,
) -> Reply<bindings::BindingsPayload> {
    let _lock = state.settings_io.lock().unwrap();
    let target = bindings::resolve_path(&bindings_path, &game_dir, &state.base);
    reply(bindings::save(&target, bindings::Bindings::default()))
}

#[tauri::command]
fn start_process(
    app: AppHandle,
    state: State<'_, Launcher>,
    config: Config,
    kind: process::Kind,
    changes: Values,
) -> Reply<()> {
    let _operation = state
        .operations
        .try_lock()
        .map_err(|_| "Runtime installation is in progress".to_owned())?;
    let _settings = state.settings_io.lock().unwrap();
    reply(state.runner.start(app, &state.base, config, kind, changes))
}

#[tauri::command]
fn stop_process(state: State<'_, Launcher>) -> Reply<()> {
    reply(state.runner.stop())
}

#[tauri::command]
async fn runtime_status(larp_exe: PathBuf) -> Reply<Vec<runtimes::Status>> {
    async_runtime::spawn_blocking(move || {
        let root = process::runtime_dir(&larp_exe).ok();
        runtimes::list(root.as_deref())
    })
    .await
    .map_err(|error| error.to_string())
}

fn runtime_operation(
    state: &Launcher,
    exe: &Path,
    action: impl FnOnce(&Path) -> Result<()>,
) -> Result<Vec<runtimes::Status>> {
    let _operation = state
        .operations
        .try_lock()
        .map_err(|_| anyhow::anyhow!("An installation is already in progress"))?;
    ensure!(
        !state.runner.busy(),
        "Stop the current LARP operation before installing runtimes"
    );
    let root = process::runtime_dir(exe)?;
    action(&root)?;
    Ok(runtimes::list(Some(&root)))
}

#[tauri::command]
async fn install_runtimes(
    app: AppHandle,
    state: State<'_, Launcher>,
    larp_exe: PathBuf,
    id: Option<String>,
) -> Reply<Vec<runtimes::Status>> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        reply(runtime_operation(&state, &larp_exe, |root| {
            runtimes::install(&app, root, id.as_deref())
        }))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn import_runtime(
    app: AppHandle,
    state: State<'_, Launcher>,
    larp_exe: PathBuf,
    id: String,
    files: Vec<PathBuf>,
) -> Reply<Vec<runtimes::Status>> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        reply(runtime_operation(&state, &larp_exe, |root| {
            runtimes::import(&app, root, &id, &files)
        }))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn check_update() -> Reply<updater::UpdateInfo> {
    async_runtime::spawn_blocking(|| reply(updater::check()))
        .await
        .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn install_update(
    app: AppHandle,
    state: State<'_, Launcher>,
    larp_exe: PathBuf,
) -> Reply<updater::UpdateInfo> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        reply((|| {
            let _operation = state
                .operations
                .try_lock()
                .map_err(|_| anyhow::anyhow!("Another installation or update is already in progress"))?;
            ensure!(
                !state.runner.busy(),
                "Stop VODKA before installing an update"
            );
            updater::install_and_restart(&app, &state.base, &larp_exe)
        })())
    })
    .await
    .map_err(|error| error.to_string())?
}

/// Community links the launcher may open. Only these fixed URLs are accepted.
const COMMUNITY_LINKS: &[(&str, &str)] = &[
    ("fluxer", "https://fluxer.gg/KWtkSeP9"),
    ("kofi", "https://ko-fi.com/skuza"),
    ("larpcity-releases", "https://github.com/larpcity/larp/releases"),
    ("nvidia-driver", "https://www.nvidia.com/en-us/geforce/drivers/"),
];

/// The folder `vodka.exe` runs from (its runtimes, the MFG ini), or the
/// launcher's own folder when vodka.exe is not chosen yet.
fn runtime_root(state: &Launcher, config: &Config) -> PathBuf {
    process::runtime_dir(&config.paths.larp_exe).unwrap_or_else(|_| state.base.clone())
}

#[tauri::command]
async fn pc_checks(state: State<'_, Launcher>, config: Config, console: String, texture: String) -> Reply<Vec<pcsetup::Check>> {
    let root = runtime_root(&state, &config);
    async_runtime::spawn_blocking(move || pcsetup::run_checks(&config, &root, &console, &texture))
        .await
        .map_err(|error| error.to_string())
}

#[tauri::command]
async fn pc_fix(state: State<'_, Launcher>, config: Config, id: String) -> Reply<String> {
    let root = runtime_root(&state, &config);
    let result = async_runtime::spawn_blocking(move || pcsetup::apply(&id, &config, &root))
        .await
        .map_err(|error| error.to_string())?;
    reply(result)
}

#[tauri::command]
fn find_saves(data_dir: PathBuf, extra: Option<PathBuf>) -> Vec<pcsetup::SaveSource> {
    pcsetup::find_saves(&data_dir, extra.as_deref())
}

#[tauri::command]
fn import_saves(
    state: State<'_, Launcher>,
    source: PathBuf,
    data_dir: PathBuf,
    profile: Option<String>,
) -> Reply<String> {
    let _settings = state.settings_io.lock().unwrap();
    reply(no_game_running(&state).and_then(|()| {
        pcsetup::import_saves(&source, &data_dir, profile.as_deref().unwrap_or_default())
    }))
}

/// Saves must not move under a running game.
fn no_game_running(state: &Launcher) -> Result<()> {
    ensure!(!state.runner.busy(), "Stop the game before changing save profiles");
    Ok(())
}

#[tauri::command]
fn list_save_profiles(data_dir: PathBuf) -> Reply<Vec<profiles::Profile>> {
    reply(config::data_dir(&data_dir).map(|dir| profiles::list(&dir)))
}

#[tauri::command]
fn create_save_profile(
    state: State<'_, Launcher>,
    data_dir: PathBuf,
    name: String,
    copy_from: Option<String>,
    settings_from: Option<String>,
) -> Reply<String> {
    let _settings = state.settings_io.lock().unwrap();
    reply(config::data_dir(&data_dir).and_then(|dir| {
        let name = profiles::create(&dir, &name, copy_from.as_deref())?;
        // A new profile starts with the graphics settings and in-game options
        // of the one it was made from (a copy's source, else the active one).
        if let Some(from) = copy_from.as_deref().or(settings_from.as_deref()) {
            settings::copy(&dir, from, &name)?;
            profiles::copy_storage(&dir, from, &name)?;
        }
        Ok(name)
    }))
}

#[tauri::command]
async fn export_save_profile(
    state: State<'_, Launcher>,
    data_dir: PathBuf,
    name: String,
    kind: transfer::Kind,
    with_mods: bool,
    path: PathBuf,
) -> Reply<String> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        // Saves must not be read half written.
        reply(no_game_running(&state).and_then(|()| {
            let _settings = state.settings_io.lock().unwrap();
            let dir = config::data_dir(&data_dir)?;
            transfer::export(&dir, &name, kind, with_mods, &path)
        }))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn import_save_profile(
    state: State<'_, Launcher>,
    data_dir: PathBuf,
    path: PathBuf,
) -> Reply<transfer::Imported> {
    let state = state.inner().clone();
    async_runtime::spawn_blocking(move || {
        let _settings = state.settings_io.lock().unwrap();
        reply(config::data_dir(&data_dir).and_then(|dir| transfer::import(&dir, &path)))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
fn rename_save_profile(
    state: State<'_, Launcher>,
    data_dir: PathBuf,
    from: String,
    to: String,
) -> Reply<String> {
    let _settings = state.settings_io.lock().unwrap();
    reply(no_game_running(&state).and_then(|()| {
        config::data_dir(&data_dir).and_then(|dir| profiles::rename(&dir, &from, &to))
    }))
}

#[tauri::command]
fn delete_save_profile(state: State<'_, Launcher>, data_dir: PathBuf, name: String) -> Reply<String> {
    let _settings = state.settings_io.lock().unwrap();
    reply(no_game_running(&state).and_then(|()| {
        let dir = config::data_dir(&data_dir)?;
        let moved = profiles::delete(&dir, &name)?;
        Ok(format!("Profile {name} was moved to {}", moved.display()))
    }))
}

#[tauri::command]
fn set_save_profile_look(
    state: State<'_, Launcher>,
    data_dir: PathBuf,
    name: String,
    icon: String,
    color: String,
) -> Reply<()> {
    let _settings = state.settings_io.lock().unwrap();
    reply(config::data_dir(&data_dir).and_then(|dir| profiles::set_look(&dir, &name, &icon, &color)))
}

#[tauri::command]
fn set_save_profile_picture(
    state: State<'_, Launcher>,
    data_dir: PathBuf,
    name: String,
    path: Option<PathBuf>,
) -> Reply<()> {
    let _settings = state.settings_io.lock().unwrap();
    reply(config::data_dir(&data_dir).and_then(|dir| profiles::set_picture(&dir, &name, path.as_deref())))
}

#[tauri::command]
fn set_save_profile_shared_mods(
    state: State<'_, Launcher>,
    data_dir: PathBuf,
    name: String,
    shared: bool,
) -> Reply<()> {
    let _settings = state.settings_io.lock().unwrap();
    reply(no_game_running(&state).and_then(|()| {
        config::data_dir(&data_dir).and_then(|dir| profiles::set_shared_mods(&dir, &name, shared))
    }))
}

/// Opens profile `name`'s own mods folder in Explorer, making it first.
#[tauri::command]
fn open_save_profile_mods(data_dir: PathBuf, name: String) -> Reply<()> {
    reply((|| {
        let dir = config::data_dir(&data_dir)?;
        ensure!(profiles::exists(&dir, &name), "That profile no longer exists");
        let mods = profiles::mods_dir(&dir, &name);
        fs::create_dir_all(&mods).context("Creating the mods folder")?;
        let explorer = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .context("The Windows folder could not be located")?
            .join("explorer.exe");
        process::command(explorer)
            .arg(mods)
            .spawn()
            .context("Opening the mods folder")?;
        Ok(())
    })())
}

#[tauri::command]
fn free_save_profile_name(data_dir: PathBuf, base: String) -> Reply<String> {
    reply(config::data_dir(&data_dir).map(|dir| profiles::free_name(&dir, &base)))
}

#[tauri::command]
fn open_link(name: String) -> Reply<()> {
    reply((|| {
        let url = COMMUNITY_LINKS
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, url)| *url)
            .context("Unknown link")?;
        let explorer = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .context("The Windows folder could not be located")?
            .join("explorer.exe");
        process::command(explorer)
            .arg(url)
            .spawn()
            .context("Opening the link in your browser")?;
        Ok(())
    })())
}

#[tauri::command]
fn open_logs(state: State<'_, Launcher>) -> Reply<()> {
    reply((|| {
        let logs = state.base.join("logs");
        fs::create_dir_all(&logs).context("Creating the logs folder")?;
        let explorer = std::env::var_os("WINDIR")
            .map(PathBuf::from)
            .context("The Windows folder could not be located")?
            .join("explorer.exe");
        process::command(explorer)
            .arg(logs)
            .spawn()
            .context("Opening the logs folder")?;
        Ok(())
    })())
}

/// The build's identity (`build.rs`), kept in the executable as
/// `VODKA-BUILD-ID:<id>;` for scripts/build-release.ps1 to check.
#[used]
static BUILD_ID: &str = concat!("VODKA-BUILD-ID:", env!("VODKA_BUILD_ID"), ";");

fn main() {
    std::hint::black_box(BUILD_ID);
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            updater::cleanup_old_launcher();
            let user_data = Path::new("F:/UserData");
            let portable = std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(Path::to_owned))
                .filter(|dir| dir.join("launcher-config.json").is_file());
            let base = if let Some(dir) = portable {
                dir
            } else if user_data.is_dir() {
                user_data.join("larp-launcher")
            } else {
                app.path().app_config_dir()?
            };
            let webview_data = base.join("webview");
            fs::create_dir_all(&webview_data)?;
            app.manage(Launcher {
                base,
                operations: Arc::default(),
                settings_io: Arc::default(),
                runner: process::Runner::default(),
            });
            let window = &app.config().app.windows[0];
            tauri::WebviewWindowBuilder::from_config(app, window)?
                .data_directory(webview_data)
                .build()?;
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, WindowEvent::CloseRequested { .. }) {
                let _ = window.state::<Launcher>().runner.stop();
            }
        })
        .invoke_handler(tauri::generate_handler![
            bootstrap,
            hardware_info,
            check_path,
            save_config,
            load_settings,
            save_settings,
            load_bindings,
            save_bindings,
            reset_bindings,
            start_process,
            stop_process,
            runtime_status,
            install_runtimes,
            import_runtime,
            check_update,
            install_update,
            open_logs,
            open_link,
            pc_checks,
            pc_fix,
            find_saves,
            import_saves,
            list_save_profiles,
            create_save_profile,
            rename_save_profile,
            delete_save_profile,
            free_save_profile_name,
            set_save_profile_look,
            set_save_profile_picture,
            set_save_profile_shared_mods,
            open_save_profile_mods,
            export_save_profile,
            import_save_profile,
        ])
        .run(tauri::generate_context!())
        .expect("LARP Launcher failed to start");
}
