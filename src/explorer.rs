//! Desktop orchestration. Query the OS only when a feature is enabled,
//! and never persist HWNDs, window geometry or monitor itineraries.
use crate::{
    ledges,
    screen::{Placement, Screen},
    visibility,
};
use depet::{
    behavior::Pet,
    config::{Mode, Settings},
    physics::{Body, PET_MARGIN},
};

#[derive(Clone, Copy, Debug)]
struct Route {
    from: Screen,
    to: Screen,
    exit: f32,
    entry: f32,
    elapsed: f32,
}

impl Route {
    fn between(from: Screen, to: Screen) -> Option<Self> {
        let [l, t, r, b] = from.work;
        let [x, y, z, w] = to.work;
        let horizontal = t.max(y) < b.min(w);
        let vertical = l.max(x) < r.min(z);
        let gap = (from.scale.max(to.scale) * 120.).max(160.) as i32;
        let (exit, entry) = if horizontal && (0..=gap).contains(&(x - r)) {
            (from.world().width - PET_MARGIN, PET_MARGIN)
        } else if horizontal && (0..=gap).contains(&(l - z)) {
            (PET_MARGIN, to.world().width - PET_MARGIN)
        } else if vertical && ((0..=gap).contains(&(y - b)) || (0..=gap).contains(&(t - w))) {
            let center = l.max(x) + (r.min(z) - l.max(x)) / 2;
            (
                from.world().limit(from.local([center, 0])[0], PET_MARGIN),
                to.world().limit(to.local([center, 0])[0], PET_MARGIN),
            )
        } else {
            return None;
        };
        Some(Self {
            from,
            to,
            exit,
            entry,
            elapsed: 0.,
        })
    }

    fn step(&mut self, dt: f32) -> Option<Placement> {
        let a = self.from.location(self.exit);
        let b = self.to.location(self.entry);
        self.elapsed += dt;
        let vertical = (a[1] - b[1]).unsigned_abs() as f32 / self.from.scale;
        let duration = (0.52 + vertical / 1500.).min(1.35);
        if self.elapsed >= duration {
            return None;
        }
        let t = self.elapsed / duration;
        let screen = if t < 0.5 { self.from } else { self.to };
        let mut window = screen.place(Body::new(0., 0.));
        let dx = (a[0] - screen.work[0]) as f32 + t * (b[0] - a[0]) as f32;
        let dy = (a[1] - screen.work[3] + 1) as f32 + t * (b[1] - a[1]) as f32
            - 4. * t * (1. - t) * 46. * screen.scale;
        window.x += dx.round() as i32;
        window.y += dy.round() as i32;
        Some(window)
    }
}

pub struct Explorer {
    refresh: f32,
    scan_monitors: f32,
    travel_in: f32,
    route: Option<Route>,
    last_target: Option<Screen>,
    visits: u32,
    pub requested: bool,
    pub unavailable: bool,
}

impl Default for Explorer {
    fn default() -> Self {
        Self {
            refresh: 0.,
            scan_monitors: 0.,
            travel_in: 44.,
            route: None,
            last_target: None,
            visits: 0,
            requested: false,
            unavailable: false,
        }
    }
}

impl Explorer {
    fn cancel(&mut self, pet: &mut Pet) {
        self.route = None;
        self.last_target = None;
        pet.stop_crossing();
    }

    fn crossing(
        &mut self,
        pet: &mut Pet,
        screen: &mut Screen,
        s: &Settings,
        cursor: Option<[i32; 2]>,
        dt: f32,
    ) -> Option<Placement> {
        if !s.cross_screen || s.restricted() || !matches!(s.mode, Mode::Free | Mode::Follow) {
            self.cancel(pet);
            return None;
        }
        self.scan_monitors -= dt;
        self.travel_in -= dt;
        if let Some(route) = &mut self.route {
            if pet.crossing().is_none()
                || *screen != route.from
                || (s.mode == Mode::Follow && !cursor.is_some_and(|p| route.to.contains(p)))
            {
                self.cancel(pet);
                return None;
            }
            if self.scan_monitors <= 0. {
                self.scan_monitors = 0.25;
                if Screen::resolve(route.to.location(route.entry), s.zoom) != Some(route.to)
                    || (s.hide_fullscreen && visibility::fullscreen(route.to))
                {
                    self.cancel(pet);
                    return None;
                }
            }
            if pet.at_exit() {
                if let Some(p) = route.step(dt) {
                    return Some(p);
                }
                *screen = route.to;
                pet.enter_screen(screen.world(), route.entry);
                self.route = None;
                self.last_target = None;
                self.scan_monitors = 1.5;
                self.travel_in = rand::random_range(58.0..100.0);
            }
            return None;
        }
        if self.scan_monitors > 0. || pet.ball.is_some() || pet.on_ledge() {
            return None;
        }
        if s.mode == Mode::Follow && cursor.is_none_or(|p| screen.contains(p)) {
            self.last_target = None;
            return None;
        }
        if s.mode == Mode::Free && (self.travel_in > 0. || !pet.ready_to_explore()) {
            return None;
        }
        self.scan_monitors = if s.mode == Mode::Follow { 0.65 } else { 8. };
        let routes: Vec<_> = Screen::all(s.zoom)
            .into_iter()
            .filter_map(|to| Route::between(*screen, to))
            .filter(|r| s.mode != Mode::Follow || cursor.is_some_and(|p| r.to.contains(p)))
            .filter(|r| !s.hide_fullscreen || !visibility::fullscreen(r.to))
            .collect();
        if routes.is_empty() {
            self.last_target = None;
            return None;
        }
        let route = routes[rand::random_range(0..routes.len())];
        // Two consecutive observations avoid crossing for a brief mouse pass.
        if s.mode == Mode::Follow && self.last_target.replace(route.to) != Some(route.to) {
            return None;
        }
        if pet.begin_crossing(route.exit) {
            self.route = Some(route);
            self.scan_monitors = 0.2;
        }
        None
    }

    pub fn update(
        &mut self,
        pet: &mut Pet,
        screen: &mut Screen,
        settings: &Settings,
        cursor: Option<[i32; 2]>,
        dt: f32,
    ) -> Option<Placement> {
        let dt = dt.clamp(0., 0.25);
        let request = std::mem::take(&mut self.requested);
        self.unavailable = false;
        if request {
            self.cancel(pet);
        } else if let Some(placement) = self.crossing(pet, screen, settings, cursor, dt) {
            return Some(placement);
        }
        if settings.mode != Mode::Free || !settings.explore_windows {
            pet.leave_ledge();
            return None;
        }
        self.refresh -= dt;
        let explore = pet.ready_to_explore();
        if request || (self.refresh <= 0. && (pet.on_ledge() || explore)) {
            let edges = ledges::visible(*screen);
            pet.follow_ledge(&edges);
            if request || explore {
                let was_above = pet.on_ledge();
                let jumped = pet.explore(&edges, request);
                self.unavailable = request && !jumped && !was_above;
                if !request && !jumped && !was_above {
                    self.visits = self.visits.wrapping_add(1);
                    if self.visits.is_multiple_of(3) {
                        pet.peek();
                    }
                }
            }
            self.refresh = if pet.on_ledge() { 0.055 } else { 1. };
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn routes_join_negative_origins_portrait_and_stacked_monitors() {
        let primary = Screen {
            work: [0, 0, 1920, 1040],
            scale: 1.,
        };
        for (work, scale) in [
            ([-1920, -300, 0, 950], 1.5),
            ([1920, -150, 3000, 1730], 2.),
            ([0, -1040, 1920, -40], 1.25),
            ([0, 1080, 1920, 2400], 1.),
        ] {
            let to = Screen { work, scale };
            let mut path = Route::between(primary, to).unwrap();
            assert_eq!(
                path.step(0.).unwrap(),
                primary.place(Body::new(path.exit, 0.))
            );
            let mut n = 0;
            let mut last = None;
            while let Some(w) = path.step(1. / 60.) {
                last = Some(w);
                n += 1;
                assert!(n < 84);
            }
            let landed = to.place(Body::new(path.entry, 0.));
            let last = last.unwrap();
            assert!((last.x - landed.x).abs() < 8 && (last.y - landed.y).abs() < 48);
            assert!(Route::between(to, primary).is_some());
        }
        assert!(Route::between(primary, primary).is_none());
        assert!(
            Route::between(
                primary,
                Screen {
                    work: [1920, 1080, 2500, 1990],
                    scale: 1.
                }
            )
            .is_none()
        );
    }
}
