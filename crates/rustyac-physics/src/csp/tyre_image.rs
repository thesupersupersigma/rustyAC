// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 31: acs.exe's `Tyre` (0x858 bytes) as bytes, for the record tyre step's pieces,
//! which read and write the Tyre by offset as CSP does (`t2fc` = Tyre+0x2fc). The port's
//! [`VanillaTyre`] has acs's members under their names (acs.exe's PDB layout, docs/map/tyre.md);
//! [`put`] writes them into the image at acs's offsets and [`take`] reads them back. Bytes no member
//! covers (padding CSP keeps its own values in: +0x54, +0x5a2..+0x5a8, +0x654, ...) and the pointers
//! (hub, surfaceDef, car, rayCaster) and curves are left alone: the image keeps them between steps.

use crate::tyre::VanillaTyre;

pub const SIZE: usize = 0x858;

macro_rules! members {
    ($put:ident, $take:ident, $t:ident; $($at:literal $kind:ident $($path:ident).+;)*) => {
        /// The port's members into the image.
        pub fn $put($t: &mut VanillaTyre, img: &mut [u8; SIZE]) {
            $( members!(@put $kind, img, $at, $($path).+); )*
        }
        /// The image's members back into the port.
        pub fn $take(img: &[u8; SIZE], $t: &mut VanillaTyre) {
            $( members!(@take $kind, img, $at, $($path).+); )*
        }
    };
    (@put f32, $img:ident, $at:literal, $($p:ident).+) => { $img[$at..$at + 4].copy_from_slice(&$($p).+.to_le_bytes()) };
    (@put i32, $img:ident, $at:literal, $($p:ident).+) => { $img[$at..$at + 4].copy_from_slice(&$($p).+.to_le_bytes()) };
    (@put f64, $img:ident, $at:literal, $($p:ident).+) => { $img[$at..$at + 8].copy_from_slice(&$($p).+.to_le_bytes()) };
    (@put bool, $img:ident, $at:literal, $($p:ident).+) => { $img[$at] = $($p).+ as u8 };
    (@put v3, $img:ident, $at:literal, $($p:ident).+) => {
        for (k, v) in [$($p).+.x, $($p).+.y, $($p).+.z].iter().enumerate() { $img[$at + 4 * k..$at + 4 * k + 4].copy_from_slice(&v.to_le_bytes()) }
    };
    (@put a3, $img:ident, $at:literal, $($p:ident).+) => {
        for (k, v) in $($p).+.iter().enumerate() { $img[$at + 4 * k..$at + 4 * k + 4].copy_from_slice(&v.to_le_bytes()) }
    };
    (@put m44, $img:ident, $at:literal, $($p:ident).+) => {
        for (k, v) in $($p).+.m.iter().flatten().enumerate() { $img[$at + 4 * k..$at + 4 * k + 4].copy_from_slice(&v.to_le_bytes()) }
    };
    (@take f32, $img:ident, $at:literal, $($p:ident).+) => { $($p).+ = f32::from_le_bytes($img[$at..$at + 4].try_into().unwrap()) };
    (@take i32, $img:ident, $at:literal, $($p:ident).+) => { $($p).+ = i32::from_le_bytes($img[$at..$at + 4].try_into().unwrap()) };
    (@take f64, $img:ident, $at:literal, $($p:ident).+) => { $($p).+ = f64::from_le_bytes($img[$at..$at + 8].try_into().unwrap()) };
    (@take bool, $img:ident, $at:literal, $($p:ident).+) => { $($p).+ = $img[$at] != 0 };
    (@take v3, $img:ident, $at:literal, $($p:ident).+) => {{
        let f = |k: usize| f32::from_le_bytes($img[$at + 4 * k..$at + 4 * k + 4].try_into().unwrap());
        ($($p).+.x, $($p).+.y, $($p).+.z) = (f(0), f(1), f(2));
    }};
    (@take a3, $img:ident, $at:literal, $($p:ident).+) => {
        for (k, v) in $($p).+.iter_mut().enumerate() { *v = f32::from_le_bytes($img[$at + 4 * k..$at + 4 * k + 4].try_into().unwrap()) }
    };
    (@take m44, $img:ident, $at:literal, $($p:ident).+) => {
        for (k, v) in $($p).+.m.iter_mut().flatten().enumerate() { *v = f32::from_le_bytes($img[$at + 4 * k..$at + 4 * k + 4].try_into().unwrap()) }
    };
}

// SCTM members (+0x660), when the tyre's model is its own SCTM; else the image keeps its bytes.
macro_rules! sctm {
    ($put:ident, $take:ident; $($at:literal $field:ident;)*) => {
        fn $put(s: Option<&mut crate::tyre::VanillaSctm>, img: &mut [u8; SIZE]) {
            if let Some(s) = s {
                $( img[$at..$at + 4].copy_from_slice(&s.$field.to_le_bytes()); )*
                img[0x828] = s.use_smooth_d_camber_curve as u8;
            }
        }
        fn $take(img: &[u8; SIZE], s: Option<&mut crate::tyre::VanillaSctm>) {
            if let Some(s) = s {
                $( s.$field = f32::from_le_bytes(img[$at..$at + 4].try_into().unwrap()); )*
                s.use_smooth_d_camber_curve = img[0x828] != 0;
            }
        }
    };
}

sctm! { put_sctm, take_sctm;
    0x668 ls_mult_y; 0x66c ls_exp_y; 0x670 ls_mult_x; 0x674 ls_exp_x; 0x678 fz0; 0x67c max_slip0; 0x680 max_slip1;
    0x684 asy; 0x688 falloff_speed; 0x68c speed_sensitivity; 0x690 camber_gain; 0x694 dcamber0; 0x698 dcamber1;
    0x69c cf_x_mult; 0x7a0 pressure_cf_gain; 0x7a4 brake_dx_mod; 0x82c d_camber_blend; 0x830 combined_factor;
}

members! { put_members, take_members, t;
    0x0 f32 t.inputs.brake_torque; 0x4 f32 t.inputs.hand_brake_torque; 0x8 f32 t.inputs.electric_torque;
    0xc f32 t.data.width; 0x10 f32 t.data.radius; 0x14 f32 t.data.k; 0x18 f32 t.data.d; 0x1c f32 t.data.angular_inertia;
    0x20 f32 t.data.thermal_friction_k; 0x24 f32 t.data.thermal_rolling_k; 0x28 f32 t.data.thermal_rolling_surface_k;
    0x2c f32 t.data.grain_threshold; 0x30 f32 t.data.blister_threshold; 0x34 f32 t.data.grain_gamma;
    0x38 f32 t.data.blister_gamma; 0x3c f32 t.data.grain_gain; 0x40 f32 t.data.blister_gain; 0x44 f32 t.data.rim_radius;
    0x48 f32 t.data.optimum_temp; 0x4c f32 t.data.softness_index; 0x50 f32 t.data.radius_raise_k;
    0x58 i32 t.model_data.version; 0x5c f32 t.model_data.dy0; 0x60 f32 t.model_data.dy1; 0x64 f32 t.model_data.dx0;
    0x68 f32 t.model_data.dx1; 0x6c f32 t.model_data.fz0; 0x70 f32 t.model_data.flex_k;
    0x74 f32 t.model_data.speed_sensitivity; 0x78 f32 t.model_data.relaxation_length; 0x7c f32 t.model_data.rr0;
    0x80 f32 t.model_data.rr1; 0x84 f32 t.model_data.rr_sa; 0x88 f32 t.model_data.rr_sr; 0x8c f32 t.model_data.rr_slip;
    0x90 f32 t.model_data.camber_gain; 0x94 f32 t.model_data.pressure_spring_gain;
    0x98 f32 t.model_data.pressure_flex_gain; 0x9c f32 t.model_data.pressure_rr_gain;
    0xa0 f32 t.model_data.pressure_gain_d; 0xa4 f32 t.model_data.ideal_pressure; 0xa8 f32 t.model_data.pressure_ref;
    0x130 f32 t.model_data.dcamber0; 0x134 f32 t.model_data.dcamber1; 0x238 f32 t.model_data.ls_mult_y;
    0x23c f32 t.model_data.ls_exp_y; 0x240 f32 t.model_data.ls_mult_x; 0x244 f32 t.model_data.ls_exp_x;
    0x248 f32 t.model_data.max_wear_km; 0x24c f32 t.model_data.max_wear_mult; 0x250 f32 t.model_data.asy;
    0x254 f32 t.model_data.cf_x_mult; 0x258 f32 t.model_data.brake_dx_mod;
    0x2e0 bool t.model_data.use_smooth_d_camber_curve; 0x2e4 f32 t.model_data.combined_factor;
    0x2e8 f32 t.status.depth; 0x2ec f32 t.status.load; 0x2f0 f32 t.status.camber_rad; 0x2f4 f32 t.status.slip_angle_rad;
    0x2f8 f32 t.status.slip_ratio; 0x2fc f32 t.status.angular_velocity; 0x300 f32 t.status.fy; 0x304 f32 t.status.fx;
    0x308 f32 t.status.mz; 0x30c bool t.status.is_locked; 0x310 f32 t.status.slip_factor; 0x314 f32 t.status.nd_slip;
    0x318 f32 t.status.dist_to_ground; 0x31c f32 t.status.dy; 0x320 f32 t.status.dx; 0x324 f32 t.status.d;
    0x328 f32 t.status.dirty_level; 0x32c f32 t.status.rolling_resistence; 0x330 f32 t.status.thermal_input;
    0x334 f32 t.status.feedback_torque; 0x338 f32 t.status.loaded_radius; 0x33c f32 t.status.effective_radius;
    0x340 f32 t.status.live_radius; 0x344 f32 t.status.pressure_static; 0x348 f32 t.status.pressure_dynamic;
    0x350 f64 t.status.virtual_km; 0x358 a3 t.status.last_temp_imo; 0x364 f32 t.status.peak_sa;
    0x368 f64 t.status.grain; 0x370 f64 t.status.blister; 0x378 f32 t.status.inflation; 0x380 f64 t.status.flat_spot;
    0x388 f32 t.status.last_grain; 0x38c f32 t.status.last_blister; 0x390 f32 t.status.normalized_slide_x;
    0x394 f32 t.status.normalized_slide_y; 0x398 f32 t.status.final_dy; 0x39c f32 t.status.wear_mult;
    0x3a8 m44 t.world_rotation; 0x3e8 v3 t.unmodified_contact_point; 0x3f4 v3 t.contact_point;
    0x400 v3 t.contact_normal; 0x41c f32 t.abs_override;
    0x420 i32 t.thermal_model.elements; 0x424 i32 t.thermal_model.stripes; 0x440 f64 t.thermal_model.phase;
    0x448 f32 t.thermal_model.patch_data.surface_transfer; 0x44c f32 t.thermal_model.patch_data.patch_transfer;
    0x450 f32 t.thermal_model.patch_data.patch_core_transfer; 0x454 f32 t.thermal_model.patch_data.internal_core_transfer;
    0x458 f32 t.thermal_model.patch_data.cool_factor_gain; 0x45c f32 t.thermal_model.core_temp;
    0x4e0 bool t.thermal_model.is_active; 0x4e4 f32 t.thermal_model.thermal_mult_d;
    0x4e8 f32 t.thermal_model.practical_temp; 0x4ec f32 t.thermal_model.camber_spread_k;
    0x4f8 f32 t.thermal_model.core_t_input; 0x538 f32 t.ai_mult;
    0x548 f32 t.slip_provider.brush_model.cf; 0x54c f32 t.slip_provider.brush_model.xu;
    0x550 f32 t.slip_provider.brush_model.cf1; 0x554 f32 t.slip_provider.brush_model.fz0;
    0x558 f32 t.slip_provider.brush_model.max_slip0; 0x55c f32 t.slip_provider.brush_model.max_slip1;
    0x560 f32 t.slip_provider.brush_model.falloff_speed; 0x564 f32 t.slip_provider.asy;
    0x568 i32 t.slip_provider.version; 0x56c f32 t.slip_provider.maximum; 0x570 f32 t.slip_provider.max_slip;
    0x578 bool t.external_inputs.is_active; 0x57c f32 t.external_inputs.load;
    0x580 f32 t.external_inputs.slip_angle; 0x584 f32 t.external_inputs.slip_ratio;
    0x588 v3 t.road_right; 0x594 v3 t.road_heading; 0x5a0 bool t.use_load_for_vkm; 0x5a1 bool t.driven;
    0x5b0 f32 t.old_angular_velocity; 0x5b4 f32 t.total_slide_velocity; 0x5b8 m44 t.local_wheel_rotation;
    0x5f8 v3 t.world_position; 0x604 f32 t.sliding_velocity_y; 0x608 f32 t.sliding_velocity_x;
    0x60c f32 t.road_velocity_x; 0x610 f32 t.road_velocity_y; 0x614 f32 t.total_hub_velocity;
    0x618 f32 t.r_sliding_velocity_x; 0x61c f32 t.r_sliding_velocity_y; 0x628 i32 t.index;
    0x648 i32 t.current_compound_index; 0x64c bool t.tyre_blankets_on; 0x650 f32 t.flat_spot_k;
    0x848 f32 t.explosion_temperature; 0x84c f32 t.blanket_temperature;
    0x850 f32 t.pressure_temperature_gain; 0x854 f32 t.local_mx;
}

/// The port's tyre into the image (its members, the SCTM's when the tyre has its own).
pub fn put(t: &mut VanillaTyre, img: &mut [u8; SIZE]) {
    put_members(t, img);
    put_sctm(t.tyre_model.sctm(), img);
}

/// The image back into the port's tyre.
pub fn take(img: &[u8; SIZE], t: &mut VanillaTyre) {
    take_members(img, t);
    take_sctm(img, t.tyre_model.sctm());
}

/// A field of the image, as the pieces read it.
pub fn f(img: &[u8; SIZE], at: usize) -> f32 {
    f32::from_le_bytes(img[at..at + 4].try_into().unwrap())
}

/// Write a field of the image, as the pieces' outputs say.
pub fn set(img: &mut [u8; SIZE], at: usize, v: f32) {
    img[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every member written lands at its offset and comes back; bytes no member covers stay.
    #[test]
    fn round_trip() {
        let mut t = VanillaTyre::new();
        t.status.angular_velocity = 12.5;
        t.status.virtual_km = 3.25;
        t.contact_point.y = -0.75;
        t.slip_provider.brush_model.falloff_speed = 0.125;
        t.index = 2;
        t.tyre_model.sctm().unwrap().asy = 0.5;
        let mut img = [0xabu8; SIZE];
        put(&mut t, &mut img);
        assert_eq!((f(&img, 0x2fc), f(&img, 0x3f8), f(&img, 0x560), f(&img, 0x684)), (12.5, -0.75, 0.125, 0.5));
        assert_eq!(f64::from_le_bytes(img[0x350..0x358].try_into().unwrap()), 3.25);
        assert_eq!((img[0x628], img[0x54], img[0x5a2], img[0x654]), (2, 0xab, 0xab, 0xab));
        set(&mut img, 0x2fc, -1.0);
        set(&mut img, 0x684, 2.0);
        take(&img, &mut t);
        assert_eq!((t.status.angular_velocity, t.tyre_model.sctm().unwrap().asy), (-1.0, 2.0));
    }
}
