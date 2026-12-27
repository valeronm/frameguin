//! The app's own preferences file in the user's config directory, which the
//! hidden confirmations and the tray icon's look share.

use std::path::PathBuf;
use std::{fs, io};

use gtk4::glib;

const TRAY: &str = "tray";
const COLORED: &str = "colored-icon";

/// One in-memory copy per file, since each save writes the whole file and a
/// second copy would put back what the other one last changed.
pub(crate) struct Settings {
    path: PathBuf,
    file: glib::KeyFile,
}

impl Settings {
    pub(crate) fn load() -> Self {
        Self::at(glib::user_config_dir().join("frameguin/preferences.ini"))
    }

    /// A file that is missing or unreadable holds every default.
    pub(crate) fn at(path: PathBuf) -> Self {
        let file = glib::KeyFile::new();
        let _ = file.load_from_file(&path, glib::KeyFileFlags::KEEP_COMMENTS);
        Self { path, file }
    }

    pub(crate) fn file(&self) -> &glib::KeyFile {
        &self.file
    }

    pub(crate) fn save(&self) -> io::Result<()> {
        if let Some(directory) = self.path.parent() {
            fs::create_dir_all(directory)?;
        }
        self.file.save_to_file(&self.path).map_err(io::Error::other)
    }

    /// Whether the tray shows the full-color icon rather than the symbolic
    /// one.
    pub(crate) fn colored_tray_icon(&self) -> bool {
        self.file.boolean(TRAY, COLORED).unwrap_or(false)
    }

    pub(crate) fn set_colored_tray_icon(&self, colored: bool) -> io::Result<()> {
        self.file.set_boolean(TRAY, COLORED, colored);
        self.save()
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::Settings;

    struct Config(TempDir);

    impl Config {
        fn new() -> Self {
            Self(tempfile::tempdir().unwrap())
        }

        fn load(&self) -> Settings {
            Settings::at(self.0.path().join("frameguin/preferences.ini"))
        }
    }

    #[test]
    fn the_tray_icon_is_symbolic_until_chosen_otherwise() {
        let config = Config::new();
        assert!(!config.load().colored_tray_icon());
    }

    #[test]
    fn a_colored_tray_icon_holds_in_the_next_run() {
        let config = Config::new();
        config.load().set_colored_tray_icon(true).unwrap();
        assert!(config.load().colored_tray_icon());
        config.load().set_colored_tray_icon(false).unwrap();
        assert!(!config.load().colored_tray_icon());
    }
}
