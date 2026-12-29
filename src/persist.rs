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
    tx: Option<SyncSender<Settings>>,
    worker: Option<JoinHandle<()>>,
    error: Arc<AtomicBool>,
    submitted: Option<Settings>,
}
impl Writer {
    pub fn new(mut store: Store) -> Self {
        let (tx, rx) = sync_channel(1);
        let error = Arc::new(AtomicBool::new(false));
        let status = error.clone();
        let worker = thread::Builder::new()
            .name("depet-settings".into())
            .spawn(move || {
                while let Ok(s) = rx.recv() {
                    let latest = rx.try_iter().last().unwrap_or(s);
                    status.store(store.save(latest).is_err(), Ordering::Release);
                }
            })
            .ok();
        Self {
            tx: Some(tx),
            worker,
            error,
            submitted: None,
        }
    }

    pub fn submit(&mut self, mut settings: Settings, moving: bool) -> bool {
        let failed = self.error.load(Ordering::Acquire);
        if let Some(previous) = self.submitted {
            // A walking or following pet does not need to write a trail.
            if moving {
                settings.location = previous.location;
            }
            if previous == settings && !failed {
                return true;
            }
        }
        if let Some(tx) = &self.tx {
            match tx.try_send(settings) {
                Ok(()) => self.submitted = Some(settings),
                Err(TrySendError::Full(_)) => {} // Retry on the next check.
                Err(TrySendError::Disconnected(_)) => return false,
            }
        }
        !failed
    }

    pub fn finish(&mut self, settings: Settings) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(settings);
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        std::fs::remove_dir(root).unwrap();
    }
}
