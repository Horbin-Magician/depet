//! The lock elects the owner. A datagram queues a second launch even while
//! Metal is starting. Neither mechanism requires a network listener.
use std::{
    cell::Cell,
    fs::{self, File},
    hash::{DefaultHasher, Hash, Hasher},
    io,
    os::unix::{fs::OpenOptionsExt, net::UnixDatagram},
    path::{Path, PathBuf},
    rc::Rc,
    time::Duration,
};

pub struct Session {
    _lock: File,
    socket: UnixDatagram,
    path: PathBuf,
    pub reopen: Rc<Cell<bool>>,
    preferences: Cell<bool>,
}

impl Session {
    pub fn start(dir: &Path, settings: bool) -> Option<Self> {
        Self::open(dir, settings).unwrap_or_else(|error| {
            eprintln!("DePet: 无法建立本地会话 ({error})");
            None
        })
    }

    fn open(dir: &Path, settings: bool) -> io::Result<Option<Self>> {
        let mut hash = DefaultHasher::new();
        let _ = fs::create_dir_all(dir);
        dir.canonicalize()
            .or_else(|_| std::path::absolute(dir))?
            .hash(&mut hash);
        let path = std::env::temp_dir().join(format!("depet-{:016x}", hash.finish()));
        let lock = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW)
            .open(path.with_extension("lock"))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(fs::TryLockError::Error(e)) => return Err(e),
            Err(fs::TryLockError::WouldBlock) => {
                let socket = UnixDatagram::unbound()?;
                socket.set_nonblocking(true)?;
                for _ in 0..20 {
                    if socket.send_to(&[settings as u8], &path).is_ok() {
                        return Ok(None);
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                return Err(io::Error::other("无法通知已启动的桌宠"));
            }
        }
        // A previous crash may leave the socket name behind. Only the lock
        // holder can remove it. The lock file itself is deliberately stable.
        let _ = fs::remove_file(&path);
        let socket = UnixDatagram::bind(&path)?;
        socket.set_nonblocking(true)?;
        Ok(Some(Self {
            _lock: lock,
            socket,
            path,
            reopen: Rc::default(),
            preferences: Cell::default(),
        }))
    }

    fn poll(&self) {
        let mut byte = [0];
        while let Ok(1) = self.socket.recv(&mut byte) {
            if byte[0] == 1 {
                self.preferences.set(true);
            } else {
                self.reopen.set(true);
            }
        }
    }

    pub fn requested(&self) -> bool {
        self.poll();
        self.reopen.take()
    }
    pub fn settings_requested(&self) -> bool {
        self.poll();
        self.preferences.take()
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[test]
fn duplicates_queue_both_requests_and_release_on_exit() {
    let dir = std::env::temp_dir().join(format!("depet-test-{}", rand::random::<u64>()));
    let first = Session::start(&dir, false).unwrap();
    assert!(Session::start(&dir, false).is_none());
    assert!(Session::start(&dir.join("."), true).is_none());
    assert!(first.requested());
    assert!(first.settings_requested());
    assert!(!first.requested());
    assert!(!first.settings_requested());
    drop(first);
    drop(Session::start(&dir, false).unwrap());
    fs::remove_dir(dir).unwrap();
}
