//! The settings file, `settings.toml` in the platform's settings folder
//! (see [`crate::dirs`]).

use std::path::PathBuf;

use blinzel_core::settings::Settings;

pub fn path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("settings.toml"))
}

/// The per-user settings folder.
#[cfg(not(test))]
pub(crate) fn config_dir() -> Option<PathBuf> {
    crate::dirs::config()
}

/// Unit tests never touch the real settings file: the folder is the one
/// this thread set in [`TEST_CONFIG_DIR`] (the test harness's temp folder),
/// or none.
#[cfg(test)]
pub(crate) fn config_dir() -> Option<PathBuf> {
    TEST_CONFIG_DIR.with(|d| d.borrow().clone())
}

#[cfg(test)]
thread_local! {
    pub(crate) static TEST_CONFIG_DIR: std::cell::RefCell<Option<PathBuf>> =
        const { std::cell::RefCell::new(None) };
}

/// Loads settings (defaults if missing or unreadable; never fails).
pub fn load() -> Settings {
    path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| Settings::parse(&t))
        .unwrap_or_default()
}

pub fn save(s: &Settings) {
    if let Some(p) = path() {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        // Through a file beside it that takes its place: the updater's
        // thread and other instances read the file while it is saved, and a
        // crash or a full disk leaves the old settings. A link stays one.
        let p = std::fs::canonicalize(&p).unwrap_or(p);
        let tmp = p.with_extension(format!("{}.tmp", std::process::id()));
        let written = std::fs::write(&tmp, s.to_text());
        if written.and_then(|()| std::fs::rename(&tmp, &p)).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::TempDir;

    fn in_config_dir<T>(dir: Option<PathBuf>, f: impl FnOnce() -> T) -> T {
        TEST_CONFIG_DIR.with(|d| *d.borrow_mut() = dir);
        let r = f();
        TEST_CONFIG_DIR.with(|d| *d.borrow_mut() = None);
        r
    }

    #[test]
    fn a_missing_or_unreadable_file_loads_the_defaults() {
        let tmp = TempDir::new();
        let dir = tmp.path().join("config");
        // No folder at all, an empty folder, no file.
        assert_eq!(in_config_dir(None, load), Settings::default());
        assert_eq!(in_config_dir(Some(dir.clone()), load), Settings::default());
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(in_config_dir(Some(dir.clone()), load), Settings::default());
        // Not UTF-8, and a folder where the file should be.
        std::fs::write(dir.join("settings.toml"), b"filmstrip = true\n\xff\xfe").unwrap();
        assert_eq!(in_config_dir(Some(dir.clone()), load), Settings::default());
        std::fs::remove_file(dir.join("settings.toml")).unwrap();
        std::fs::create_dir(dir.join("settings.toml")).unwrap();
        assert_eq!(in_config_dir(Some(dir.clone()), load), Settings::default());
        // A readable file does apply (the checks above are not vacuous).
        let other = tmp.path().join("other");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("settings.toml"), "filmstrip = true\n").unwrap();
        assert!(in_config_dir(Some(other), load).filmstrip);
    }

    /// The file is replaced as a whole: a program that reads it during a
    /// save, or a crash in the middle of one, never sees half of it.
    #[test]
    fn a_save_replaces_the_file_as_a_whole() {
        use std::io::Read as _;
        let tmp = TempDir::new();
        let dir = tmp.path().join("config");
        let old = Settings {
            filmstrip: true,
            ..Settings::default()
        };
        in_config_dir(Some(dir.clone()), || save(&old));
        let mut reader = std::fs::File::open(dir.join("settings.toml")).unwrap();
        in_config_dir(Some(dir.clone()), || save(&Settings::default()));
        let mut seen = String::new();
        reader.read_to_string(&mut seen).unwrap();
        assert_eq!(seen, old.to_text());
        assert_eq!(in_config_dir(Some(dir.clone()), load), Settings::default());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "no leftovers");
    }

    /// A settings file that is a link (a dotfiles folder) stays one.
    #[cfg(unix)]
    #[test]
    fn a_linked_settings_file_stays_a_link() {
        let tmp = TempDir::new();
        let (dir, real) = (tmp.path().join("config"), tmp.path().join("real.toml"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&real, "").unwrap();
        std::os::unix::fs::symlink(&real, dir.join("settings.toml")).unwrap();
        let s = Settings {
            filmstrip: true,
            ..Settings::default()
        };
        in_config_dir(Some(dir.clone()), || save(&s));
        assert!(dir.join("settings.toml").is_symlink());
        assert_eq!(std::fs::read_to_string(&real).unwrap(), s.to_text());
    }
}
