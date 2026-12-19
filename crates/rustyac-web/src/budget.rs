// SPDX-License-Identifier: GPL-3.0-or-later

//! The page's frame budget for the other cars online (Task W8 Part 7; browser only,
//! docs/platform_differences.md).
//!
//! The page does the physics, the picture and the sound on one thread, and every car that is
//! there costs all three. When a frame's work passes [`OVER_MS`] the page gives full work
//! (the step with its ground rays, the model, the sound) to fewer of the other cars, the
//! farthest first, never one within [`FAR`] of the player, and takes them back when there is
//! room ([`ROOM_MS`]). A car without full work is left out as one that is not there
//! ([`NetCarStateProvider::hidden`]): not stepped, not drawn, not heard. Its states are still
//! taken, so it is back within a step. The page cannot tell a traffic car from a player's:
//! the budget counts every other car.

use rustyac_net::net_car::{NetCarStateProvider, FAR};

/// [`Budget::setting`]: the page chooses by its frame time (the default).
pub const AUTO: u32 = 0;
/// [`Budget::setting`]: every car, whatever the frame takes.
pub const ALL: u32 = u32::MAX;
/// A frame's work (ms, the mean of about the last half second) above this costs cars: 30
/// frames a second. (The page's frames follow its work: at 31.8 ms it drew 33 a second. A
/// limit of 30 ms was tried: this PC then showed 23 of 33 cars at 41 frames a second where 33
/// ms shows them all at 33.)
const OVER_MS: f64 = 33.0;
/// Below this there is room for one car more (a car costs half a millisecond on the test PC,
/// 2 ms on one four times slower). Close under [`OVER_MS`]: what fits is shown, whatever was
/// taken away before (a limit 5 ms under it kept 8 cars away that had room).
const ROOM_MS: f64 = 31.0;
/// The first seconds of a drive change nothing (the picture's shaders are still compiled).
const START_S: f64 = 5.0;

#[derive(Debug)]
pub struct Budget {
    /// How many other cars get full work: [`AUTO`], a count, or [`ALL`].
    pub setting: u32,
    /// Auto's count now (none before it first changed: all).
    limit: Option<usize>,
    mean_ms: f64,
    /// Seconds since auto last changed its count.
    since: f64,
    /// The cars with full work in the last frame.
    pub shown: usize,
}

impl Default for Budget {
    fn default() -> Budget {
        Budget { setting: AUTO, limit: None, mean_ms: 0.0, since: -START_S, shown: 0 }
    }
}

impl Budget {
    /// Before a frame's physics. `work_ms`, `seconds`: the work and the length of the frame
    /// before; `me`: the player's car. Sets every car's `hidden`.
    pub fn frame(&mut self, work_ms: f64, seconds: f64, cars: &mut [NetCarStateProvider], me: [f32; 3]) {
        // (a hitch counts as one frame twice over the limit, not by its seconds: one of 100 ms
        // took four cars away from a page that drew 37 frames a second)
        self.mean_ms += (work_ms.min(2.0 * OVER_MS) - self.mean_ms) * (seconds.clamp(0.0, 0.05) / 0.5);
        self.since += seconds;
        let mut order: Vec<(f32, usize)> = cars
            .iter()
            .enumerate()
            .filter(|(_, car)| !car.is_disconnected)
            .map(|(index, car)| {
                let p = car.net_states[0].pos;
                let d = ((p[0] - me[0]).powi(2) + (p[1] - me[1]).powi(2) + (p[2] - me[2]).powi(2)).sqrt();
                // a car with full work keeps it against one up to 10 m nearer (no flicker
                // where two cars are as far)
                (if car.hidden { d } else { d - 10.0 }, index)
            })
            .collect();
        let limit = match self.setting {
            AUTO => {
                let mut limit = self.limit.unwrap_or(usize::MAX);
                // once a second: an eighth of the cars shown go, or one comes back
                if self.since >= 1.0 && self.mean_ms > OVER_MS {
                    limit = self.shown - (self.shown / 8).max(1).min(self.shown);
                    self.since = 0.0;
                } else if self.since >= 1.0 && self.mean_ms < ROOM_MS && self.shown < order.len() {
                    limit = self.shown + 1;
                    self.since = 0.0;
                }
                self.limit = Some(limit);
                limit
            }
            count => count as usize,
        };
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        cars.iter_mut().for_each(|car| car.hidden = false);
        self.shown = order.len();
        for &(d, index) in order.iter().skip(limit) {
            if d > FAR {
                cars[index].hidden = true;
                self.shown -= 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustyac_net::net_car::NetCarGeometry;
    use rustyac_physics::car::PhysicsCore;
    use rustyac_physics::vecmath::Mat44f;

    #[test]
    fn the_farthest_cars_go_first_and_none_within_150_m() {
        // 40 cars, 30 m apart from 30 m on (five within 150 m), and one that is not there
        let mut core = PhysicsCore::new();
        let geometry = NetCarGeometry { wheel_base_pos_ls: [Mat44f::IDENTITY; 4], tyre_radius: [0.3; 4], graphics_offset: [0.0; 3], graphics_pitch_rotation: 0.0, limiter_rpm: 7000 };
        let mut cars: Vec<NetCarStateProvider> = (0..41).map(|i| NetCarStateProvider::new(&mut core, i as u8 + 1, i + 1, "car", geometry, None, Mat44f::IDENTITY)).collect();
        for (i, car) in cars.iter_mut().take(40).enumerate() {
            car.is_disconnected = false;
            car.net_states[0].pos = [30.0 * (i + 1) as f32, 0.0, 0.0];
        }
        let hidden = |cars: &[NetCarStateProvider]| cars.iter().map(|car| car.hidden).collect::<Vec<_>>();
        let nearest = |n: usize| (0..41).map(|i| (n..40).contains(&i)).collect::<Vec<_>>();
        let mut budget = Budget::default();
        // a count: the nearest that many, and all within 150 m whatever the count; all: all
        for (setting, shown) in [(20, 20), (10, 10), (3, 5), (ALL, 40)] {
            budget.setting = setting;
            budget.frame(50.0, 0.05, &mut cars, [0.0; 3]);
            assert_eq!((hidden(&cars), budget.shown), (nearest(shown), shown), "{setting}");
        }
        // auto: nothing in a drive's first seconds, then frames of 50 ms cost cars down to those
        // within 150 m and no further ...
        budget.setting = AUTO;
        for _ in 0..100 {
            budget.frame(50.0, 0.05, &mut cars, [0.0; 3]);
        }
        assert_eq!(budget.shown, 40);
        let mut most = 40;
        for _ in 0..600 {
            budget.frame(50.0, 0.05, &mut cars, [0.0; 3]);
            assert!(budget.shown <= most && hidden(&cars) == nearest(budget.shown));
            most = budget.shown;
        }
        assert_eq!(budget.shown, 5);
        // ... a frame between the two limits changes nothing, and frames with room bring them back
        for _ in 0..200 {
            budget.frame(32.0, 0.03, &mut cars, [0.0; 3]);
        }
        assert_eq!(budget.shown, 5);
        for _ in 0..4000 {
            budget.frame(10.0, 0.016, &mut cars, [0.0; 3]);
        }
        assert_eq!((budget.shown, hidden(&cars)), (40, nearest(40)));
    }
}
