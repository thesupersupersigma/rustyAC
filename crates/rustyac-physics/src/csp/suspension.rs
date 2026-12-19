// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C9 Resume 2: dwrite.dll 4305's double wishbone hooks. `Suspension::step` (+0x118a580, installed
//! by +0x289410) on a car with the physics extension, with the extension's +0x1b8 (DWB2 / damper LUTs)
//! and +0x1b0 (front travel LUT, +0x8473b0) blocks absent, the suspension's bit +0x34 clear and no
//! active actuator (all ten BDC cars): acs's step with a bump-stop rate of 500000, then a gyroscopic hub
//! torque. CSP also registers an `addForceAtPos` hook (+0x118a2d0, steer torque scaled by the rod's share
//! of the force) that never runs on these cars (a break there: 0 hits on BDC S14); not ported.

use crate::vecmath::Vec3f;

/// The bump-stop rate CSP's step uses in place of `bumpStopRate` (+0x10), dll +0x238c748.
pub const BUMP_STOP_RATE: f32 = 500000.0;

/// What the step hook reads of the wheel's acs tyre and the car.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wheel {
    /// Tyre +0x2fc `status.angularVelocity`
    pub omega: f32,
    /// Tyre +0x1c `data.angularInertia`
    pub inertia: f32,
    /// `min(|lastSteerPosition / steerRatio · 1.6666666|, 1)`: the share of a front wheel's torque
    /// that goes through `Suspension::addTorque` (the rest straight to the hub body)
    pub steer_share: f32,
}

/// The front share (car +0x3e34 over +0x178, dll +0x238ae00; `minss`: a NaN gives 1).
pub fn steer_share(last_steer_position: f32, steer_ratio: f32) -> f32 {
    let s = (last_steer_position / steer_ratio * f32::from_bits(0x3fd5_5555)).abs();
    if s < 1.0 { s } else { 1.0 }
}

/// The torque (+0x118b52d..+0x118b64a): the hub's x axis `x` (world matrix row 0) made unit and
/// scaled by the wheel speed, crossed with the hub's angular velocity `w`, times the inertia.
pub fn gyro_torque(x: Vec3f, w: Vec3f, wheel: &Wheel) -> Vec3f {
    let inv = 1.0 / crate::math::sqrtf((x.y * x.y + x.x * x.x) + x.z * x.z);
    let (nx, ny, nz) = (-(x.x * inv * wheel.omega), -(x.y * inv * wheel.omega), -(x.z * inv * wheel.omega));
    Vec3f::new(
        ((-ny) * w.z + w.y * nz) * wheel.inertia,
        ((-nz) * w.x + nx * w.z) * wheel.inertia,
        ((-nx) * w.y + w.x * ny) * wheel.inertia,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_and_torque() {
        assert_eq!(steer_share(0.0, 12.0), 0.0);
        assert_eq!(steer_share(-24.0, 12.0), 1.0);
        assert_eq!(steer_share(f32::NAN, 12.0), 1.0);
        // spin about x, hub turning about y: torque about z
        let t = gyro_torque(Vec3f::new(2.0, 0.0, 0.0), Vec3f::new(0.0, 1.0, 0.0), &Wheel { omega: 10.0, inertia: 0.5, steer_share: 0.0 });
        assert_eq!((t.x, t.y, t.z), (0.0, 0.0, 5.0));
    }
}
