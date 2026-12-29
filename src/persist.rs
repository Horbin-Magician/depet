//! Keep fsync and atomic replacement off GPUI's frame callback. There is at
//! most one pending snapshot behind an in-flight write. Shutdown drains it.
use depet::config::{Settings, Store};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{SyncSender, TrySendError, sync_channel},
    },
    thread::{self, JoinHandle},
};

pub struct Writer {
    tx: SyncSender<Settings>,
    worker: Option<JoinHandle<()>>,
    error: Arc<AtomicBool>,
    backup_error: Arc<AtomicBool>,
    pub recovered: bool,
    submitted: Option<Settings>,
}
impl Writer {
    pub fn new(mut store: Store) -> Self {
        let (tx, rx) = sync_channel(1);
        let error = Arc::new(AtomicBool::new(false));
        let status = error.clone();
        let recovered = store.recovered;
        let backup_error = Arc::new(AtomicBool::new(false));
        let backup_status = backup_error.clone();
        let worker = thread::Builder::new()
            .name("depet-settings".into())
            .spawn(move || {
                while let Ok(s) = rx.recv() {
                    let latest = rx.try_iter().last().unwrap_or(s);
                    status.store(store.save(latest).is_err(), Ordering::Release);
                    backup_status.store(store.backup_failed, Ordering::Release);
                }
            })
            .ok();
        Self {
            tx,
            worker,
            error,
            backup_error,
            recovered,
            submitted: None,
        }
    }

    pub fn backup_error(&self) -> bool {
        self.backup_error.load(Ordering::Acquire)
    }

    pub fn submit(&mut self, mut settings: Settings, moving: bool) -> bool {
        let failed = self.error.load(Ordering::Acquire);
        if let Some(previous) = self.submitted {
            // A walking or following pet does not need to write a trail.
            if moving {
                settings.location = previous.location;
            }
            // Account for each visible second, but only wake the file
            // writer once per minute for time alone. finish() saves the rest.
            let mut comparable = settings;
            if previous.memory.seconds / 60 == settings.memory.seconds / 60
                && previous.memory.met == settings.memory.met
            {
                comparable.memory.seconds = previous.memory.seconds;
            }
            if previous == comparable && !failed {
                return true;
            }
        }
        match self.tx.try_send(settings) {
            Ok(()) => self.submitted = Some(settings),
            Err(TrySendError::Full(_)) => {} // Retry on the next check.
            Err(TrySendError::Disconnected(_)) => return false,
        }
        !failed
    }

    pub fn finish(self, settings: Settings) {
        let _ = self.tx.send(settings);
        drop(self.tx);
        if let Some(worker) = self.worker {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn time_alone_is_coalesced_but_preference_edits_record_current_seconds() {
        let root = std::env::temp_dir().join(format!("depet-time-{}", rand::random::<u64>()));
        let (store, mut s) = Store::load(&root);
        let mut writer = Writer::new(store);
        writer.submitted = Some(s);
        s.memory.seconds = 17;
        assert!(writer.submit(s, false));
        assert_eq!(writer.submitted.unwrap().memory.seconds, 0);
        s.mute_night = true;
        assert!(writer.submit(s, false));
        assert_eq!(writer.submitted.unwrap().memory.seconds, 17);
        s.memory.seconds = 24;
        writer.finish(s);
        assert_eq!(Store::load(&root).1, s);
        std::fs::remove_file(root.join("settings.json")).unwrap();
        std::fs::remove_file(root.join("settings.backup.json")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn close_flushes_the_latest_settings_without_recording_the_walk() {
        let root = std::env::temp_dir().join(format!("depet-writer-{}", rand::random::<u64>()));
        let (store, mut s) = Store::load(&root);
        let mut writer = Writer::new(store);
        s.location = Some([120, 800]);
        assert!(writer.submit(s, false));
        for x in 121..920 {
            s.location = Some([x, 800]);
            assert!(writer.submit(s, true));
        }
        assert_eq!(writer.submitted.unwrap().location, Some([120, 800]));
        s.zoom = 125;
        writer.finish(s);
        assert_eq!(Store::load(&root).1, s);
        std::fs::remove_file(root.join("settings.json")).unwrap();
        std::fs::remove_file(root.join("settings.backup.json")).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
