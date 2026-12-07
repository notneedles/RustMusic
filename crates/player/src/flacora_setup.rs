//! Flacora's data folder, made ready before Flacora loads it: the standalone Flacora's data
//! copied in on the first start, settings that put downloads in RustMusic's music folder, and
//! the extensions that come with RustMusic, each installed once.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use flacora::output::{Folders, Layout};
use flacora::store::{self, Paths, Settings};

/// The extension packages built into the program: each file name with its bytes.
pub type BundledExtensions = &'static [(&'static str, &'static [u8])];

/// Flacora's settings file in its data folder (`store::Paths` keeps its name private).
const SETTINGS_FILE: &str = "settings.json";
/// Flacora's lock file: never copied, a copy would only be a stale file.
const LOCK_FILE: &str = ".flacora.lock";
/// The bundled packages already offered, by file name, so that an extension removed by hand
/// is not installed again at the next start.
const OFFERED_FILE: &str = "bundled-extensions.json";

/// What [`prepare`] works on.
#[derive(Debug, Clone)]
pub struct Setup {
    /// Flacora's data folder.
    pub home: PathBuf,
    /// The standalone Flacora's data folder, copied into `home` when `home` does not exist.
    pub import: Option<PathBuf>,
    /// The packages to install once each.
    pub bundled: BundledExtensions,
    /// RustMusic's music folder, where downloads go by default.
    pub music_folder: Option<PathBuf>,
}

/// Copies the standalone Flacora's data into `home` when `home` does not exist yet, writes
/// settings that put downloads in RustMusic's music folder when there are none, then installs
/// the bundled packages that were never offered, except those whose extension is already
/// installed. Each failure is logged and the rest goes on: Flacora then starts with what is
/// there.
pub fn prepare(setup: &Setup) {
    if let Some(import) = &setup.import {
        import_folder(import, &setup.home);
    }
    let paths = Paths {
        root: setup.home.clone(),
    };
    write_default_settings(&paths, setup.music_folder.as_deref());
    install_bundled(&paths, setup.bundled);
}

/// Copies `from` to `to` when `to` does not exist: into a hidden folder next to it first, so
/// that a copy cut short is never taken for Flacora's data.
fn import_folder(from: &Path, to: &Path) {
    if to.exists() || !from.is_dir() || from == to {
        return;
    }
    let Some(parent) = to.parent() else {
        return;
    };
    let partial = parent.join(".flacora-import");
    let _ = fs::remove_dir_all(&partial);
    let result = fs::create_dir_all(parent)
        .and_then(|()| copy_folder(from, &partial))
        .and_then(|()| fs::rename(&partial, to));
    match result {
        Ok(()) => log::info!(
            "copied Flacora's data from {} to {}",
            from.display(),
            to.display()
        ),
        Err(error) => {
            let _ = fs::remove_dir_all(&partial);
            log::warn!(
                "cannot copy Flacora's data from {}: {error}",
                from.display()
            );
        }
    }
}

/// Copies a folder and everything in it, except Flacora's lock file and the folders of
/// installs that were cut short.
fn copy_folder(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        if name == LOCK_FILE || name.to_string_lossy().starts_with(".import-") {
            continue;
        }
        let kind = entry.file_type()?;
        let target = to.join(&name);
        if kind.is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &target)?;
        } else if kind.is_symlink() {
            copy_link(&entry.path(), &target)?;
        }
    }
    Ok(())
}

/// A symbolic link stays a link (the app bundles of macOS helpers are full of them).
#[cfg(unix)]
fn copy_link(from: &Path, to: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(fs::read_link(from)?, to)
}

/// Links are left out on Windows, where Flacora makes none.
#[cfg(not(unix))]
fn copy_link(_from: &Path, _to: &Path) -> io::Result<()> {
    Ok(())
}

/// Settings that put downloads in RustMusic's music folder ("Use RustMusic's Music Folder"
/// on), written only when Flacora has no settings yet. Without a music folder, downloads go
/// to Flacora's usual folder until one is chosen.
fn write_default_settings(paths: &Paths, music_folder: Option<&Path>) {
    if paths.root.join(SETTINGS_FILE).exists() {
        return;
    }
    let mut settings = Settings {
        use_music_folder: true,
        // A folder per artist with a folder per album in it, as a music folder is kept.
        layout: Layout {
            folders: Folders::ArtistAlbum,
            ..Layout::default()
        },
        ..Settings::default()
    };
    if let Some(folder) = music_folder {
        settings.output = folder.to_path_buf();
    }
    if let Err(error) = store::save_settings(paths, &settings) {
        log::warn!("cannot write Flacora's first settings: {error}");
    }
}

/// Installs each bundled package that was never offered, unless its extension is installed
/// already (never an older version over a newer one), and remembers it as offered.
fn install_bundled(paths: &Paths, bundled: BundledExtensions) {
    if bundled.is_empty() {
        return;
    }
    let offered_file = paths.root.join(OFFERED_FILE);
    let mut offered: BTreeSet<String> = fs::read_to_string(&offered_file)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let installed: BTreeSet<String> = store::load_installed(paths)
        .into_iter()
        .map(|installed| installed.manifest.id)
        .collect();
    let mut changed = false;
    for (name, bytes) in bundled {
        if !offered.insert((*name).to_owned()) {
            continue;
        }
        changed = true;
        if package_id(name).is_some_and(|id| installed.contains(id)) {
            continue;
        }
        match install_package(paths, name, bytes) {
            Ok(()) => log::info!("installed the bundled extension {name}"),
            Err(error) => log::warn!("cannot install the bundled extension {name}: {error}"),
        }
    }
    if changed {
        let written = serde_json::to_string_pretty(&offered)
            .map_err(io::Error::other)
            .and_then(|text| fs::write(&offered_file, text));
        if let Err(error) = written {
            log::warn!("cannot write {}: {error}", offered_file.display());
        }
    }
}

/// Writes the package to a hidden folder in Flacora's data folder and installs it from there.
fn install_package(paths: &Paths, name: &str, bytes: &[u8]) -> Result<(), String> {
    fs::create_dir_all(&paths.root).map_err(|error| error.to_string())?;
    let folder = tempfile::Builder::new()
        .prefix(".bundled-")
        .tempdir_in(&paths.root)
        .map_err(|error| error.to_string())?;
    let file = folder.path().join(name);
    fs::write(&file, bytes).map_err(|error| error.to_string())?;
    store::install_file(paths, &file, |_| true).map(|_| ())
}

/// The extension a package file is named after: `tidal-web-1.0.3.fext` holds `tidal-web`.
fn package_id(name: &str) -> Option<&str> {
    let stem = name.strip_suffix(".fext")?;
    let (id, version) = stem.rsplit_once('-')?;
    version
        .starts_with(|character: char| character.is_ascii_digit())
        .then_some(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(home: &Path) -> Setup {
        Setup {
            home: home.to_path_buf(),
            import: None,
            bundled: &[],
            music_folder: None,
        }
    }

    #[test]
    fn package_files_are_named_after_their_extension() {
        assert_eq!(package_id("tidal-web-1.0.3.fext"), Some("tidal-web"));
        assert_eq!(package_id("cyan-dl-1.0.2.fext"), Some("cyan-dl"));
        assert_eq!(package_id("zarz-1.0.0.fext"), Some("zarz"));
        assert_eq!(package_id("notes.txt"), None);
        assert_eq!(package_id("no-version.fext"), None);
    }

    #[test]
    fn the_first_start_copies_the_standalone_flacora_data() {
        let work = tempfile::tempdir().unwrap();
        let old = work.path().join("Flacora");
        fs::create_dir_all(old.join("extensions/tidal-web")).unwrap();
        fs::write(old.join("extensions/tidal-web/extension.json"), "{}").unwrap();
        fs::write(old.join("history.json"), "[]").unwrap();
        fs::write(old.join(LOCK_FILE), "").unwrap();
        fs::create_dir_all(old.join("extensions/.import-cut-short")).unwrap();
        let home = work.path().join("RustMusic/flacora");

        // The copy alone: saving settings afterwards makes a lock file of Flacora's own.
        import_folder(&old, &home);

        assert!(home.join("extensions/tidal-web/extension.json").is_file());
        assert!(home.join("history.json").is_file());
        assert!(!home.join(LOCK_FILE).exists());
        assert!(!home.join("extensions/.import-cut-short").exists());
        assert!(!work.path().join("RustMusic/.flacora-import").exists());
        assert!(old.join("history.json").is_file(), "the original stays");
    }

    #[test]
    fn nothing_is_copied_once_rustmusic_has_flacora_data() {
        let work = tempfile::tempdir().unwrap();
        let old = work.path().join("Flacora");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("history.json"), "[]").unwrap();
        // Not `flacora`: Windows and macOS take it for the same folder as `Flacora`.
        let home = work.path().join("rustmusic-flacora");
        fs::create_dir_all(&home).unwrap();

        prepare(&Setup {
            import: Some(old),
            ..setup(&home)
        });

        assert!(!home.join("history.json").exists());
    }

    #[test]
    fn downloads_go_to_the_music_folder_by_default() {
        let work = tempfile::tempdir().unwrap();
        let home = work.path().join("flacora");
        let music = work.path().join("Music");

        prepare(&Setup {
            music_folder: Some(music.clone()),
            ..setup(&home)
        });

        let settings = store::load_settings(&Paths { root: home });
        assert!(settings.use_music_folder);
        assert_eq!(settings.output, music);
        // And into a folder per artist and album.
        assert_eq!(settings.layout.folders, Folders::ArtistAlbum);
    }

    #[test]
    fn settings_that_exist_are_kept() {
        let work = tempfile::tempdir().unwrap();
        let paths = Paths {
            root: work.path().join("flacora"),
        };
        let mine = Settings {
            output: work.path().join("Elsewhere"),
            ..Settings::default()
        };
        store::save_settings(&paths, &mine).unwrap();

        prepare(&Setup {
            music_folder: Some(work.path().join("Music")),
            ..setup(&paths.root)
        });

        let settings = store::load_settings(&paths);
        assert!(!settings.use_music_folder);
        assert_eq!(settings.output, work.path().join("Elsewhere"));
    }

    #[test]
    fn each_bundled_package_is_offered_once() {
        let work = tempfile::tempdir().unwrap();
        let home = work.path().join("flacora");
        let bundled: BundledExtensions = &[("broken-1.0.0.fext", b"not a package")];

        prepare(&Setup {
            bundled,
            ..setup(&home)
        });

        let offered: BTreeSet<String> =
            serde_json::from_str(&fs::read_to_string(home.join(OFFERED_FILE)).unwrap()).unwrap();
        assert!(offered.contains("broken-1.0.0.fext"));
        assert!(store::load_installed(&Paths { root: home.clone() }).is_empty());
        // No folder of the attempt is left behind.
        let leftovers: Vec<_> = fs::read_dir(&home)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().starts_with(".bundled-"))
            .collect();
        assert!(leftovers.is_empty());
    }

    /// Every package of `vendor/extensions` installs on this system. Slow (it unpacks them
    /// all): `cargo test -p rustmusic --lib every_bundled_package -- --ignored`.
    #[test]
    #[ignore = "unpacks every bundled package"]
    fn every_bundled_package_installs_here() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/extensions");
        let mut packages: Vec<(&'static str, &'static [u8])> = Vec::new();
        for entry in fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path
                .extension()
                .is_some_and(|extension| extension == "fext")
            {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                let bytes = fs::read(&path).unwrap();
                packages.push((
                    Box::leak(name.into_boxed_str()),
                    Box::leak(bytes.into_boxed_slice()),
                ));
            }
        }
        let bundled: BundledExtensions = Box::leak(packages.into_boxed_slice());
        let work = tempfile::tempdir().unwrap();
        let home = work.path().join("flacora");

        prepare(&Setup {
            bundled,
            ..setup(&home)
        });

        let installed: BTreeSet<String> = store::load_installed(&Paths { root: home })
            .into_iter()
            .map(|installed| installed.manifest.id)
            .collect();
        let missing: Vec<&str> = bundled
            .iter()
            .filter_map(|(name, _)| package_id(name))
            .filter(|id| !installed.contains(*id))
            .collect();
        assert!(
            missing.is_empty(),
            "not installed: {missing:?} (installed: {installed:?})"
        );
    }

    /// One of the packages that come with RustMusic, installed as the first start does it.
    #[test]
    fn a_bundled_package_is_installed() {
        let package = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../vendor/extensions/musicbrainz-1.0.1.fext");
        let bytes: &'static [u8] = Box::leak(fs::read(&package).unwrap().into_boxed_slice());
        let bundled: BundledExtensions =
            Box::leak(vec![("musicbrainz-1.0.1.fext", bytes)].into_boxed_slice());
        let work = tempfile::tempdir().unwrap();
        let home = work.path().join("flacora");

        prepare(&Setup {
            bundled,
            ..setup(&home)
        });

        let installed = store::load_installed(&Paths { root: home.clone() });
        assert_eq!(
            installed
                .iter()
                .map(|installed| installed.manifest.id.as_str())
                .collect::<Vec<_>>(),
            ["musicbrainz"]
        );

        // Removed by hand: not installed again.
        fs::remove_dir_all(home.join("extensions/musicbrainz")).unwrap();
        prepare(&Setup {
            bundled,
            ..setup(&home)
        });
        assert!(store::load_installed(&Paths { root: home }).is_empty());
    }
}
