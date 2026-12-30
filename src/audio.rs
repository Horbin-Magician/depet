//! Offline foley. Scale local signed PCM samples, never the system mixer.
use depet::{
    behavior::Sound,
    config::{Appearance, Mode, Settings},
};
#[cfg(windows)]
use std::ptr;
#[cfg(windows)]
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn depet_stop_sound();
    fn depet_play_sound(wav: *const u8, len: usize) -> bool;
}

#[derive(Default)]
pub struct Voice {
    // PlaySound borrows the in-memory WAV throughout asynchronous playback.
    active: Option<Vec<u8>>,
}

fn clip(look: Appearance, sound: Sound, percent: u8) -> Vec<u8> {
    let source: &[u8] = match (look, sound) {
        (Appearance::Midnight, Sound::Mew) => include_bytes!("../assets/mew.wav"),
        (Appearance::Midnight, Sound::Purr) => include_bytes!("../assets/purr.wav"),
        (Appearance::Westie, Sound::Mew) => include_bytes!("../assets/woof.wav"),
        (Appearance::Westie, Sound::Purr) => include_bytes!("../assets/pant.wav"),
    };
    let mut wav = source.to_vec();
    for bytes in wav[44..].as_chunks_mut::<2>().0 {
        let sample = i16::from_le_bytes(*bytes);
        let scaled = sample as i32 * percent.min(100) as i32 / 100;
        bytes.copy_from_slice(&(scaled as i16).to_le_bytes());
    }
    wav
}

impl Voice {
    pub fn stop(&mut self) {
        if self.active.is_some() {
            unsafe {
                #[cfg(target_os = "macos")]
                depet_stop_sound();
                #[cfg(windows)]
                PlaySoundW(ptr::null(), ptr::null_mut(), 0);
            }
            self.active = None;
        }
    }

    pub fn update(&mut self, event: Option<Sound>, settings: Settings) -> bool {
        if !settings.audio || settings.volume == 0 || settings.mode == Mode::Quiet {
            self.stop();
        } else if let Some(sound) = event {
            self.stop();
            let wav = clip(settings.appearance, sound, settings.volume);
            #[cfg(target_os = "macos")]
            let ok = unsafe { i32::from(depet_play_sound(wav.as_ptr(), wav.len())) };
            #[cfg(windows)]
            let ok = unsafe {
                PlaySoundW(
                    wav.as_ptr().cast(),
                    ptr::null_mut(),
                    SND_ASYNC | SND_MEMORY | SND_NODEFAULT,
                )
            };
            if ok == 0 {
                return false;
            }
            self.active = Some(wav);
        }
        true
    }
}

impl Drop for Voice {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn clips_have_canonical_pcm_headers_and_local_gain() {
        for s in [Sound::Mew, Sound::Purr] {
            assert_ne!(
                clip(Appearance::Midnight, s, 100),
                clip(Appearance::Westie, s, 100)
            );
            for look in Appearance::ALL {
                let (full, muted) = (clip(look, s, 100), clip(look, s, 0));
                assert_eq!(&full[..44], &muted[..44]);
                assert_eq!(&full[..4], b"RIFF");
                assert_eq!(&full[36..40], b"data");
                assert_eq!(
                    full.len() - 44,
                    u32::from_le_bytes(full[40..44].try_into().unwrap()) as usize
                );
                assert!(muted[44..].iter().all(|b| *b == 0));
                assert!(full[44..].iter().any(|b| *b != 0));
            }
        }
    }
}
