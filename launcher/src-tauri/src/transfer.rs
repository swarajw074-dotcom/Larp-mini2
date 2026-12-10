//! Moving save profiles in and out as ZIP files.
//!
//! Two kinds of export:
//! - **Saves** ([`Kind::Saves`]): the story saves only, laid out as the
//!   game's `saves` folder. It can be copied into any VODKA data folder by
//!   hand, and VODKA imports it as well as saves zipped by the player
//!   (the `0009…` user folder anywhere in the ZIP is the start of the saves).
//! - **Full VODKA profile** ([`Kind::Full`]): the saves plus everything only
//!   VODKA has: the graphics settings (`settings.ini`), the in-game options
//!   (`storage`), the look (`profile.json`, `picture.*`) and, if asked, the
//!   profile's own `mods`.
//!
//! Both carry `vodka-profile.json` saying which kind they are. An import
//! always makes a new profile, so it can never overwrite saves, and reads
//! only what it knows: paths that leave the profile folder, oversized
//! entries and unknown files are refused or skipped.

use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    time::SystemTime,
};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use crate::{profiles, settings};

/// The file in every export that says what it holds.
pub const MANIFEST: &str = "vodka-profile.json";
const FORMAT: &str = "vodka-profile";
/// Most files an import reads, and most bytes all of them may unpack to.
const MAX_ENTRIES: usize = 100_000;
const MAX_TOTAL: u64 = 8 << 30;
/// The icon the default profile shows when none is picked (the launcher's
/// `DEFAULT_PROFILE_ICON`).
const DEFAULT_ICON: &str = "palm";
/// Largest `settings.ini` or `profile.json` an import reads.
const MAX_SMALL: u64 = 1 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// The story saves only.
    Saves,
    /// Saves, settings, in-game options, look and maybe mods.
    Full,
}

#[derive(Debug, Serialize, Deserialize)]
struct Manifest {
    format: String,
    version: u32,
    kind: Kind,
    /// The profile's name when exported (empty: the default profile).
    #[serde(default)]
    name: String,
    /// Seconds since 1970.
    #[serde(default)]
    exported: u64,
    #[serde(default)]
    mods: bool,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Imported {
    /// The new profile.
    pub name: String,
    pub kind: Kind,
    pub saves: u64,
    pub mods: u64,
    pub message: String,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Every file under `dir`, as paths relative to it, in a stable order.
fn files_under(dir: &Path) -> Result<Vec<PathBuf>> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
        for entry in fs::read_dir(dir).with_context(|| format!("Reading {}", dir.display()))? {
            let entry = entry?;
            let path = entry.path();
            if entry.file_type()?.is_dir() {
                walk(root, &path, out)?;
            } else {
                out.push(path.strip_prefix(root)?.to_owned());
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    if dir.is_dir() {
        walk(dir, dir, &mut out)?;
    }
    out.sort();
    Ok(out)
}

/// `rel` as a ZIP entry name below `folder`, with `/` between parts.
fn entry_name(folder: &str, rel: &Path) -> String {
    let mut name = folder.to_owned();
    for part in rel.components() {
        if !name.is_empty() {
            name.push('/');
        }
        name.push_str(&part.as_os_str().to_string_lossy());
    }
    name
}

struct Writer {
    zip: ZipWriter<File>,
    options: SimpleFileOptions,
    files: u64,
}

impl Writer {
    fn bytes(&mut self, name: &str, bytes: &[u8]) -> Result<()> {
        self.zip.start_file(name, self.options)?;
        self.zip.write_all(bytes)?;
        self.files += 1;
        Ok(())
    }

    fn file(&mut self, name: &str, path: &Path) -> Result<()> {
        self.zip.start_file(name, self.options)?;
        let mut file = File::open(path).with_context(|| format!("Reading {}", path.display()))?;
        std::io::copy(&mut file, &mut self.zip)
            .with_context(|| format!("Adding {}", path.display()))?;
        self.files += 1;
        Ok(())
    }

    /// Adds every file under `dir` below `folder`; returns how many.
    fn tree(&mut self, folder: &str, dir: &Path) -> Result<u64> {
        let files = files_under(dir)?;
        for rel in &files {
            self.file(&entry_name(folder, rel), &dir.join(rel))?;
        }
        Ok(files.len() as u64)
    }
}

/// Writes profile `name` (empty: the default one) to the ZIP file `to`.
/// A full export takes the profile's own mods only with `with_mods`.
/// Returns a line for the player.
pub fn export(
    data_dir: &Path,
    name: &str,
    kind: Kind,
    with_mods: bool,
    to: &Path,
) -> Result<String> {
    ensure!(
        profiles::exists(data_dir, name),
        "That profile no longer exists"
    );
    let with_mods = with_mods && kind == Kind::Full;
    let staged = to.with_extension("zip.part");
    let written = (|| -> Result<(u64, u64)> {
        let file =
            File::create(&staged).with_context(|| format!("Creating {}", staged.display()))?;
        let mut out = Writer {
            zip: ZipWriter::new(file),
            options: SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated),
            files: 0,
        };
        let manifest = Manifest {
            format: FORMAT.to_owned(),
            version: 1,
            kind,
            name: name.to_owned(),
            exported: now(),
            mods: with_mods,
        };
        out.bytes(MANIFEST, &serde_json::to_vec_pretty(&manifest)?)?;
        let saves = out.tree("saves", &profiles::saves_dir(data_dir, name))?;
        if kind == Kind::Full {
            if let Ok(text) = settings::read_for(data_dir, name) {
                out.bytes("settings.ini", text.as_bytes())?;
            }
            // A named profile without storage of its own still uses the
            // default one's (the game copies it in on its first run).
            let own = profiles::storage_dir(data_dir, name);
            let storage = if own.is_dir() {
                own
            } else {
                profiles::storage_dir(data_dir, "")
            };
            out.tree("storage", &storage)?;
            let mut meta = profiles::read_meta(data_dir, name);
            if name.is_empty() && meta.icon.is_empty() {
                // The default profile draws "no icon" as its palm; a named
                // copy would draw its initial, so the palm is written out.
                meta.icon = DEFAULT_ICON.to_owned();
            }
            out.bytes("profile.json", &serde_json::to_vec_pretty(&meta)?)?;
            if let Some(picture) = profiles::picture_files(data_dir, name).into_iter().next() {
                let file = picture
                    .file_name()
                    .context("Picture without a name")?
                    .to_string_lossy()
                    .into_owned();
                out.file(&file, &picture)?;
            }
            if with_mods {
                out.tree("mods", &profiles::mods_dir(data_dir, name))?;
            }
        }
        let files = out.files;
        out.zip.finish().context("Finishing the ZIP file")?;
        Ok((saves, files))
    })();
    let (saves, files) = match written {
        Ok(counts) => counts,
        Err(error) => {
            let _ = fs::remove_file(&staged);
            return Err(error);
        }
    };
    if to.exists() {
        fs::remove_file(to).with_context(|| format!("Replacing {}", to.display()))?;
    }
    fs::rename(&staged, to).with_context(|| format!("Saving {}", to.display()))?;
    let what = match kind {
        Kind::Saves => format!("{saves} save files"),
        Kind::Full if with_mods => format!("the full profile with mods ({files} files)"),
        Kind::Full => format!("the full profile ({files} files)"),
    };
    Ok(format!("Exported {what} to {}.", to.display()))
}

/// A ZIP entry's path as plain folder names, or `None` for one that is
/// absolute or climbs out (`..`), which an import never writes.
fn parts(name: &str) -> Option<Vec<String>> {
    let path = Path::new(name);
    let mut out = Vec::new();
    for part in path.components() {
        match part {
            Component::Normal(part) => out.push(part.to_str()?.to_owned()),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!out.is_empty()).then_some(out)
}

/// The game's first saves folder level: a 16-digit hex user id.
fn is_user_folder(part: &str) -> bool {
    part.len() == 16 && part.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Where a ZIP entry goes in the new profile.
#[derive(Debug, PartialEq)]
enum Target {
    Saves(Vec<String>),
    Settings,
    Storage(Vec<String>),
    Mods(Vec<String>),
    Meta,
    Picture,
}

/// Sorts the ZIP's files (`(index, parts)`) into what the import writes.
/// With a manifest, its folder is the export's root; without one, the
/// files are saves, starting at the first `0009…` user folder.
fn plan(entries: &[(usize, Vec<String>)], kind: Kind, root: &[String]) -> Vec<(usize, Target)> {
    let mut out = Vec::new();
    for (index, parts) in entries {
        if kind == Kind::Saves && root.is_empty() {
            // Saves zipped by the player: from the user folder on.
            if let Some(at) = parts.iter().position(|p| is_user_folder(p)) {
                if at + 1 < parts.len() {
                    out.push((*index, Target::Saves(parts[at..].to_vec())));
                }
            }
            continue;
        }
        let Some(rest) = parts.strip_prefix(root) else {
            continue;
        };
        let target = match rest {
            [first, more @ ..] if first == "saves" && !more.is_empty() => {
                Target::Saves(more.to_vec())
            }
            _ if kind == Kind::Saves => continue,
            [file] if file == "settings.ini" => Target::Settings,
            [file] if file == "profile.json" => Target::Meta,
            [file]
                if Path::new(file)
                    .file_stem()
                    .is_some_and(|s| s == profiles::PICTURE_STEM) =>
            {
                Target::Picture
            }
            [first, more @ ..] if first == "storage" && !more.is_empty() => {
                Target::Storage(more.to_vec())
            }
            [first, more @ ..] if first == "mods" && !more.is_empty() => {
                Target::Mods(more.to_vec())
            }
            _ => continue,
        };
        out.push((*index, target));
    }
    out
}

fn read_entry(archive: &mut ZipArchive<File>, index: usize, limit: u64) -> Result<Vec<u8>> {
    let mut entry = archive.by_index(index).context("Reading the ZIP file")?;
    let name = entry.name().to_owned();
    ensure!(entry.size() <= limit, "{name} in the ZIP file is too large");
    let mut bytes = Vec::with_capacity(entry.size() as usize);
    entry
        .by_ref()
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .with_context(|| format!("Unpacking {name}"))?;
    ensure!(
        bytes.len() as u64 <= limit,
        "{name} in the ZIP file is too large"
    );
    Ok(bytes)
}

fn write_under(dir: &Path, parts: &[String], bytes: &[u8]) -> Result<()> {
    let path = parts
        .iter()
        .fold(dir.to_owned(), |path, part| path.join(part));
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&path, bytes).with_context(|| format!("Writing {}", path.display()))
}

/// Reads the ZIP file `from` into a new profile. Its name is the exported
/// profile's (or the file's), made free with a number if it is taken.
pub fn import(data_dir: &Path, from: &Path) -> Result<Imported> {
    let file = File::open(from).with_context(|| format!("Opening {}", from.display()))?;
    let mut archive = ZipArchive::new(file).context("That file is not a ZIP file")?;
    ensure!(
        archive.len() <= MAX_ENTRIES,
        "The ZIP file has too many files"
    );

    let mut entries = Vec::new();
    let mut total = 0u64;
    let mut manifest_at = None;
    for index in 0..archive.len() {
        let entry = archive
            .by_index_raw(index)
            .context("Reading the ZIP file")?;
        if entry.is_dir() {
            continue;
        }
        let Some(parts) = parts(entry.name()) else {
            continue;
        };
        total = total.saturating_add(entry.size());
        if parts.last().is_some_and(|p| p == MANIFEST)
            && manifest_at
                .as_ref()
                .is_none_or(|(_, at): &(usize, Vec<String>)| parts.len() < at.len())
        {
            manifest_at = Some((index, parts.clone()));
        }
        entries.push((index, parts));
    }
    ensure!(
        total <= MAX_TOTAL,
        "The ZIP file unpacks to more than {} GB",
        MAX_TOTAL >> 30
    );

    let (manifest, root) = match manifest_at {
        Some((index, parts)) => {
            let bytes = read_entry(&mut archive, index, MAX_SMALL)?;
            let manifest: Manifest = serde_json::from_slice(&bytes)
                .ok()
                .filter(|m: &Manifest| m.format == FORMAT)
                .context("The ZIP file's vodka-profile.json is damaged")?;
            ensure!(
                manifest.version <= 1,
                "This export is from a newer VODKA: update the launcher to import it"
            );
            (Some(manifest), parts[..parts.len() - 1].to_vec())
        }
        None => (None, Vec::new()),
    };
    let kind = manifest.as_ref().map_or(Kind::Saves, |m| m.kind);
    let planned = plan(&entries, kind, &root);
    ensure!(
        planned.iter().any(|(_, t)| matches!(t, Target::Saves(_))) || kind == Kind::Full,
        "No game saves found in the ZIP file"
    );

    let base = manifest
        .as_ref()
        .map(|m| match m.name.trim() {
            // The default profile's name is not one a profile can have.
            "" => "Default copy".to_owned(),
            name => name.to_owned(),
        })
        .filter(|n| profiles::check_name(n).is_ok())
        .or_else(|| {
            from.file_stem()
                .map(|s| s.to_string_lossy().trim().to_owned())
                .filter(|n| profiles::check_name(n).is_ok())
        })
        .unwrap_or_else(|| "Imported".to_owned());
    let name = profiles::create(data_dir, &profiles::free_name(data_dir, &base), None)?;

    let unpacked = (|| -> Result<(u64, u64)> {
        let (mut saves, mut mods) = (0, 0);
        let mut meta = None;
        for (index, target) in planned {
            let limit = match target {
                Target::Settings | Target::Meta => MAX_SMALL,
                Target::Picture => profiles::MAX_PICTURE,
                _ => MAX_TOTAL,
            };
            let bytes = read_entry(&mut archive, index, limit)?;
            match target {
                Target::Saves(parts) => {
                    write_under(&profiles::saves_dir(data_dir, &name), &parts, &bytes)?;
                    saves += 1;
                }
                Target::Storage(parts) => {
                    write_under(&profiles::storage_dir(data_dir, &name), &parts, &bytes)?
                }
                Target::Mods(parts) => {
                    write_under(&profiles::mods_dir(data_dir, &name), &parts, &bytes)?;
                    mods += 1;
                }
                Target::Settings => {
                    // Only text: the game reads it as an `.ini` file.
                    if let Ok(text) = String::from_utf8(bytes) {
                        settings::atomic_write(&settings::path(data_dir, &name), text.as_bytes())?;
                    }
                }
                Target::Meta => {
                    // Kept only through its known fields, checked.
                    if let Ok(read) = serde_json::from_slice::<profiles::Meta>(&bytes) {
                        meta = Some(profiles::Meta {
                            icon: profiles::check_id(&read.icon).unwrap_or_default(),
                            color: profiles::check_id(&read.color).unwrap_or_default(),
                            ..read
                        });
                    }
                }
                Target::Picture => {
                    if let Some((ext, _)) = profiles::image_kind(&bytes) {
                        let dir = profiles::meta_dir(data_dir, &name);
                        fs::create_dir_all(&dir)?;
                        fs::write(
                            dir.join(format!("{}.{ext}", profiles::PICTURE_STEM)),
                            &bytes,
                        )?;
                    }
                }
            }
        }
        if let Some(meta) = meta {
            profiles::write_meta(data_dir, &name, &meta)?;
        }
        Ok((saves, mods))
    })();
    let (saves, mods) = match unpacked {
        Ok(counts) => counts,
        Err(error) => {
            let _ = fs::remove_dir_all(profiles::profiles_dir(data_dir).join(&name));
            return Err(error);
        }
    };
    let what = match kind {
        Kind::Saves => format!("{saves} save files"),
        Kind::Full => "the saves, settings and in-game options".to_owned(),
    };
    let mut message = format!("Imported {what} into the new profile {name}.");
    if mods > 0 {
        message.push_str(&format!(
            " It came with {mods} mod files: only play it if you trust where the ZIP came from."
        ));
    }
    if kind == Kind::Full && saves == 0 {
        message.push_str(" The export had no saves.");
    }
    Ok(Imported {
        name,
        kind,
        saves,
        mods,
        message,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3];

    fn save_file(data: &Path, profile: &str, slot: &str) -> PathBuf {
        profiles::saves_dir(data, profile)
            .join("0009000000000001")
            .join("00000000-0000-0000-0000-00007952987a")
            .join(slot)
            .join("v2")
            .join("0")
    }

    fn put(path: &Path, bytes: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    /// A data folder whose `Main` profile has a save, settings, in-game
    /// options, a look, a picture and a mod.
    fn sample() -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        profiles::create(&data, "Main", None).unwrap();
        put(&save_file(&data, "Main", "SARC0001~aa"), b"story");
        put(&settings::path(&data, "Main"), b"frame_rate = 60\n");
        put(
            &profiles::storage_dir(&data, "Main")
                .join("settings")
                .join("settings.xml"),
            b"<gamma value=\"40\" />",
        );
        profiles::set_look(&data, "Main", "car", "pink").unwrap();
        put(&profiles::meta_dir(&data, "Main").join("picture.png"), PNG);
        put(
            &profiles::mods_dir(&data, "Main").join("trainer.asi"),
            b"MZ",
        );
        (dir, data)
    }

    fn zip_with(path: &Path, files: &[(&str, &[u8])]) {
        let mut zip = ZipWriter::new(File::create(path).unwrap());
        for (name, bytes) in files {
            zip.start_file(*name, SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn a_full_export_brings_everything_back_as_a_new_profile() {
        let (dir, data) = sample();
        let zip = dir.path().join("main.zip");
        let message = export(&data, "Main", Kind::Full, true, &zip).unwrap();
        assert!(message.contains("with mods"), "{message}");

        let imported = import(&data, &zip).unwrap();
        assert_eq!(
            imported.name, "Main 2",
            "the old profile is never overwritten"
        );
        assert_eq!(
            (imported.kind, imported.saves, imported.mods),
            (Kind::Full, 1, 1)
        );
        assert!(imported.message.contains("trust"), "{}", imported.message);
        let name = &imported.name;
        assert_eq!(
            fs::read(save_file(&data, name, "SARC0001~aa")).unwrap(),
            b"story"
        );
        assert_eq!(
            fs::read_to_string(settings::path(&data, name)).unwrap(),
            "frame_rate = 60\n"
        );
        assert_eq!(
            fs::read(
                profiles::storage_dir(&data, name)
                    .join("settings")
                    .join("settings.xml")
            )
            .unwrap(),
            b"<gamma value=\"40\" />"
        );
        let meta = profiles::read_meta(&data, name);
        assert_eq!((meta.icon.as_str(), meta.color.as_str()), ("car", "pink"));
        assert_eq!(
            fs::read(profiles::meta_dir(&data, name).join("picture.png")).unwrap(),
            PNG
        );
        assert!(
            profiles::mods_dir(&data, name)
                .join("trainer.asi")
                .is_file()
        );
    }

    #[test]
    fn a_saves_export_holds_only_saves() {
        let (dir, data) = sample();
        let zip = dir.path().join("saves.zip");
        export(&data, "Main", Kind::Saves, true, &zip).unwrap();
        let mut archive = ZipArchive::new(File::open(&zip).unwrap()).unwrap();
        let names: Vec<String> = (0..archive.len())
            .map(|i| archive.by_index(i).unwrap().name().to_owned())
            .collect();
        assert_eq!(
            names,
            [
                MANIFEST,
                "saves/0009000000000001/00000000-0000-0000-0000-00007952987a/SARC0001~aa/v2/0"
            ]
        );
        let imported = import(&data, &zip).unwrap();
        assert_eq!(
            (imported.kind, imported.saves, imported.mods),
            (Kind::Saves, 1, 0)
        );
        assert!(!settings::path(&data, &imported.name).exists());
        assert!(!profiles::mods_dir(&data, &imported.name).exists());
    }

    #[test]
    fn mods_stay_out_of_a_full_export_unless_asked() {
        let (dir, data) = sample();
        let zip = dir.path().join("full.zip");
        export(&data, "Main", Kind::Full, false, &zip).unwrap();
        let imported = import(&data, &zip).unwrap();
        assert_eq!(imported.mods, 0);
        assert!(!profiles::mods_dir(&data, &imported.name).exists());
        assert!(profiles::storage_dir(&data, &imported.name).is_dir());
    }

    #[test]
    fn saves_zipped_by_hand_are_found_wherever_they_start() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let id = "00000000-0000-0000-0000-00007952987a";
        for (file, prefix) in [
            ("plain.zip", ""),
            ("folder.zip", "My GTA saves/7952987A/saves/"),
        ] {
            let zip = dir.path().join(file);
            let slot = format!("{prefix}0009000000000001/{id}/SARC0002~bb/v2/0");
            zip_with(
                &zip,
                &[(slot.as_str(), b"story".as_slice()), ("readme.txt", b"hi")],
            );
            let imported = import(&data, &zip).unwrap();
            assert_eq!(imported.saves, 1, "{file}");
            assert_eq!(
                fs::read(save_file(&data, &imported.name, "SARC0002~bb")).unwrap(),
                b"story"
            );
        }
        assert!(profiles::exists(&data, "plain") && profiles::exists(&data, "folder"));
    }

    #[test]
    fn bad_zips_are_refused_and_leave_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("data");
        let zip = dir.path().join("bad.zip");

        zip_with(&zip, &[("readme.txt", b"no saves")]);
        assert!(
            import(&data, &zip)
                .unwrap_err()
                .to_string()
                .contains("No game saves")
        );

        fs::write(&zip, b"not a zip").unwrap();
        assert!(import(&data, &zip).is_err());

        let newer = br#"{"format":"vodka-profile","version":9,"kind":"full"}"#;
        zip_with(&zip, &[(MANIFEST, newer.as_slice())]);
        assert!(
            import(&data, &zip)
                .unwrap_err()
                .to_string()
                .contains("newer")
        );

        // Paths that climb out, absolute ones and odd files are skipped.
        let manifest = br#"{"format":"vodka-profile","version":1,"kind":"full","name":"Evil"}"#;
        zip_with(
            &zip,
            &[
                (MANIFEST, manifest.as_slice()),
                ("saves/../../escape.txt", b"x"),
                ("/abs.txt", b"x"),
                ("mods/../../../vodka.exe", b"x"),
                ("run.bat", b"x"),
                ("picture.png", b"not an image"),
                ("profile.json", br#"{"icon":"../x","color":"pink"}"#),
                ("saves/0009000000000001/a/SARC0003~cc/v2/0", b"ok"),
            ],
        );
        let imported = import(&data, &zip).unwrap();
        assert_eq!((imported.name.as_str(), imported.saves), ("Evil", 1));
        assert!(!dir.path().join("escape.txt").exists() && !data.join("escape.txt").exists());
        let folder = profiles::meta_dir(&data, "Evil");
        assert!(!folder.join("run.bat").exists() && !folder.join("picture.png").exists());
        let meta = profiles::read_meta(&data, "Evil");
        assert_eq!((meta.icon.as_str(), meta.color.as_str()), ("", "pink"));
        assert_eq!(profiles::list(&data).len(), 2, "only Default and Evil");
    }

    #[test]
    fn the_default_profile_exports_too() {
        let (dir, data) = sample();
        put(&save_file(&data, "", "SARC0009~dd"), b"default story");
        put(
            &profiles::storage_dir(&data, "")
                .join("settings")
                .join("settings.xml"),
            b"<gamma value=\"15\" />",
        );
        let zip = dir.path().join("Default.zip");
        export(&data, "", Kind::Full, false, &zip).unwrap();
        let imported = import(&data, &zip).unwrap();
        assert_eq!(
            imported.name, "Default copy",
            "default cannot be a profile name"
        );
        assert_eq!(
            profiles::read_meta(&data, &imported.name).icon,
            "palm",
            "the copy keeps the look"
        );
        assert_eq!(
            fs::read(save_file(&data, &imported.name, "SARC0009~dd")).unwrap(),
            b"default story"
        );
    }
}
