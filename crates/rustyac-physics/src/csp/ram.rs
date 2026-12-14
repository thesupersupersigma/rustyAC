// SPDX-License-Identifier: GPL-3.0-or-later

//! Task Q3: memory a port of a CSP function reads and writes by address ([`Ram`]), the registers it was
//! called with ([`Regs`]), and the table from a function's address to its port ([`PORTS`]). A port written
//! this way runs unchanged on a [`Heap`] (the game) and on csp_oracle's overlay (`generic.rs`: the running
//! CSP's memory underneath, the port's writes kept aside), so its proof needs no code of its own.

use super::heap::{Heap, Mem};

/// [`Mem`] with writes and CSP's allocator.
pub trait Ram: Mem {
    fn put(&mut self, at: usize, data: &[u8]);
    /// CSP's allocator (+0x2bace0, its header before a block of 0x1000 bytes on included): a block nobody
    /// has written yet.
    fn new_block(&mut self, size: usize) -> usize;
    /// CSP's `delete` (+0x181a66c, that header looked up) with the size its callers pass; nothing at 0.
    fn delete_block(&mut self, at: usize, size: usize);
    fn put_f32(&mut self, at: usize, v: f32) {
        self.put(at, &v.to_le_bytes())
    }
    fn put_u32(&mut self, at: usize, v: u32) {
        self.put(at, &v.to_le_bytes())
    }
    fn put_u8(&mut self, at: usize, v: u8) {
        self.put(at, &[v])
    }
    fn put_ptr(&mut self, at: usize, v: usize) {
        self.put(at, &(v as u64).to_le_bytes())
    }
}

impl Ram for Heap {
    fn put(&mut self, at: usize, data: &[u8]) {
        self.write(at, data)
    }
    fn new_block(&mut self, size: usize) -> usize {
        self.alloc(size)
    }
    fn delete_block(&mut self, at: usize, _size: usize) {
        if at != 0 {
            self.free(at)
        }
    }
}

/// The registers at a function's entry, in the processor's order (rax, rcx, rdx, rbx, rsp, rbp, rsi,
/// rdi, r8 to r15), the low halves of xmm0 to xmm15, and where CSP's dll is (its globals and the
/// functions its vtables name are at `dll` + rva).
#[derive(Debug, Clone, Copy, Default)]
pub struct Regs {
    pub r: [usize; 16],
    pub x: [u64; 16],
    pub dll: usize,
    /// where acs.exe is
    pub acs: usize,
}

/// In a [`Port::rva`]: the address is acs.exe's, not CSP's (a vtable may hold either).
pub const ACS: usize = 0x4000_0000;

impl Regs {
    /// Integer argument `n` of Windows' x64 convention, from 0 (the fifth on are on the stack).
    pub fn arg(&self, m: &dyn Ram, n: usize) -> usize {
        match n {
            0 => self.r[1],
            1 => self.r[2],
            2 => self.r[8],
            3 => self.r[9],
            _ => m.ptr(self.stack(n)),
        }
    }
    /// A code address as [`Port::rva`] has it.
    pub fn rva(&self, at: usize) -> usize {
        if at.wrapping_sub(self.acs) < ACS / 8 { ACS | (at - self.acs) } else { at.wrapping_sub(self.dll) }
    }
    /// The address of argument `n` (4 on) on the stack.
    pub fn stack(&self, n: usize) -> usize {
        self.r[4] + 8 + 8 * n
    }
    /// The float argument in xmm`n`.
    pub fn f(&self, n: usize) -> f32 {
        f32::from_bits(self.x[n] as u32)
    }
}

/// What a port gives back besides its writes: rax and xmm0 with the width in bytes the function
/// returns in them (0: the register holds nothing a caller reads).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Ret {
    pub rax: (u64, usize),
    pub xmm0: (u64, usize),
}

impl Ret {
    pub fn f32(v: f32) -> Ret {
        Ret { xmm0: (v.to_bits() as u64, 4), ..Ret::default() }
    }
    pub fn ptr(v: usize) -> Ret {
        Ret { rax: (v as u64, 8), ..Ret::default() }
    }
    pub fn bool(v: bool) -> Ret {
        Ret { rax: (v as u64, 1), ..Ret::default() }
    }
}

/// A port reached a function (by [`Port::rva`]) that has none yet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Unported(pub usize);

pub type Run = fn(&mut dyn Ram, &Regs) -> Result<Ret, Unported>;

/// A ported piece of CSP: from its entry to its return, or to the first of `ends` for a piece inside a
/// function.
#[derive(Clone, Copy)]
pub struct Port {
    pub rva: usize,
    pub name: &'static str,
    pub ends: &'static [usize],
    pub run: Run,
}

/// Every port csp_oracle's checker can find by address.
pub const PORTS: &[&[Port]] = &[super::dampers::PORTS, super::bumpstops::PORTS, super::brakes::PORTS, super::arb::PORTS];

/// The method at `slot` (bytes) of `object`'s vtable, called with `object` and up to three more arguments.
pub fn virtual_call(m: &mut dyn Ram, g: &Regs, object: usize, slot: usize, rest: &[usize]) -> Result<Ret, Unported> {
    let rva = g.rva(m.ptr(m.ptr(object) + slot));
    let port = PORTS.iter().copied().flatten().find(|p| p.rva == rva).ok_or(Unported(rva))?;
    let mut called = Regs { dll: g.dll, acs: g.acs, ..Regs::default() };
    [object].iter().chain(rest).zip([1, 2, 8, 9]).for_each(|(&v, k)| called.r[k] = v);
    (port.run)(m, &called)
}

/// A branch no car and no forced case has run yet: its one log line, the first time.
pub fn unproven(once: &std::sync::Once, what: &str) {
    once.call_once(|| eprintln!("CSP physics: {what} (unproven)"));
}

/// A `std::vector` of points at `at`.
pub fn pairs(m: &dyn Ram, at: usize) -> Vec<[f32; 2]> {
    let begin = m.ptr(at);
    let n = m.ptr(at + 8).checked_sub(begin).expect("a vector that ends before it begins") / 8;
    let mut points = Vec::new();
    for k in 0..n {
        points.push([m.f32(begin + 8 * k), m.f32(begin + 8 * k + 4)]);
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A port on the game's side of [`Ram`]: the list of curves grown on a `Heap`.
    #[test]
    fn a_port_runs_on_a_heap() {
        let mut h = Heap::default();
        let [list, curves, curve, points, stack] = [24, 24, 24, 16, 64].map(|n| h.alloc(n));
        for (at, vector, n) in [(curve, points, 16), (curves, 0, 0)] {
            [vector, vector + n, vector + n].iter().enumerate().for_each(|(k, &v)| h.put_ptr(at + 8 * k, v));
        }
        [curves, curves + 24, curves + 24].iter().enumerate().for_each(|(k, &v)| h.put_ptr(list + 8 * k, v));
        [0.0, 1.0, 0.1, 2.0].iter().enumerate().for_each(|(k, &v)| h.put_f32(points + 4 * k, v));
        let mut g = Regs::default();
        (g.r[1], g.r[2], g.r[8], g.r[4]) = (list, curves + 24, curve, stack);
        let grow = PORTS.iter().copied().flatten().find(|p| p.rva == 0x82_00c0).unwrap();
        let new = (grow.run)(&mut h, &g).unwrap().rax.0 as usize;
        // the second of two, a copy of the points; the old block freed
        assert_eq!((h.ptr(list), h.ptr(list + 8)), (new - 24, new + 24));
        assert_eq!(pairs(&h, new), [[0.0, 1.0], [0.1, 2.0]]);
        assert!(h.ptr(new) != points && std::panic::catch_unwind(|| h.u8(curves)).is_err());
    }
}
