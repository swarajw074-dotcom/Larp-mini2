//! Process-wide state the implementations need.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

static MAIN_IMAGE_BASE: AtomicUsize = AtomicUsize::new(0);

/// Records where the title's main image is mapped. The title expects
/// `GetModuleHandle(NULL)` and friends to return this, not our own exe.
pub fn set_main_image(base: usize) {
    MAIN_IMAGE_BASE.store(base, Ordering::Release);
}

/// The `SizeOfImage` of the image mapped at `base` (from larpcity/larp#1525).
pub(crate) fn image_size(base: usize) -> usize {
    // SAFETY: a mapped image keeps its headers: `e_lfanew` at 0x3c, and the
    // 64-bit optional header's `SizeOfImage` at NT headers + 0x50.
    unsafe {
        let nt = base + ((base + 0x3c) as *const u32).read_unaligned() as usize;
        ((nt + 0x50) as *const u32).read_unaligned() as usize
    }
}

pub fn main_image() -> Option<usize> {
    match MAIN_IMAGE_BASE.load(Ordering::Acquire) {
        0 => None,
        base => Some(base),
    }
}

/// Original file of each title image we mapped, by base address.
static IMAGE_PATHS: Mutex<Vec<(usize, PathBuf)>> = Mutex::new(Vec::new());

/// Records the file a title image was mapped from: the title asks for its
/// own path (`GetModuleFileName`) to find its data, and must not get our
/// cache copy.
pub fn set_image_path(base: usize, path: &Path) {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    let mut paths = IMAGE_PATHS.lock().unwrap_or_else(|e| e.into_inner());
    paths.retain(|(b, _)| *b != base);
    paths.push((base, path));
}

/// Forgets a title image that was unmapped again.
pub fn forget_image(base: usize) {
    let mut paths = IMAGE_PATHS.lock().unwrap_or_else(|e| e.into_inner());
    paths.retain(|(b, _)| *b != base);
}

pub fn image_path(base: usize) -> Option<PathBuf> {
    let paths = IMAGE_PATHS.lock().unwrap_or_else(|e| e.into_inner());
    paths
        .iter()
        .find(|(b, _)| *b == base)
        .map(|(_, p)| p.clone())
}

/// The title image whose original file is called `file` (any case).
pub fn image_named(file: &str) -> Option<usize> {
    let paths = IMAGE_PATHS.lock().unwrap_or_else(|e| e.into_inner());
    paths
        .iter()
        .find(|(_, p)| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(file)))
        .map(|(b, _)| *b)
}

/// Maps a title DLL the title loads itself (`LoadLibrary`) and returns its
/// base; `Ok(None)` if `file` is not one of the title's DLLs.
pub type TitleDllLoader = Box<dyn Fn(&str) -> Result<Option<usize>, String> + Send + Sync>;

static TITLE_DLL_LOADER: std::sync::OnceLock<TitleDllLoader> = std::sync::OnceLock::new();

/// Set once, by whoever mapped the title (it knows the folders and the
/// resolver); later calls are ignored.
pub fn set_title_dll_loader(loader: TitleDllLoader) {
    let _ = TITLE_DLL_LOADER.set(loader);
}

pub fn load_title_dll(file: &str) -> Result<Option<usize>, String> {
    TITLE_DLL_LOADER.get().map_or(Ok(None), |load| load(file))
}

/// What the title's manifest (`MicrosoftGame.config` beside its executable)
/// says about it, and where its persistent local storage lives.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Title {
    pub id: u32,
    /// The store's product id (empty if the manifest has none).
    pub store_id: String,
    /// The title's folder in the data directory (`<data>/<id>`): the
    /// default profile's saves, settings and storage, and `profiles`.
    pub data: PathBuf,
    /// Persistent local storage: our folder for it (the save profile's,
    /// [`Title::profile_storage`]) and the title's quota.
    pub storage: PathBuf,
    pub storage_bytes: u64,
    /// The save profile the launcher picked (`LARP_SAVE_PROFILE`): empty
    /// for the default one, else a name [`valid_save_profile`] accepts. The
    /// saves, the settings file and persistent local storage (where the
    /// title keeps its own options menu) are all per profile.
    pub save_profile: String,
}

impl Title {
    /// Id, store id and storage quota from the manifest (zero or empty
    /// where it has none); the storage folder is left for the caller.
    pub fn from_manifest(text: &str) -> Title {
        let elements = elements(text);
        let get = |path: &str| {
            elements
                .iter()
                .find(|(p, _)| p == path)
                .map(|(_, text)| text.as_str())
        };
        let id = get("Game/TitleId").and_then(|v| u32::from_str_radix(v, 16).ok());
        let storage_mb = get("Game/PersistentLocalStorage/SizeMB").and_then(|v| v.parse().ok());
        Title {
            id: id.unwrap_or(0),
            store_id: get("Game/StoreId").unwrap_or_default().to_owned(),
            data: PathBuf::new(),
            storage: PathBuf::new(),
            storage_bytes: storage_mb.unwrap_or(0) << 20,
            save_profile: String::new(),
        }
    }

    /// The folder `file` of the save profile: `<data>/<id>/<file>` for the
    /// default one, `<data>/<id>/profiles/<name>/<file>` for a named one.
    fn in_profile(&self, file: &str) -> PathBuf {
        if self.save_profile.is_empty() {
            self.data.join(file)
        } else {
            self.data.join("profiles").join(&self.save_profile).join(file)
        }
    }

    /// Where the save profile's persistent local storage lives, relative to
    /// the data directory (for `larp_core::Config::data_subdir`).
    pub fn profile_storage(id: u32, save_profile: &str) -> String {
        if save_profile.is_empty() {
            format!("{id:08X}/storage")
        } else {
            format!("{id:08X}/profiles/{save_profile}/storage")
        }
    }

    /// Where game saves live: under the data directory, never the cache.
    /// The default profile keeps them in `saves`, a named one in
    /// `profiles/<name>/saves`.
    pub fn saves(&self) -> PathBuf {
        self.in_profile("saves")
    }

    /// The layer's settings file for the title (`crate::settings`): the
    /// default profile's beside `saves`, a named profile's own in its folder
    /// (`profiles/<name>/settings.ini`), so each profile keeps its own
    /// graphics settings and the F10 overlay writes back to the right one.
    pub fn settings_file(&self) -> PathBuf {
        self.in_profile("settings.ini")
    }

    /// For a named profile without its own settings file or storage yet (one
    /// made before profiles had their own, or run without the launcher),
    /// starts them as copies of the default profile's, which it used until
    /// now. Call before the title runs and before `storage` is made.
    pub fn seed_profile(&self) {
        if self.save_profile.is_empty() {
            return;
        }
        let default_settings = self.data.join("settings.ini");
        let own_settings = self.settings_file();
        if default_settings.is_file() && !own_settings.exists() {
            let copied = own_settings
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::copy(&default_settings, &own_settings).map(drop));
            if let Err(error) = copied {
                tracing::warn!(%error, path = %own_settings.display(), "could not start the save profile's settings file");
            }
        }
        let default_storage = self.data.join("storage");
        let own_storage = self.in_profile("storage");
        if default_storage.is_dir() && !own_storage.exists() {
            if let Err(error) = copy_tree(&default_storage, &own_storage) {
                tracing::warn!(%error, path = %own_storage.display(), "could not start the save profile's storage");
            }
        }
    }
}

/// Copies the folder `from` and everything in it to `to`.
fn copy_tree(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Whether `name` can name a save profile's folder: 1 to 40 letters,
/// digits, spaces, `-`, `_` or `.`, not starting or ending with a space or
/// `.`, and not a name Windows reserves (`CON`, `COM1`, ...) or `default`
/// (the folder-less default profile). The launcher applies the same rule.
pub fn valid_save_profile(name: &str) -> bool {
    let chars = name.chars().count();
    if chars == 0 || chars > 40 {
        return false;
    }
    if !name.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.')) {
        return false;
    }
    if name.starts_with([' ', '.']) || name.ends_with([' ', '.']) {
        return false;
    }
    let stem = name.split('.').next().unwrap_or(name).trim_end().to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit());
    !reserved && !name.eq_ignore_ascii_case("default")
}

/// Each element of an XML text as its path from the root (`Game/TitleId`)
/// and its trimmed text up to the first child, the predefined entities
/// decoded; comments, CDATA sections, declarations and attributes are
/// skipped.
fn elements(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut path: Vec<&str> = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        rest = &rest[open..];
        let end = if rest.starts_with("<!--") {
            rest.find("-->").map(|e| e + 3)
        } else if rest.starts_with("<![CDATA[") {
            rest.find("]]>").map(|e| e + 3)
        } else {
            rest.find('>').map(|e| e + 1)
        };
        let Some(end) = end else { break };
        let tag = &rest[1..end - 1];
        rest = &rest[end..];
        if tag.starts_with(['!', '?']) {
            continue;
        }
        if let Some(name) = tag.strip_prefix('/') {
            if let Some(at) = path.iter().rposition(|n| *n == name.trim()) {
                path.truncate(at);
            }
            continue;
        }
        let closed = tag.ends_with('/');
        let name = tag
            .trim_end_matches('/')
            .split_whitespace()
            .next()
            .unwrap_or("");
        path.push(name);
        let body = rest[..rest.find('<').unwrap_or(rest.len())].trim();
        let body = [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'"), ("&amp;", "&")]
            .iter()
            .fold(body.to_owned(), |b, (entity, c)| b.replace(entity, c));
        out.push((path.join("/"), body));
        if closed {
            path.pop();
        }
    }
    out
}

static TITLE: Mutex<Option<Title>> = Mutex::new(None);

pub fn set_title(title: Title) {
    *TITLE.lock().unwrap_or_else(|e| e.into_inner()) = Some(title);
}

/// The running title; the default (id 0, no storage) until set.
pub fn title() -> Title {
    TITLE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_default()
}

/// Gives the process the console's millisecond timers and opts it out of
/// Windows background power throttling (EcoQoS). Titles pace themselves with
/// short waits (the title's audio mixer sleeps about 4 ms per 5.3 ms block)
/// and cannot tune the timer on the console; a desktop process waits in
/// 15.6 ms ticks unless it asks for finer ones, and Windows 11 drops both the
/// timer resolution and CPU execution speed (EcoQoS) while the window is
/// unfocused or occluded (e.g. Alt-Tabbed behind a browser during pipeline
/// compilation) unless the process explicitly opts out. Process-wide, for the
/// whole run.
pub fn use_console_timers() {
    use windows_sys::Win32::Media::timeBeginPeriod;
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION, PROCESS_POWER_THROTTLING_STATE,
        ProcessPowerThrottling, SetProcessInformation,
    };
    // Call separately so Windows 10 (which does not know IGNORE_TIMER_RESOLUTION)
    // still applies the EXECUTION_SPEED opt-out cleanly.
    for flag in [
        PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
    ] {
        let keep = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: flag,
            StateMask: 0,
        };
        // SAFETY: plain process settings; `keep` outlives the call.
        unsafe {
            SetProcessInformation(
                GetCurrentProcess(),
                ProcessPowerThrottling,
                (&raw const keep).cast(),
                size_of_val(&keep) as u32,
            );
        }
    }
    // SAFETY: process-wide timer resolution request.
    unsafe {
        timeBeginPeriod(1);
    }
}

#[cfg(test)]
mod save_profile_tests {
    use super::*;

    #[test]
    fn profile_names_that_can_be_folders() {
        for good in ["Main story", "100 run", "Modded-2", "v1.0_run", "Ünïcode"] {
            assert!(valid_save_profile(good), "{good}");
        }
        for bad in ["", " lead", "trail ", ".hidden", "dot.", "..", "a/b", "a\\b", "c:", "CON", "nul.txt", "com1", "LPT9", "Default", &"x".repeat(41)] {
            assert!(!valid_save_profile(bad), "{bad}");
        }
        assert!(valid_save_profile("COM10"));
        assert!(valid_save_profile("Console"));
    }

    #[test]
    fn a_profile_starts_with_copies_of_the_default_settings_and_storage() {
        let temp = std::env::temp_dir().join(format!("larp-profile-seed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        let data = temp.join("7952987A");
        std::fs::create_dir_all(data.join("storage").join("settings")).unwrap();
        std::fs::write(data.join("settings.ini"), "frame_rate = 30\n").unwrap();
        std::fs::write(data.join("storage").join("settings").join("settings.xml"), "<gamma value=\"15\" />").unwrap();
        let mut title = Title { data: data.clone(), save_profile: "Modded".into(), ..Title::default() };

        title.seed_profile();
        let own_storage = data.join("profiles").join("Modded").join("storage");
        assert_eq!(std::fs::read_to_string(title.settings_file()).unwrap(), "frame_rate = 30\n");
        assert_eq!(
            std::fs::read_to_string(own_storage.join("settings").join("settings.xml")).unwrap(),
            "<gamma value=\"15\" />"
        );

        // Once the profile has its own, they are kept.
        std::fs::write(title.settings_file(), "frame_rate = 60\n").unwrap();
        std::fs::write(own_storage.join("settings").join("settings.xml"), "<gamma value=\"40\" />").unwrap();
        title.seed_profile();
        assert_eq!(std::fs::read_to_string(title.settings_file()).unwrap(), "frame_rate = 60\n");
        assert_eq!(
            std::fs::read_to_string(own_storage.join("settings").join("settings.xml")).unwrap(),
            "<gamma value=\"40\" />"
        );

        // The default profile is never touched.
        title.save_profile.clear();
        title.seed_profile();
        assert_eq!(std::fs::read_to_string(title.settings_file()).unwrap(), "frame_rate = 30\n");
        let _ = std::fs::remove_dir_all(&temp);
    }

    #[test]
    fn saves_settings_and_storage_follow_the_profile() {
        let mut title = Title { data: PathBuf::from("data/7952987A"), ..Title::default() };
        assert_eq!(title.saves(), PathBuf::from("data/7952987A/saves"));
        assert_eq!(title.settings_file(), PathBuf::from("data/7952987A/settings.ini"));
        assert_eq!(Title::profile_storage(0x7952987A, ""), "7952987A/storage");
        title.save_profile = "Modded".into();
        assert_eq!(title.saves(), PathBuf::from("data/7952987A/profiles/Modded/saves"));
        assert_eq!(title.settings_file(), PathBuf::from("data/7952987A/profiles/Modded/settings.ini"));
        assert_eq!(Title::profile_storage(0x7952987A, "Modded"), "7952987A/profiles/Modded/storage");
    }
}
