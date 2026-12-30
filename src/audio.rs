//! Offline foley. Scale local signed PCM samples, never the system mixer.
use depet::{
    behavior::{Action, Sound, Trick},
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
    active: Option<(Sound, Vec<u8>)>,
}

fn clip(sound: Sound, percent: u8) -> Vec<u8> {
    let source: &[u8] = match sound {
        Sound::Mew => include_bytes!("../assets/mew.wav"),
        Sound::Purr => include_bytes!("../assets/purr.wav"),
        Sound::Dog(Trick::Bark) => include_bytes!("../assets/woof.wav"),
        Sound::Dog(Trick::Paw) => include_bytes!("../assets/yip.wav"),
        Sound::Dog(Trick::Listen) => include_bytes!("../assets/whine.wav"),
        Sound::Dog(Trick::Wag) => include_bytes!("../assets/pant.wav"),
        Sound::Dog(Trick::Sniff) => include_bytes!("../assets/sniff.wav"),
        Sound::Dog(Trick::Bow) => include_bytes!("../assets/play-bark.wav"),
        Sound::Dog(Trick::Dig) => include_bytes!("../assets/dig.wav"),
        Sound::Dog(Trick::Shake) => include_bytes!("../assets/shake.wav"),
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

    pub fn update(&mut self, event: Option<Sound>, action: Action, settings: Settings) -> bool {
        let playing = |sound| match sound {
            Sound::Dog(trick) => {
                settings.appearance == Appearance::Westie && action == Action::Dog(trick)
            }
            Sound::Mew | Sound::Purr => settings.appearance == Appearance::Midnight,
        };
        if !settings.audio || settings.volume == 0 || settings.mode == Mode::Quiet {
            self.stop();
        } else if let Some(sound) = event.filter(|&s| playing(s)) {
            self.stop();
            let wav = clip(sound, settings.volume);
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
            self.active = Some((sound, wav));
        } else if self
            .active
            .as_ref()
            .is_some_and(|(sound, _)| !playing(*sound))
        {
            self.stop();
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
    fn dog_clips_finish_before_the_motion_stops_playback() {
        use depet::{behavior::Pet, physics::World};
        let settings = Settings {
            appearance: Appearance::Westie,
            mode: Mode::Stay,
            audio: true,
            ..Settings::default()
        };
        let world = World {
            width: 800.,
            height: 480.,
        };
        let mut pet = Pet::new(world, 400., settings.mode, 7);
        // Even below the usual 30 fps power-saving cadence, a delayed
        // attack can start a frame late and the full PCM tail must fit.
        let frame = 1. / 20.;
        for _ in 0..20 {
            pet.tick(frame, &settings, None);
        }
        for trick in Trick::ALL {
            pet.perform(trick);
            let (action, duration) = trick.beat();
            let mut end = None;
            while pet.action == action && pet.elapsed <= duration {
                pet.tick(frame, &settings, None);
                if let Some(sound) = pet.sound.take() {
                    assert_eq!(sound, Sound::Dog(trick));
                    let seconds = (clip(sound, 100).len() - 44) as f32 / 48_000.;
                    assert!(end.replace(pet.elapsed + seconds).is_none());
                }
            }
            assert!(
                end.is_some_and(|t| t <= duration),
                "{trick:?} ends at {end:?} of {duration}"
            );
        }
    }

    #[test]
    fn clips_have_canonical_pcm_headers_and_local_gain() {
        let mut clips = Vec::new();
        for s in [Sound::Mew, Sound::Purr]
            .into_iter()
            .chain(Trick::ALL.map(Sound::Dog))
        {
            let (full, muted) = (clip(s, 100), clip(s, 0));
            assert_eq!(&full[..44], &muted[..44]);
            assert_eq!(&full[..4], b"RIFF");
            assert_eq!(&full[8..16], b"WAVEfmt ");
            assert_eq!(&full[20..24], &[1, 0, 1, 0]); // signed PCM, mono
            assert_eq!(&full[24..28], &24000u32.to_le_bytes());
            assert_eq!(&full[34..36], &[16, 0]);
            assert_eq!(&full[36..40], b"data");
            assert_eq!(
                full.len() - 44,
                u32::from_le_bytes(full[40..44].try_into().unwrap()) as usize
            );
            assert!(muted[44..].iter().all(|b| *b == 0));
            let samples = full[44..].as_chunks::<2>().0;
            let peak = samples
                .iter()
                .map(|v| i16::from_le_bytes(*v).unsigned_abs())
                .max()
                .unwrap();
            assert!((2500..30000).contains(&peak), "{s:?} peak {peak}");
            assert!(!clips.contains(&full));
            clips.push(full);
        }
    }
}
