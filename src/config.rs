use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
};
use windows_sys::Win32::Storage::FileSystem::{
    MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Free,
    Follow,
    Stay,
    Quiet,
}

impl Mode {
    pub const ALL: [Self; 4] = [Self::Free, Self::Follow, Self::Stay, Self::Quiet];
    pub fn label(self) -> &'static str {
        match self {
            Self::Free => "自由",
            Self::Follow => "跟随",
            Self::Stay => "陪伴",
            Self::Quiet => "勿扰",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub version: u32,
    pub mode: Mode,
    pub previous_mode: Mode,
    pub zoom: u16,
    pub opacity: u8,
    pub activity: u8,
    pub sleep_minutes: u8,
    pub topmost: bool,
    pub hide_fullscreen: bool,
    pub audio: bool,
    pub volume: u8,
    pub shortcut: bool,
    // Screen-space foot position, never a pointer history.
    pub location: Option<[i32; 2]>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 1,
            mode: Mode::Free,
            previous_mode: Mode::Free,
            zoom: 100,
            opacity: 100,
            activity: 2,
            sleep_minutes: 3,
            topmost: true,
            hide_fullscreen: true,
            audio: false,
            volume: 40,
            shortcut: false,
            location: None,
        }
    }
}

impl Settings {
    pub fn select(&mut self, mode: Mode) {
        if mode == Mode::Quiet && self.mode != Mode::Quiet {
            self.previous_mode = self.mode;
        }
        self.mode = mode;
    }
    pub fn restore(&mut self) {
        if self.mode == Mode::Quiet {
            self.mode = self.previous_mode;
        }
    }
    pub fn checked(mut self) -> Self {
        self.zoom = self.zoom.clamp(50, 300);
        self.opacity = self.opacity.clamp(30, 100);
        self.activity = self.activity.clamp(1, 3);
        self.volume = self.volume.min(100);
        self.sleep_minutes = self.sleep_minutes.clamp(1, 30);
        if self.previous_mode == Mode::Quiet {
            self.previous_mode = Mode::Free;
        }
        self.version = 1;
        self
    }
}

pub fn directory() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("DePet")
}

pub struct Store {
    path: PathBuf,
    saved: Option<Settings>,
    read_only: bool,
}

impl Store {
    pub fn load(dir: &Path) -> (Self, Settings) {
        let path = dir.join("settings.json");
        let mut store = Self {
            path,
            saved: None,
            read_only: false,
        };
        let data = match fs::metadata(&store.path) {
            Ok(meta) if meta.len() > 1024 * 1024 => {
                // A settings file is normally a few hundred bytes. Treat an
                // unexpectedly large file as foreign rather than replacing it.
                store.read_only = true;
                return (store, Settings::default());
            }
            Ok(_) => fs::read(&store.path),
            Err(error) => Err(error),
        };
        if let Ok(bytes) = data {
            // A future schema must not be downgraded or overwritten.
            if serde_json::from_slice::<serde_json::Value>(&bytes)
                .ok()
                .and_then(|v| v.get("version").and_then(|x| x.as_u64()))
                .is_some_and(|x| x > 1)
            {
                store.read_only = true;
            } else if let Ok(settings) = serde_json::from_slice::<Settings>(&bytes) {
                store.saved = Some(settings);
                return (store, settings.checked());
            } else {
                let millis = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis();
                store.read_only = fs::rename(
                    &store.path,
                    dir.join(format!("settings.broken-{millis}.json")),
                )
                .is_err();
            }
        } else if let Err(error) = data
            && error.kind() != io::ErrorKind::NotFound
        {
            store.read_only = true;
        }
        (store, Settings::default())
    }

    pub fn save(&mut self, settings: Settings) -> io::Result<()> {
        if self.saved == Some(settings) {
            return Ok(());
        }
        if self.read_only {
            return Err(io::Error::other("settings file is read-only or newer"));
        }
        let dir = self.path.parent().unwrap();
        fs::create_dir_all(dir)?;
        let temp = dir.join(format!("settings.{:016x}.tmp", rand::random::<u64>()));
        let bytes = serde_json::to_vec_pretty(&settings)?;
        {
            let mut file = fs::File::create_new(&temp)?;
            if let Err(e) = file.write_all(&bytes).and_then(|_| file.sync_all()) {
                drop(file);
                let _ = fs::remove_file(&temp);
                return Err(e);
            }
        }
        let wide = |path: &Path| {
            path.as_os_str()
                .encode_wide()
                .chain([0])
                .collect::<Vec<_>>()
        };
        let (from, to) = (wide(&temp), wide(&self.path));
        // Both names are NUL terminated and in the same directory.
        if unsafe {
            MoveFileExW(
                from.as_ptr(),
                to.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        } == 0
        {
            let error = io::Error::last_os_error();
            let _ = fs::remove_file(&temp);
            return Err(error);
        }
        self.saved = Some(settings);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quiet_restores_last_active_mode() {
        let mut s = Settings::default();
        for mode in Mode::ALL[..3].iter().copied() {
            s.select(mode);
            s.select(Mode::Quiet);
            s.select(Mode::Quiet);
            s.restore();
            assert_eq!(s.mode, mode);
        }
    }
    #[test]
    fn config_validation_migration_backup_and_atomic_replace() {
        let dir = std::env::temp_dir().join(format!("DePet-{:x}", rand::random::<u64>()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("settings.json");
        fs::write(&path, br#"{"version":0,"zoom":401,"location":[-50,9]}"#).unwrap();
        let (mut store, mut s) = Store::load(&dir);
        assert_eq!((s.version, s.zoom, s.location), (1, 300, Some([-50, 9])));
        s.select(Mode::Follow);
        store.save(s).unwrap();
        assert_eq!(Store::load(&dir).1, s);
        fs::write(&path, "broken").unwrap();
        let (mut store, s) = Store::load(&dir);
        assert_eq!(s, Settings::default());
        store.save(s).unwrap();
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
        fs::write(&path, br#"{"version":42}"#).unwrap();
        assert!(Store::load(&dir).0.save(s).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), r#"{"version":42}"#);
        let file = fs::File::create(&path).unwrap();
        file.set_len(1024 * 1024 + 1).unwrap();
        drop(file);
        assert!(Store::load(&dir).0.save(s).is_err());
        assert_eq!(fs::metadata(&path).unwrap().len(), 1024 * 1024 + 1);
        // A sharing violation must not be mistaken for an absent file.
        use std::os::windows::fs::OpenOptionsExt;
        fs::write(&path, "{}").unwrap();
        let lock = fs::File::options()
            .read(true)
            .share_mode(0)
            .open(&path)
            .unwrap();
        let (mut blocked, _) = Store::load(&dir);
        drop(lock);
        assert!(blocked.save(s).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), "{}");
        fs::remove_dir_all(&dir).unwrap();
    }
}
