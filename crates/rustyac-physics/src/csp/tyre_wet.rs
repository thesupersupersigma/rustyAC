// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 40, piece 9: CSP's wet grip, dwrite.dll 4305's +0x8cc4c0, which its stepDirtyLevel
//! hook (+0x6a65e0) calls for every car whose record has byte +0xb6 set (all of ours, dry or not):
//! the grip left by the water on the tyre (t+0x54), tread depth, speed, load and road, applied to the
//! forces, and an upright push at the hub. A rear wheel stands in less water where a front wheel
//! cleared it ([`Trails`], +0xb43d80 / +0xb439e0 write them, +0xb44200 reads them). `o` is the
//! record's +0x210 object, offsets `t+` the acs Tyre's.

// CSP's compares: a NaN takes the branch the negated form says
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use super::heap::{Heap, Mem};
use super::lut::{maxss, minss};
use crate::car::performance_meter::cvttsd2si32;
use rustyac_math::csp::{acosf, cosf, expf, powf};
use rustyac_math::pure::tanf;

/// CSP's list at +0x28177c0: 0x560 bytes a car, by the car's index (car+0x3238). Four wheels of 0x150
/// bytes: 16 depths, 16 strengths (+0x40), 16 points x, z (+0x80), 16 inverse squared lengths (+0x100),
/// the current one (+0x140), the timer (+0x144), the last place (+0x148). Then the bounds (+0x540: min x,
/// min z, max x, max z), the height (+0x550), byte +0x554 (the bounds are stale) and +0x555 (in use).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Trails(pub Vec<u32>);

const CAR: usize = 0x560 / 4;
const WHEEL: usize = 0x150 / 4;

/// acs's Tyre fields +0xb43d80 reads: the front wheel's contact (t+0x3f4), place (t+0x5f8, +0x600),
/// load (t+0x2ec) and wheel (t+0x628)
struct Front {
    contact: [f32; 3],
    place: [f32; 2],
    load: f32,
    wheel: usize,
}

impl Trails {
    /// The list as CSP leaves it after the load (+0xb446d0) for `cars` cars: all zero.
    pub fn new(cars: usize) -> Trails {
        Trails(vec![0; cars * CAR])
    }
    fn f(&self, at: usize) -> f32 {
        f32::from_bits(self.0[at])
    }
    fn set(&mut self, at: usize, v: f32) {
        self.0[at] = v.to_bits();
    }
    fn set_point(&mut self, at: usize, k: usize, c: [f32; 3]) {
        self.set(at + 0x20 + 2 * k, c[0]);
        self.set(at + 0x21 + 2 * k, c[2]);
    }

    /// +0xb439e0 on the wheel at word `at`: 0 nothing, 1 the current point moved, 2 or 3 the list changed
    fn lay(&mut self, at: usize, t: &Front, depth: f32, strength: f32) -> u32 {
        let (now, timer) = (at + 0x50, at + 0x51);
        let mut changed = 0;
        let (x, z) = (t.place[0] - self.f(at + 0x52), t.place[1] - self.f(at + 0x53));
        if z * z + x * x >= 10000.0 {
            self.0[at..at + 0x20].fill(0);
            self.0[at + 0x20..at + 0x40].fill(f32::MAX.to_bits());
            self.0[now..now + 2].fill(0);
            changed = 2;
        }
        self.set(at + 0x52, t.place[0]);
        self.set(at + 0x53, t.place[1]);
        for k in at + 0x10..at + 0x20 {
            self.set(k, self.f(k) - 0.001);
        }
        let time = self.f(timer);
        if !(time >= 0.0) {
            let time = time + 0.003;
            self.set(timer, if time >= 0.0 { f32::MAX } else { time });
            return changed;
        }
        let k = self.0[now] as usize;
        if !(depth > 0.0) {
            if !(0.0 >= self.f(at + k)) {
                // the front wheel left the water: two dry points end the trail
                for step in 1..3 {
                    let k = (k + step) % 16;
                    self.0[now] = k as u32;
                    self.0[at + k] = 0;
                    self.set_point(at, k, t.contact);
                }
                self.set(timer, -0.1875);
            }
            return changed;
        }
        self.set_point(at, k, t.contact);
        self.set(at + k, depth);
        self.set(at + 0x10 + k, strength);
        let last = (k + 15) % 16;
        let (x, z) = (self.f(at + 0x20 + 2 * last) - self.f(at + 0x20 + 2 * k), self.f(at + 0x21 + 2 * last) - self.f(at + 0x21 + 2 * k));
        self.set(at + 0x40 + last, 1.0 / maxss(z * z + x * x, f32::MIN_POSITIVE));
        // ucomiss/jne: a NaN counts as 0
        if time == 0.0 || time.is_nan() {
            changed = 2;
        }
        let time = time + 0.003;
        self.set(timer, time);
        if time > 0.1875 {
            self.0[now] = ((k + 1) % 16) as u32;
            self.0[timer] = 0;
            changed
        } else {
            changed + 1
        }
    }

    /// +0xb43d80 (its drawing left out): the front wheel `t` of car `car` lays its trail
    fn step(&mut self, car: usize, t: &Front, depth: f32, strength: f32) {
        let base = car * CAR;
        let at = base + WHEEL * t.wheel;
        let bound = base + 0x150;
        match self.lay(at, t, depth, strength) {
            0 => {}
            1 => {
                let k = self.0[at + 0x50] as usize;
                for axis in 0..2 {
                    let p = self.f(at + 0x20 + 2 * k + axis);
                    self.set(bound + axis, minss(self.f(bound + axis), p));
                    let old = self.f(bound + 2 + axis);
                    self.set(bound + 2 + axis, if axis == 0 { maxss(p, old) } else { maxss(old, p) });
                }
            }
            _ => self.0[base + 0x155] = self.0[base + 0x155] & !0xff | 1,
        }
        if !(0.0 >= t.load) {
            self.set(base + 0x154, t.contact[1]);
        }
        // CSP passes the front wheel, so this never runs: no car's trail but the first's counts
        if self.0[base + 0x155] & 0xff != 0 && t.wheel == 3 {
            let (mut hi, mut lo) = ([0.0f32; 4], [0.0f32; 4]);
            for wheel in 0..4 {
                for row in 0..8 {
                    for lane in 0..4 {
                        let v = self.f(base + WHEEL * wheel + 0x20 + 4 * row + lane);
                        if wheel == 0 && row == 0 {
                            (hi[lane], lo[lane]) = (v, v);
                        } else {
                            (hi[lane], lo[lane]) = (maxss(v, hi[lane]), minss(v, lo[lane]));
                        }
                    }
                }
            }
            let high = maxss(hi[2], hi[0]);
            for (k, v) in [minss(lo[2], lo[0]), minss(lo[3], lo[1]), high, maxss(hi[3], hi[1])].into_iter().enumerate() {
                self.set(bound + k, v);
            }
            self.0[base + 0x155] = self.0[base + 0x155] & !0xffff | (!(high >= 1e20) as u32) << 8;
        }
    }

    /// +0xb44200: how much water the trails of the cars near by took from under car `car`'s wheel
    /// `wheel` of radius `r` (t+0xc) at `contact`; `cars` the cars' places (car+0x1120)
    fn cleared(&self, cars: &[[f32; 3]], car: usize, wheel: usize, contact: [f32; 3], r: f32) -> f32 {
        let (mut best, mut depth) = (f32::MAX, 0.0);
        let [x, y, z] = contact;
        for (other, base) in (0..self.0.len() / CAR).map(|k| (k, k * CAR)) {
            let b = |k: usize| self.f(base + 0x150 + k);
            let near = || {
                let d: [f32; 3] = std::array::from_fn(|k| cars[car][k] - cars[other][k]);
                let far = (d[1] * d[1] + d[0] * d[0]) + d[2] * d[2] >= 10000.0;
                !far && self.0[base + 0x155] & 0xff00 != 0 && x >= b(0) && z >= b(1) && !(x > b(2)) && !(z > b(3)) && !((y - b(4)).abs() >= 20.0)
            };
            // the first car's trail is looked at whatever its bounds say
            if other != 0 && !near() {
                continue;
            }
            for w in (0..4).filter(|&w| other != car || w != wheel) {
                let at = base + WHEEL * w;
                let now = self.0[at + 0x50] as usize;
                for step in 1..16 {
                    let (a, c) = ((now + step) & 15, (now + step + 1) & 15);
                    let left = |k: usize| self.f(at + 0x10 + k) * self.f(at + k);
                    let (wa, wc) = (left(a), left(c));
                    if !(wa > 0.0 && wc > 0.0) {
                        continue;
                    }
                    let p = |k: usize| [self.f(at + 0x20 + 2 * k), self.f(at + 0x21 + 2 * k)];
                    let (pa, pc) = (p(a), p(c));
                    let d = [pc[0] - pa[0], pc[1] - pa[1]];
                    let s = ((x - pa[0]) * d[0] + (z - pa[1]) * d[1]) * self.f(at + 0x40 + a);
                    let s = if s >= 0.0 { minss(s, 1.0) } else { 0.0 };
                    let (gx, gz) = (x - (pa[0] + d[0] * s), z - (pa[1] + d[1] * s));
                    let dist = gz * gz + gx * gx;
                    if !(dist >= best) {
                        (best, depth) = (dist, (wc - wa) * s + wa);
                    }
                }
            }
        }
        if best >= r * r {
            return 0.0;
        }
        maxss(1.0 - best.sqrt() * (1.0 / r), 0.0) * depth
    }
}

/// What the wet grip reads or calls that is not on the heap.
pub struct WetEnv<'a> {
    /// the Tyre's getDY (+0x6aabf0)
    pub dy: &'a dyn Fn(f32) -> f32,
    /// the grip (+0x90) of the surface t+0x410 points to
    pub surface: &'a dyn Fn(usize) -> f32,
    /// the track's dynamic grip ([car+0x138] → +0x198 → +0x128); the rain (CSP's global +0x2821430 → +0x20)
    pub grip: f32,
    pub rain: f32,
    /// the cars' places, car+0x1120, by index
    pub cars: &'a [[f32; 3]],
    pub trails: &'a std::sync::Mutex<Trails>,
    /// CSP's globals +0x27462a8 (the exponent, 0: worked out), +0x27462ac, +0x27462b0 (0, 0.001, 0.0005;
    /// only its debug page +0x72b710 sets them)
    pub feel: [f32; 3],
    /// the exponent's source: the car avatar's object at +8, its +0x1c and +0x28
    pub avatar: Option<[f32; 2]>,
    /// the hub's addForceAtPos (t+0x3a0's slot +0x18) at t+0x3f4, not driven, its last argument 1
    pub push: &'a dyn Fn([f32; 3], [f32; 3]),
}

/// What it computes for others: the tread left (written to the car avatar's drawn state) and, for car
/// 0's debug page, the water and the road's part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wet {
    pub tread: f32,
    pub water: f32,
    pub road: f32,
}

fn clamp01(x: f32) -> f32 {
    if x >= 0.0 { minss(x, 1.0) } else { 0.0 }
}

/// +0x8cc4c0 on the Tyre `t` and the object `o` (None: the Tyre has no car or byte e+0xb6 is clear). Writes
/// t+0x300, +0x304, +0x31c, +0x320, o+0x2288 and +0x2298 (+ 4·wheel) and, for a front wheel, o+0x7d4.
pub fn wet_grip(h: &mut Heap, env: &WetEnv, o: usize, t: usize) -> Option<Wet> {
    let car = h.ptr(t + 0x640);
    if car == 0 || h.u8(h.ptr(o) + 0xb6) == 0 {
        return None;
    }
    // the tread under the contact, by the wheel's turn
    let w = h.i32(t + 0x628) as usize;
    let sectors = h.i32(o + 0x244) as f64;
    let turns = h.f64(t + 0x440) * f64::from_bits(0x3fc4_5f30_b4e4_e30a) * sectors;
    let whole = turns / sectors;
    // +0x8cc535: floor, a value past an i64 (or NaN) as it is
    let sector = cvttsd2si32(turns - if whole.abs() < 9.2e18 { whole.floor() } else { whole } * sectors);
    let (list, end) = (h.ptr(o + 0x38 + 24 * w), h.ptr(o + 0x40 + 24 * w));
    let worn = if list == end {
        0.0
    } else {
        let n = ((end - list) / 4) as i32;
        h.f32(list + 4 * if sector >= 0 { sector.min(n - 1) } else { 0 } as usize) * 0.001
    };
    let entry = h.ptr(o + 0x20) + 4 * (w / 2);
    let drain = h.f32(entry + 0x558);
    let wide = h.f32(o + 0x7b4 + 4 * w) * h.f32(entry + 0x560);
    let tread = maxss(h.f32(entry + 0x550) - worn, 0.001);
    let mut water = h.f32(t + 0x54);
    let (a, b) = (h.f32(t + 0x60c), h.f32(t + 0x610));
    let speed = (b * b + a * a).sqrt();
    if w > 1 {
        let front = car + 0xb28 + 0x858 * (w - 2);
        let left = water - (water / ((wide + 1.0) * 0.7) * (1.0 - drain) + minss(tread, water) * drain);
        let flow = (left * 19.612).sqrt();
        let strength = if flow > 0.0 {
            let x = h.f32(front + 0xc) * 0.5 / flow * 0.333_333_34;
            if x >= 0.0 { minss(x, 1.0) } else { 0.0 }
        } else {
            1.0
        };
        let index = h.u32(car + 0x3238) as usize;
        let v = |at: usize| [h.f32(at), h.f32(at + 4), h.f32(at + 8)];
        let ahead = Front { contact: v(front + 0x3f4), place: [h.f32(front + 0x5f8), h.f32(front + 0x600)], load: h.f32(front + 0x2ec), wheel: h.i32(front + 0x628) as usize };
        // only here does a wheel touch another car's part (the lock is short: the cars step on the pool)
        let mut trails = env.trails.lock().unwrap();
        trails.step(index, &ahead, left, strength);
        water = maxss(water - trails.cleared(env.cars, index, w, v(t + 0x3f4), h.f32(t + 0xc)), 0.0);
    }
    let damp = clamp01(0.5 - cosf(minss(water, 0.0006) * f32::from_bits(0x45a3_9fe7)) * 0.5);
    let deep = clamp01(water * f32::from_bits(0x4450_5555));
    let load = h.f32(t + 0x2ec);
    let lift = (load * load * f32::from_bits(0x33a5_b36e) + 0.36).sqrt();
    let k = ((f32::from_bits(0x3c49_afe2) - water) + 0.05) / ((tread - water) + 0.05);
    let k = k * k * k;
    let k = k * k;
    let k = powf((water - 0.0012) * 1000.0 + 1.0, 1.3) * (k * k);
    let plane = k * h.f32(t + 0xc) * f32::from_bits(0x375f_b23b) + k * f32::from_bits(0x34a1_0fb1);
    let plane = maxss(plane / (drain * wide * 10.0 + 0.3), 0.0);
    let dust = h.u8(t + 0x419) as f32;
    let wet = (water > 0.0002) as u32 as f32;
    // the road
    let s = 1.0 / (expf((h.f32(t + 0x62c) - 1.2) * -13.0) + 1.0);
    let part = (1.5 - (1.0 - maxss(env.grip, 0.9)) * 15.0) * (1.0 - s * s);
    let road = 1.0 - part * (maxss(1.2 - (env.surface)(h.ptr(t + 0x410)), 0.0) * (damp * env.rain));
    let film = 0.05 - cosf(minss(water, 0.0008) * f32::from_bits(0x4575_6fdb)) * 0.05;
    let film = 1.0 - film / expf(tread * f32::from_bits(0x4532_9249) * drain);
    let soft = 1.0 - (env.dy)(3000.0) * f32::from_bits(0x3cc0_c0c0);
    let soft = if soft >= 0.1 { minss(soft, 1.0) } else { 0.1 };
    let hold = expf(-(powf(1.15 / lift * speed, deep * 0.5 + 3.0) * plane));
    let grip = (0.97 - dust * f32::from_bits(0x3b15_9388) * wet) * (film * hold) * (((soft - 1.0) * damp + 1.0) * road) + 0.03;
    h.set_f32(o + 0x2288 + 4 * w, grip);
    h.set_f32(o + 0x2298 + 4 * w, grip);
    let (t31c, t320) = (h.f32(t + 0x31c), h.f32(t + 0x320));
    for at in [0x304, 0x300, 0x320, 0x31c] {
        h.set_f32(t + at, h.f32(t + at) * grip);
    }
    let force = (t320 * t320 + t31c * t31c).sqrt();
    let depth = h.f32(t + 0x2e8);
    if depth > 0.0 && force > 0.0 {
        let r = h.f32(t + 0x10);
        let angle = tanf(acosf((r - minss(water * f32::from_bits(0x3eaa_7efa) + depth, r)) / r));
        let push = angle * ((0.97 - hold * 0.97) * load / force);
        let v = [0x594, 0x598, 0x59c].map(|at| h.f32(t + at));
        let k = 1.0 / ((v[1] * v[1] + v[0] * v[0]) + v[2] * v[2]).sqrt();
        (env.push)(v.map(|x| x * k * push), [0x3f4, 0x3f8, 0x3fc].map(|at| h.f32(t + at)));
    }
    if w < 2 {
        let [fixed, fast, slow] = env.feel;
        let exponent = match env.avatar {
            _ if !(fixed == 0.0 || fixed.is_nan()) => fixed,
            Some([scale, level]) => {
                let x = clamp01((level - 0.96) * f32::from_bits(0x41c7_fff9)) * 0.15;
                let low = 1.0 - x;
                ((x + 0.5) - low) * scale + low
            }
            None => 0.7,
        };
        let now = powf(grip, exponent) * h.f32(o + 0x21c0 + 4 * w);
        let old = h.f32(o + 0x7d4);
        let rate = if now > 0.999 || !(now >= old) { fast } else { slow };
        h.set_f32(o + 0x7d4, (now - old) * rate + old);
    }
    Some(Wet { tread: tread * drain, water, road })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trails_clear_water() {
        let mut trails = Trails::new(2);
        let at = |x: f32, wheel| Front { contact: [x, 0.0, 5.0], place: [x, 5.0], load: 3000.0, wheel };
        // 1 cm a step: the timer ends a point after 63 steps (0.1875 at 0.003 a step), the list moves on
        for car in 0..2 {
            for k in 0..200 {
                trails.step(car, &at(k as f32 * 0.01, 0), 0.002, 1.0);
            }
        }
        assert_eq!(trails.0[0x50], 3);
        let cars = [[0.0; 3]; 2];
        let cleared = |t: &Trails, car, wheel, z| t.cleared(&cars, car, wheel, [1.0, 0.0, z], 0.3);
        // on the first car's trail: what its points kept (strength 1 less 0.001 a step) of 2 mm; 0.4 m beside it nothing
        let on = cleared(&trails, 1, 2, 5.0);
        assert!(on > 0.0015 && on < 0.002, "{on}");
        assert_eq!(cleared(&trails, 1, 2, 5.4), 0.0);
        // the second car's is stale but never in use (CSP passes a front wheel): the first car's wheel 0 skips its own
        assert_eq!((trails.0[CAR + 0x155], cleared(&trails, 0, 0, 5.0)), (1, 0.0));
        for wheel in 1..4 {
            trails.step(1, &at(1.99, wheel), 0.002, 1.0);
        }
        assert_eq!(trails.0[CAR + 0x155], 0x100);
        assert!(cleared(&trails, 0, 0, 5.0) > 0.0015);
    }
}
