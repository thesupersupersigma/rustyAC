// SPDX-License-Identifier: GPL-3.0-or-later

//! Task Q3 (C4b-2, `bumpstops.ini`): how CSP's list of bump-stop curves grows (dwrite.dll 4305 +0x8200c0,
//! MSVC's `std::vector<std::vector<(f32, f32)>>` putting a copy of a curve into a full list) and what it
//! calls, written by address (csp::ram).

use super::ram::{unproven, Port, Ram, Regs, Ret, Unported};

pub const PORTS: &[Port] = &[
    Port { rva: 0x82_00c0, name: "bump-stop list growth", ends: &[], run: grow },
    Port { rva: 0x82_0300, name: "bump-stop list's new block", ends: &[], run: |m, g| {
        let [list, block, count, capacity] = [0, 1, 2, 3].map(|n| g.arg(m, n));
        change(m, list, block, count, capacity);
        Ok(Ret::default())
    } },
    Port { rva: 0x14a_2070, name: "curve copy", ends: &[], run: |m, g| {
        let (to, from) = (g.arg(m, 0), g.arg(m, 1));
        copy(m, to, from);
        Ok(Ret::ptr(to))
    } },
    Port { rva: 0x4c_3c90, name: "curves moved", ends: &[], run: |m, g| {
        let [first, last, to] = [0, 1, 2].map(|n| g.arg(m, n));
        Ok(Ret::ptr(moved(m, first, last, to)))
    } },
    Port { rva: 0x2c_c330, name: "curve freed", ends: &[], run: |m, g| {
        let v = g.arg(m, 0);
        free(m, v);
        Ok(Ret::default())
    } },
];

/// The size of a `std::vector`: begin, end, end of the block.
const V: usize = 24;

/// +0x14a2070: a curve's copy in a block of its own size.
fn copy(m: &mut dyn Ram, to: usize, from: usize) {
    let (a, n) = (m.ptr(from), (m.ptr(from + 8) - m.ptr(from)) & !7);
    let block = if n == 0 { 0 } else { m.new_block(n) };
    for k in (0..n).step_by(8) {
        let point = m.u64(a + k);
        m.put(block + k, &point.to_le_bytes());
    }
    [block, block + n, block + n].iter().enumerate().for_each(|(k, &v)| m.put_ptr(to + 8 * k, v));
}

/// +0x4c3c90: the curves `first..last` to `to`, the old ones left empty; where the next would go.
fn moved(m: &mut dyn Ram, first: usize, last: usize, mut to: usize) -> usize {
    for at in (first..last).step_by(V) {
        for k in [0, 8, 16] {
            let v = m.ptr(at + k);
            m.put_ptr(at + k, 0);
            m.put_ptr(to + k, v);
        }
        to += V;
    }
    to
}

/// +0x2cc330: a curve's block freed, the curve empty.
fn free(m: &mut dyn Ram, v: usize) {
    let block = m.ptr(v);
    if block != 0 {
        let n = (m.ptr(v + 16) - block) & !7;
        m.delete_block(block, n);
        [0, 8, 16].iter().for_each(|k| m.put_ptr(v + k, 0));
    }
}

/// +0x820300: the list's old curves and block freed, the new block taken.
fn change(m: &mut dyn Ram, list: usize, block: usize, count: usize, capacity: usize) {
    let old = m.ptr(list);
    if old != 0 {
        (old..m.ptr(list + 8)).step_by(V).for_each(|v| free(m, v));
        let n = m.ptr(list + 16) - old;
        m.delete_block(old, n);
    }
    [block, block + V * count, block + V * capacity].iter().enumerate().for_each(|(k, &v)| m.put_ptr(list + 8 * k, v));
}

/// +0x8200c0 (list, where, curve): half as much room again, the curve's copy at `where`; its address.
fn grow(m: &mut dyn Ram, g: &Regs) -> Result<Ret, Unported> {
    let [list, at, curve] = [0, 1, 2].map(|n| g.arg(m, n));
    let (begin, end) = (m.ptr(list), m.ptr(list + 8));
    let (count, room) = ((end - begin) / V, (m.ptr(list + 16) - begin) / V);
    // unproven: CSP throws std::length_error past 2^64 / 24 curves; no list gets near it
    let capacity = (room + room / 2).max(count + 1);
    let block = m.new_block(V * capacity);
    let new = block + (at - begin);
    copy(m, new, curve);
    if at != end {
        static ONCE: std::sync::Once = std::sync::Once::new();
        unproven(&ONCE, "a bump-stop curve put before another");
    }
    moved(m, begin, at, block);
    moved(m, at, end, new + V);
    change(m, list, block, count + 1, capacity);
    Ok(Ret::ptr(new))
}
