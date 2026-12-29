//! Explicit release benchmark. The driver only supplies simulated inputs to
//! our state machine. Samples come from real GPUI render callbacks, never
//! from the requested timer interval or a user's pointer history.
use depet::{
    behavior::Pet,
    config::{Mode, Settings},
};
use std::{
    fs::File,
    io::{self, BufWriter, Write},
    path::Path,
    time::Instant,
};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Scene {
    Idle,
    Walk,
    Motion,
    Play,
    Sleep,
    Mixed,
}

pub struct Diagnostics {
    file: BufWriter<File>,
    start: Instant,
    previous: Option<Instant>,
    scenario: Scene,
    current: Option<Scene>,
    right: bool,
    last_flush: u64,
}

impl Diagnostics {
    pub fn create(dir: &Path, name: &str) -> io::Result<Self> {
        let scenario = match name {
            "idle" => Scene::Idle,
            "walk" => Scene::Walk,
            "motion" => Scene::Motion,
            "play" => Scene::Play,
            "sleep" => Scene::Sleep,
            "mixed" => Scene::Mixed,
            _ => return Err(io::Error::other("Unknown benchmark scene")),
        };
        let mut file = BufWriter::new(File::create_new(dir.join("frames.csv"))?);
        writeln!(file, "elapsed_us,interval_us,scene")?;
        file.flush()?;
        Ok(Self {
            file,
            start: Instant::now(),
            previous: None,
            scenario,
            current: None,
            right: false,
            last_flush: 0,
        })
    }

    pub fn settings() -> Settings {
        Settings {
            mode: Mode::Stay,
            topmost: false,
            hide_fullscreen: false,
            sleep_minutes: 30,
            ..Default::default()
        }
    }

    pub fn drive(
        &mut self,
        now: Instant,
        pet: &mut Pet,
        settings: &mut Settings,
    ) -> Option<[f32; 2]> {
        let scene = if self.scenario == Scene::Mixed {
            match now.duration_since(self.start).as_secs() % 120 {
                0..20 => Scene::Idle,
                20..35 => Scene::Walk,
                35..60 => Scene::Motion,
                60..90 => Scene::Play,
                _ => Scene::Sleep,
            }
        } else {
            self.scenario
        };
        settings.mode = if matches!(scene, Scene::Motion | Scene::Walk) {
            Mode::Follow
        } else {
            Mode::Stay
        };
        if self.current.replace(scene) != Some(scene) {
            if pet.ball.is_some() {
                pet.toggle_ball();
            }
            pet.set_mode(settings.mode);
            pet.wake();
            match scene {
                Scene::Play => pet.toggle_ball(),
                Scene::Sleep => pet.sleep(),
                _ => {}
            }
        }
        if !matches!(scene, Scene::Motion | Scene::Walk) {
            return None;
        }
        let x = pet.body.x;
        if x <= 120. {
            self.right = true;
        }
        if x >= pet.world.width - 120. {
            self.right = false;
        }
        let distance = if scene == Scene::Walk { 190. } else { 460. };
        Some([x + if self.right { distance } else { -distance }, 86.])
    }

    pub fn rendered(&mut self) {
        let now = Instant::now();
        let Some(previous) = self.previous.replace(now) else {
            return;
        };
        let Some(scene) = self.current else {
            return;
        };
        let elapsed = now.duration_since(self.start);
        let _ = writeln!(
            self.file,
            "{},{},{scene:?}",
            elapsed.as_micros(),
            now.duration_since(previous).as_micros()
        );
        if elapsed.as_secs() >= self.last_flush + 5 {
            let _ = self.file.flush();
            self.last_flush = elapsed.as_secs();
        }
    }
}
