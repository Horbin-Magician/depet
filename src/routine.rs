//! Short, interruptible sequences. No long-running timers or delayed callbacks.
//! A deliberate interaction cancels all remaining beats.
use crate::{
    behavior::{
        Action::{self, *},
        Trick,
    },
    config::{Appearance, Settings},
};
use rand::{Rng, rngs::SmallRng};

pub type Sequence = &'static [(Action, f32)];
pub const STARTLED: Sequence = &[(Startle, 0.80), (Tilt, 1.2)];
pub const BEDTIME: Sequence = &[(Yawn, 1.75), (Doze, 2.7), (Loaf, 2.1)];

const GROOM: Sequence = &[(Lick, 1.9), (Wash, 2.4), (Lick, 1.3), (Loaf, 4.8)];
const RELAX: Sequence = &[(Stretch, 1.35), (Belly, 4.0), (Loaf, 3.5)];
const HUNT: Sequence = &[(Tilt, 1.55), (Pounce, 1.35), (Watch, 1.6)];
const CURL: Sequence = &[(Tilt, 1.1), (Chase, 2.75), (Watch, 1.5)];
const LAZE: Sequence = &[(Yawn, 1.75), (Loaf, 5.2), (Doze, 2.7)];
const LOOK: Sequence = &[(Tilt, 2.1), (Watch, 1.7)];
const STRETCH: Sequence = &[(Stretch, 1.35), (Watch, 1.9)];

pub const DOG_HELLO: Sequence = &[Trick::Paw.beat(), Trick::Wag.beat()];
pub const DOG_WELCOME: Sequence = &[Trick::Wag.beat(), Trick::Bow.beat(), (Watch, 1.5)];
pub const DOG_CURIOUS: Sequence = &[Trick::Listen.beat(), Trick::Sniff.beat()];
const DIG: Sequence = &[Trick::Sniff.beat(), Trick::Dig.beat(), (Tilt, 1.5)];
const PLAY: Sequence = &[Trick::Bow.beat(), (Chase, 2.75), Trick::Shake.beat()];
const SHAKE: Sequence = &[Trick::Shake.beat(), (Stretch, 1.35), (Watch, 1.7)];

#[derive(Default)]
pub struct Routines {
    remaining: Sequence,
    last: Option<Action>,
}

impl Routines {
    pub fn clear(&mut self) {
        self.remaining = &[];
    }

    pub fn next(&mut self) -> Option<(Action, f32)> {
        let (&beat, rest) = self.remaining.split_first()?;
        self.remaining = rest;
        Some(beat)
    }

    pub fn begin(&mut self, steps: Sequence) -> (Action, f32) {
        self.remaining = steps;
        let first = self.next().expect("nonempty routine");
        self.last = Some(first.0);
        first
    }

    pub fn choose(
        &self,
        rng: &mut SmallRng,
        energy: f32,
        trust: f32,
        curiosity: f32,
        settings: &Settings,
    ) -> Sequence {
        let play = energy * curiosity * f32::from(settings.activity);
        let choices = if settings.appearance == Appearance::Westie {
            [
                (DOG_CURIOUS, 1.1 + curiosity),
                (DOG_HELLO, 0.25 + trust * 1.8),
                (DIG, 0.45 + play * 1.65),
                (PLAY, play * 1.3),
                (SHAKE, 0.6 + energy),
                (RELAX, 0.35 + trust),
                (LAZE, 0.2 + (1. - energy) * 3.),
            ]
        } else {
            [
                (GROOM, 1.9),
                (RELAX, 0.35 + trust * 1.7),
                (HUNT, play * 1.65),
                (CURL, play * 1.22),
                (LAZE, 0.2 + (1. - energy) * 3.),
                (LOOK, 0.6 + curiosity),
                (STRETCH, 0.85),
            ]
        };
        let available = || {
            choices
                .iter()
                .filter(|(seq, _)| Some(seq[0].0) != self.last)
        };
        let mut draw = rng.random_range(0.0..available().map(|c| c.1).sum::<f32>());
        for &(steps, weight) in available() {
            draw -= weight;
            if draw < 0. {
                return steps;
            }
        }
        available().next_back().unwrap().0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    #[test]
    fn interrupts_forget_the_rest_and_next_opening_is_different() {
        let mut rng = SmallRng::seed_from_u64(98);
        let mut r = Routines::default();
        assert_eq!(r.begin(GROOM).0, Lick);
        assert_eq!(r.next().unwrap().0, Wash);
        r.clear();
        assert!(r.next().is_none());
        for appearance in Appearance::ALL {
            let settings = Settings {
                appearance,
                activity: 3,
                ..Default::default()
            };
            for _ in 0..1000 {
                let steps = r.choose(&mut rng, 0.65, 0.8, 0.5, &settings);
                assert_ne!(Some(steps[0].0), r.last);
                for (action, _) in steps {
                    if appearance == Appearance::Westie {
                        assert!(!matches!(action, Lick | Wash | Knead | Purr | Meow));
                    } else {
                        assert!(!matches!(action, Dog(_)));
                    }
                }
                r.begin(steps);
            }
        }
    }
}
