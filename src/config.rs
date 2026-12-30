use serde::{Deserialize, Serialize};
#[cfg(windows)]
use std::os::windows::ffi::OsStrExt;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
#[cfg(windows)]
use windows_sys::Win32::Storage::FileSystem::{
    MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
};

const VERSION: u32 = 2;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Appearance {
    Westie,
    #[default]
    #[serde(other)]
    Midnight,
}

impl Appearance {
    pub const ALL: [Self; 2] = [Self::Midnight, Self::Westie];

    pub fn call(self) -> &'static str {
        match self {
            Self::Midnight => "喵！",
            Self::Westie => "汪！",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Midnight => "Midnight",
            Self::Westie => "西高地",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Power {
    #[default]
    Auto,
    Smooth,
    Eco,
}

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
    pub appearance: Appearance,
    pub power: Power,
    pub previous_mode: Mode,
    pub zoom: u16,
    pub opacity: u8,
    pub activity: u8,
    pub sleep_minutes: u8,
    pub topmost: bool,
    pub hide_fullscreen: bool,
    pub explore_windows: bool,
    pub cross_screen: bool,
    pub smart_avoid: bool,
    /// Percentages from the left work-area edge, independent of DPI.
    pub activity_range: [u8; 2],
    pub exclude: bool,
    pub forbidden: [u8; 2],
    /// UTC expiry. Zero denotes a manually selected mode.
    pub quiet_until: u64,
    pub remember: bool,
    pub memory: crate::life::Memory,
    pub daily_hello: bool,
    pub rhythm: bool,
    pub mute_night: bool,
    pub night_hours: [u8; 2],
    pub timers: crate::timer::Durations,
    pub audio: bool,
    pub volume: u8,
    pub shortcut: bool,
    // Screen-space foot position, never a pointer history.
    pub location: Option<[i32; 2]>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: VERSION,
            mode: Mode::Free,
            appearance: Appearance::default(),
            power: Power::Auto,
            previous_mode: Mode::Free,
            zoom: 100,
            opacity: 100,
            activity: 2,
            sleep_minutes: 3,
            topmost: true,
            hide_fullscreen: true,
            explore_windows: false,
            cross_screen: false,
            smart_avoid: false,
            activity_range: [0, 100],
            exclude: false,
            forbidden: [40, 60],
            quiet_until: 0,
            remember: true,
            memory: Default::default(),
            daily_hello: true,
            rhythm: false,
            mute_night: false,
            night_hours: [23, 7],
            timers: Default::default(),
            audio: false,
            volume: 40,
            shortcut: false,
            location: None,
        }
    }
}

impl Settings {
    pub fn select(&mut self, mode: Mode) {
        self.quiet_until = 0;
        if mode == Mode::Quiet && self.mode != Mode::Quiet {
            self.previous_mode = self.mode;
        }
        self.mode = mode;
    }
    pub fn restore(&mut self) {
        self.quiet_until = 0;
        if self.mode == Mode::Quiet {
            self.mode = self.previous_mode;
        }
    }

    pub fn quiet_for(&mut self, minutes: u8, now: u64) {
        self.select(Mode::Quiet);
        self.quiet_until = now.saturating_add(60 * u64::from(minutes.clamp(1, 60)));
    }

    pub fn expire_quiet(&mut self, now: u64) -> bool {
        if self.mode == Mode::Quiet && self.quiet_until != 0 && self.quiet_until <= now {
            self.restore();
            return true;
        }
        false
    }

    pub fn restricted(self) -> bool {
        self.activity_range != [0, 100] || self.exclude
    }

    pub fn lanes(self) -> [[u8; 2]; 2] {
        let [a, b] = self.activity_range;
        if !self.exclude {
            return [[a, b], [b, b]];
        }
        let [c, d] = self.forbidden;
        [[a, c.clamp(a, b)], [d.clamp(a, b), b]]
    }

    pub fn has_room(self) -> bool {
        self.lanes().iter().any(|[a, b]| b - a >= 10)
    }

    pub fn checked(mut self) -> Self {
        self.zoom = self.zoom.clamp(50, 300);
        self.opacity = self.opacity.clamp(30, 100);
        self.activity = self.activity.clamp(1, 3);
        self.volume = self.volume.min(100);
        self.sleep_minutes = self.sleep_minutes.clamp(1, 30);
        self.memory.bond = self.memory.bond.min(1000);
        self.timers.validate();
        self.night_hours = self.night_hours.map(|h| h.min(23));
        if self.night_hours[0] == self.night_hours[1] {
            self.night_hours = [23, 7];
        }
        for [a, b] in [&mut self.activity_range, &mut self.forbidden] {
            *a = (*a).min(90);
            *b = (*b).clamp(*a + 10, 100);
        }
        if !self.has_room() {
            self.exclude = false;
        }
        if self.mode != Mode::Quiet {
            self.quiet_until = 0;
        }
        if self.previous_mode == Mode::Quiet {
            self.previous_mode = Mode::Free;
        }
        self.version = VERSION;
        self
    }
}

pub fn unix_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(target_os = "macos")]
pub fn directory() -> PathBuf {
    std::env::home_dir()
        .map(|home| home.join("Library/Application Support"))
        .unwrap_or_else(std::env::temp_dir)
        .join("DePet")
}

#[cfg(windows)]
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
    backup: Option<Settings>,
    backup_blocked: bool,
    pub recovered: bool,
    pub backup_failed: bool,
}

enum ConfigFile {
    Missing,
    Valid(Settings),
    Damaged,
    Protected,
}

fn read_settings(path: &Path) -> ConfigFile {
    let data = match fs::metadata(path) {
        Ok(meta) if !meta.is_file() || meta.len() > 1024 * 1024 => return ConfigFile::Protected,
        Ok(_) => fs::read(path),
        Err(error) => Err(error),
    };
    let bytes = match data {
        Ok(data) => data,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return ConfigFile::Missing,
        Err(_) => return ConfigFile::Protected,
    };
    match serde_json::from_slice::<Settings>(&bytes) {
        Ok(s) if s.version <= VERSION => ConfigFile::Valid(s),
        Ok(_) => ConfigFile::Protected,
        Err(_) => {
            // Later versions can have modes and field types unknown to this build.
            if serde_json::from_slice::<serde_json::Value>(&bytes)
                .ok()
                .and_then(|v| v.get("version").and_then(|x| x.as_u64()))
                .is_some_and(|x| x > u64::from(VERSION))
            {
                ConfigFile::Protected
            } else {
                ConfigFile::Damaged
            }
        }
    }
}

fn quarantine(path: &Path) -> bool {
    let prefix = path.file_stem().unwrap().to_string_lossy();
    let name = format!(
        "{prefix}.broken-{}-{:08x}.json",
        unix_seconds(),
        rand::random::<u32>()
    );
    fs::rename(path, path.with_file_name(name)).is_ok()
}

impl Settings {
    // The redundant copy should never bring back forgotten interactions or
    // a previous display layout. Keep user preferences and timed quiet only.
    fn preferences(mut self) -> Self {
        self.memory = Default::default();
        self.location = None;
        self
    }
}

impl Store {
    pub fn load(dir: &Path) -> (Self, Settings) {
        let path = dir.join("settings.json");
        let mut store = Self {
            path,
            saved: None,
            read_only: false,
            backup: None,
            backup_blocked: false,
            recovered: false,
            backup_failed: false,
        };
        match read_settings(&store.path) {
            ConfigFile::Valid(s) => store.saved = Some(s),
            ConfigFile::Missing => {}
            ConfigFile::Protected => store.read_only = true,
            ConfigFile::Damaged => store.read_only = !quarantine(&store.path),
        }
        if store.read_only {
            return (store, Settings::default());
        }
        let copy = dir.join("settings.backup.json");
        match read_settings(&copy) {
            ConfigFile::Valid(s) => store.backup = Some(s),
            ConfigFile::Protected => store.backup_blocked = true,
            ConfigFile::Damaged => store.backup_blocked = !quarantine(&copy),
            ConfigFile::Missing => {}
        }
        let settings = if let Some(saved) = store.saved {
            saved.checked()
        } else if let Some(copy) = store.backup {
            store.recovered = true;
            copy.checked().preferences()
        } else {
            Settings::default()
        };
        (store, settings)
    }

    pub fn save(&mut self, settings: Settings) -> io::Result<()> {
        if self.read_only {
            return Err(io::Error::other("settings file is read-only or newer"));
        }
        let settings = settings.checked();
        if self.saved != Some(settings) {
            Self::write(&self.path, &serde_json::to_vec_pretty(&settings)?)?;
            self.saved = Some(settings);
        }
        let snapshot = settings.preferences();
        self.backup_failed = self.backup != Some(snapshot)
            && (self.backup_blocked || self.save_backup(snapshot).is_err());
        Ok(())
    }

    fn save_backup(&mut self, settings: Settings) -> io::Result<()> {
        let mut json = serde_json::to_value(settings)?;
        let fields = json.as_object_mut().expect("settings are an object");
        fields.remove("memory");
        fields.remove("location");
        Self::write(
            &self.path.with_file_name("settings.backup.json"),
            &serde_json::to_vec_pretty(&json)?,
        )?;
        self.backup = Some(settings);
        Ok(())
    }

    fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
        let dir = path.parent().unwrap();
        fs::create_dir_all(dir)?;
        let temp = dir.join(format!("settings.{:016x}.tmp", rand::random::<u64>()));
        {
            let mut file = fs::File::create_new(&temp)?;
            if let Err(e) = file.write_all(bytes).and_then(|_| file.sync_all()) {
                drop(file);
                let _ = fs::remove_file(&temp);
                return Err(e);
            }
        }
        if let Err(error) = Self::replace(&temp, path) {
            let _ = fs::remove_file(&temp);
            return Err(error);
        }
        Ok(())
    }

    #[cfg(target_os = "macos")]
    fn replace(temp: &Path, path: &Path) -> io::Result<()> {
        fs::rename(temp, path)
    }

    #[cfg(windows)]
    fn replace(temp: &Path, path: &Path) -> io::Result<()> {
        let wide = |path: &Path| {
            path.as_os_str()
                .encode_wide()
                .chain([0])
                .collect::<Vec<_>>()
        };
        let (from, to) = (wide(temp), wide(path));
        // Both names are NUL terminated and in the same directory.
        if unsafe {
            MoveFileExW(
                from.as_ptr(),
                to.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timed_quiet_recovers_across_restart_and_explicit_changes_win() {
        let mut s = Settings::default();
        s.select(Mode::Stay);
        s.quiet_for(15, 50);
        assert_eq!(s.quiet_until, 950);
        let bytes = serde_json::to_vec(&s).unwrap();
        let mut s: Settings = serde_json::from_slice::<Settings>(&bytes)
            .unwrap()
            .checked();
        assert!(!s.expire_quiet(949));
        assert!(s.expire_quiet(950));
        assert_eq!(s.mode, Mode::Stay);
        assert_eq!(s.quiet_until, 0);
        s.quiet_for(30, 1000);
        s.select(Mode::Follow);
        assert!(!s.expire_quiet(9000));
        assert_eq!(s.mode, Mode::Follow);
        s.quiet_for(60, 9000);
        s.select(Mode::Quiet);
        assert!(!s.expire_quiet(15000));
        assert_eq!(s.mode, Mode::Quiet);
    }

    #[test]
    fn bad_desktop_lanes_cannot_hide_the_entire_play_area() {
        for pair in [[0, 0], [0, 100], [95, 101], [255, 0], [50, 10], [90, 100]] {
            let s = Settings {
                activity_range: pair,
                forbidden: [0, 100],
                exclude: true,
                ..Settings::default()
            }
            .checked();
            assert!(!s.exclude);
            assert!(s.has_room());
        }
    }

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
    fn old_preferences_migrate_and_backup_excludes_memory_and_position() {
        let dir = std::env::temp_dir().join(format!("DePet-{:x}", rand::random::<u64>()));
        fs::create_dir(&dir).unwrap();
        let primary = dir.join("settings.json");
        let redundant = dir.join("settings.backup.json");
        fs::write(
            &primary,
            r#"{"version":1,"mode":"stay","opacity":77,"location":[-224,550]}"#,
        )
        .unwrap();
        let (mut store, mut s) = Store::load(&dir);
        assert_eq!(s.version, VERSION);
        assert_eq!(s.location, Some([-224, 550]));
        assert_eq!(s.power, Power::Auto);
        assert_eq!(s.appearance, Appearance::Midnight);
        assert_eq!(s.timers.intervals, [0; 3]);
        s.memory.met = 20261215;
        s.memory.seconds = 5310;
        s.memory.bond = 799;
        s.power = Power::Eco;
        s.appearance = Appearance::Westie;
        s.timers.focus = 50;
        store.save(s).unwrap();
        let bytes = fs::read_to_string(&redundant).unwrap();
        for field in ["memory", "location", "5310", "20261215"] {
            assert!(!bytes.contains(field));
        }
        assert_eq!(Store::load(&dir).1, s);
        s.remember = false;
        s.memory = Default::default();
        store.save(s).unwrap();
        fs::write(&primary, "{").unwrap();
        let (mut store, recovered) = Store::load(&dir);
        assert!(store.recovered);
        assert_eq!(recovered, s.preferences());
        assert!(!recovered.remember);
        store.save(recovered).unwrap();
        assert!(!Store::load(&dir).0.recovered);
        fs::remove_file(&primary).unwrap();
        assert_eq!(Store::load(&dir).1, recovered);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn damaged_backup_is_quarantined_and_newer_backup_is_never_overwritten() {
        let dir = std::env::temp_dir().join(format!("DePet-{:x}", rand::random::<u64>()));
        fs::create_dir(&dir).unwrap();
        let backup = dir.join("settings.backup.json");
        let future = r#"{"version":99,"power":"future"}"#;
        fs::write(&backup, future).unwrap();
        let (mut store, mut s) = Store::load(&dir);
        assert!(!store.recovered);
        s.zoom = 150;
        store.save(s).unwrap();
        assert!(store.backup_failed);
        assert_eq!(fs::read_to_string(&backup).unwrap(), future);
        assert_eq!(Store::load(&dir).1, s);
        fs::write(&backup, "]").unwrap();
        let (mut store, clean) = Store::load(&dir);
        assert_eq!(clean, s);
        store.save(s).unwrap();
        assert!(!store.backup_failed);
        assert!(fs::read_dir(&dir).unwrap().any(|f| {
            f.unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with("settings.backup.broken-")
        }));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 3);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn config_validation_migration_backup_and_atomic_replace() {
        let dir = std::env::temp_dir().join(format!("DePet-{:x}", rand::random::<u64>()));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("settings.json");
        fs::write(&path, br#"{"version":0,"zoom":401,"location":[-50,9]}"#).unwrap();
        let (mut store, mut s) = Store::load(&dir);
        assert_eq!(
            (s.version, s.zoom, s.location),
            (VERSION, 300, Some([-50, 9]))
        );
        s.select(Mode::Follow);
        store.save(s).unwrap();
        assert_eq!(Store::load(&dir).1, s);
        fs::write(&path, "broken").unwrap();
        let (mut store, s) = Store::load(&dir);
        assert!(store.recovered);
        assert_eq!((s.zoom, s.mode, s.location), (300, Mode::Follow, None));
        store.save(s).unwrap();
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 3);
        fs::write(&path, br#"{"version":42}"#).unwrap();
        assert!(Store::load(&dir).0.save(s).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), r#"{"version":42}"#);
        let future = r#"{"version":42,"mode":"unknown"}"#;
        fs::write(&path, future).unwrap();
        assert!(Store::load(&dir).0.save(s).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), future);
        let file = fs::File::create(&path).unwrap();
        file.set_len(1024 * 1024 + 1).unwrap();
        drop(file);
        assert!(Store::load(&dir).0.save(s).is_err());
        assert_eq!(fs::metadata(&path).unwrap().len(), 1024 * 1024 + 1);
        #[cfg(windows)]
        {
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
        }
        fs::remove_dir_all(&dir).unwrap();
    }
}
