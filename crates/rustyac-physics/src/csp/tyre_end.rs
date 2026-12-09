// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 22, the record tyre step's glue after Post RC: dwrite.dll 4305's tyre step
//! +0x6a0570 from +0x6a449e (Post RC's contact test) to +0x6a511d, where the step's common end
//! starts. G5 (+0x6a44a4) runs with a contact, G6 (+0x6a4fd9) without; both end in the same few
//! lines (+0x6a4f69). Offsets `t*` are the acs Tyre's.

use super::tyre_slip::SlipIn;

/// G6's zeroed Tyre fields (offset, bytes): the surface pointer +0x410, then +0x314, +0x300, +0x31c,
/// +0x2e8, +0x604 and +0x2f4.
pub const CLEARED: [(usize, usize); 7] = [(0x410, 8), (0x314, 4), (0x300, 8), (0x31c, 8), (0x2e8, 8), (0x604, 8), (0x2f4, 8)];

/// G6 (+0x6a4fd9 to +0x6a5051): no contact. [`CLEARED`] goes to zero and +0x8cae80
/// (`tyre_slip::slip_vel`) runs with no slip: xmm2 = xmm3 = 0 and the norm's exponent 2 (its answer
/// pair at rbp+0x18 is not read again). The rest of `s` is the object's, as for any call.
pub fn no_contact(s: SlipIn) -> SlipIn {
    SlipIn { a3: 0.0, speed: 0.0, exponent: 2.0, ..s }
}

/// The shared end (+0x6a4f69 to +0x6a511d): unless t+0x654 is set, wheels 0 to 3 put the contact
/// point t+0x3f4 in world space (the car body's slot +0x58) into the car debug data (+0x72d200's
/// thread object) at the offset returned.
pub fn debug_point(t654: i32, wheel: i32) -> Option<usize> {
    (t654 == 0 && (0..4).contains(&wheel)).then(|| 0x2400 + 12 * wheel as usize)
}
