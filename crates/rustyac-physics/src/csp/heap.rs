// SPDX-License-Identifier: GPL-3.0-or-later

//! Task C5l Resume 32: memory as CSP's tyre step sees it. The pieces' inputs are read by address
//! (the Tyre, CSP's record e, its extension object e+0x210, the compound entry, ...), the same reads
//! in csp_oracle (where [`Mem`] is the game's memory) and in the port's driver (where it is a
//! [`Heap`] of per-car byte images at made-up addresses, the pointers between them in the images).

/// Reads at an address. The oracle's implementation reads its own process.
pub trait Mem {
    fn bytes(&self, at: usize, out: &mut [u8]);
    fn f32(&self, at: usize) -> f32 {
        f32::from_bits(self.u32(at))
    }
    fn u32(&self, at: usize) -> u32 {
        let mut b = [0; 4];
        self.bytes(at, &mut b);
        u32::from_le_bytes(b)
    }
    fn i32(&self, at: usize) -> i32 {
        self.u32(at) as i32
    }
    fn u8(&self, at: usize) -> u8 {
        let mut b = [0; 1];
        self.bytes(at, &mut b);
        b[0]
    }
    fn u64(&self, at: usize) -> u64 {
        let mut b = [0; 8];
        self.bytes(at, &mut b);
        u64::from_le_bytes(b)
    }
    fn f64(&self, at: usize) -> f64 {
        f64::from_bits(self.u64(at))
    }
    fn ptr(&self, at: usize) -> usize {
        self.u64(at) as usize
    }
}

/// Byte images at made-up addresses (each block 16-aligned, a gap after it so a stray read panics).
/// Each byte remembers whether the builder wrote it: a read of one nobody wrote (a field the images
/// do not hold yet) panics in tests and with `RUSTYAC_CSP_STRICT` set (the proofs' runs), and in a
/// player's run logs one line and reads zero.
#[derive(Debug, Clone, Default)]
pub struct Heap {
    blocks: Vec<(usize, Vec<u8>, Vec<bool>)>,
}

fn strict() -> bool {
    static STRICT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    cfg!(test) || *STRICT.get_or_init(|| std::env::var_os("RUSTYAC_CSP_STRICT").is_some())
}

impl Heap {
    const BASE: usize = 0x1000_0000;

    /// A zeroed block of `size` bytes; returns its address.
    pub fn alloc(&mut self, size: usize) -> usize {
        let at = self.blocks.last().map_or(Self::BASE, |(a, b, _)| (a + b.len() + 0x1000) & !0xf);
        self.blocks.push((at, vec![0; size], vec![false; size]));
        at
    }

    /// A block at `at` holding `data`, every byte written: csp_oracle's copy of one of the game's
    /// objects at its own address, so the pointers between the copies hold as they are.
    pub fn copy(&mut self, at: usize, data: &[u8]) {
        let i = self.blocks.partition_point(|(a, _, _)| *a < at);
        assert!(i == self.blocks.len() || at + data.len() <= self.blocks[i].0, "csp::heap: copy at {at:#x} overlaps a block");
        assert!(i == 0 || self.blocks[i - 1].0 + self.blocks[i - 1].1.len() <= at, "csp::heap: copy at {at:#x} overlaps a block");
        self.blocks.insert(i, (at, data.to_vec(), vec![true; data.len()]));
    }

    /// Drops the block that starts at `at`: CSP's `free`.
    pub fn free(&mut self, at: usize) {
        let i = self.blocks.binary_search_by_key(&at, |b| b.0).unwrap_or_else(|_| panic!("csp::heap: free of {at:#x}, not a block's start"));
        self.blocks.remove(i);
    }

    fn block(&self, at: usize, n: usize) -> (usize, usize) {
        let i = self.blocks.partition_point(|(a, _, _)| *a <= at).checked_sub(1);
        match i {
            Some(i) if at + n <= self.blocks[i].0 + self.blocks[i].1.len() => (i, at - self.blocks[i].0),
            _ => panic!("csp::heap: {n} bytes at {at:#x} are outside every image"),
        }
    }

    pub fn write(&mut self, at: usize, data: &[u8]) {
        let (i, o) = self.block(at, data.len());
        self.blocks[i].1[o..o + data.len()].copy_from_slice(data);
        self.blocks[i].2[o..o + data.len()].fill(true);
    }
    /// Marks `n` bytes at `at` as not written (a range the builder's bytes do not hold as CSP does).
    pub fn forget(&mut self, at: usize, n: usize) {
        let (i, o) = self.block(at, n);
        self.blocks[i].2[o..o + n].fill(false);
    }
    pub fn set_f32(&mut self, at: usize, v: f32) {
        self.write(at, &v.to_le_bytes())
    }
    pub fn set_u32(&mut self, at: usize, v: u32) {
        self.write(at, &v.to_le_bytes())
    }
    pub fn set_ptr(&mut self, at: usize, v: usize) {
        self.write(at, &(v as u64).to_le_bytes())
    }
    /// Whether `n` bytes at `at` are in one block.
    pub fn holds(&self, at: usize, n: usize) -> bool {
        let i = self.blocks.partition_point(|(a, _, _)| *a <= at);
        i > 0 && at + n <= self.blocks[i - 1].0 + self.blocks[i - 1].1.len()
    }
    /// The block that starts at `at`.
    pub fn image(&self, at: usize) -> &[u8] {
        let (i, o) = self.block(at, 0);
        &self.blocks[i].1[o..]
    }
    /// Which bytes of the block that starts at `at` were written.
    pub fn written(&self, at: usize) -> &[bool] {
        let (i, o) = self.block(at, 0);
        &self.blocks[i].2[o..]
    }
}

impl Mem for Heap {
    fn bytes(&self, at: usize, out: &mut [u8]) {
        let (i, o) = self.block(at, out.len());
        out.copy_from_slice(&self.blocks[i].1[o..o + out.len()]);
        if let Some(k) = self.blocks[i].2[o..o + out.len()].iter().position(|w| !w) {
            let line = format!("csp::heap: byte {:#x} (+{:#x} in the image at {:#x}) read but never written", at + k, o + k, self.blocks[i].0);
            // csp_oracle's inventory (C5l Resume 43): every such read once, the run goes on
            if std::env::var_os("RUSTYAC_CSP_STRICT").is_some_and(|v| v == "all") {
                static SEEN: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(Vec::new());
                let mut seen = SEEN.lock().unwrap();
                if !seen.contains(&(at + k)) {
                    seen.push(at + k);
                    println!("{line} ({} bytes read)", out.len());
                }
                return;
            }
            if strict() {
                panic!("{line}");
            }
            static SAID: std::sync::Once = std::sync::Once::new();
            SAID.call_once(|| eprintln!("{line}: read as 0 (unproven: CSP's tyre step on a field the port does not build yet)"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heap_pointers() {
        let mut h = Heap::default();
        let (e, o) = (h.alloc(0x6f0), h.alloc(0x22a8));
        h.set_ptr(e + 0x210, o);
        h.set_f32(o + 0x5a0 + 4, 1.5);
        assert_eq!(h.f32(h.ptr(e + 0x210) + 0x5a4), 1.5);
        assert!(o >= e + 0x6f0 + 0x1000);
        assert!(std::panic::catch_unwind(|| h.u32(e + 0x6f0)).is_err());
        // only the pointer and the float are written: o+0 is not
        assert!(std::panic::catch_unwind(|| h.u32(o)).is_err());
        h.forget(o + 0x5a4, 2);
        assert!(std::panic::catch_unwind(|| h.u8(o + 0x5a5)).is_err());
        assert_eq!(h.u8(o + 0x5a6), (1.5f32.to_bits() >> 16) as u8);
        // copies sit at their own addresses, sorted among the blocks
        h.copy(0x2000, &[7; 8]);
        assert_eq!((h.u8(0x2007), h.u8(o + 0x5a6)), (7, (1.5f32.to_bits() >> 16) as u8));
        assert!(std::panic::catch_unwind(move || h.copy(0x2004, &[0])).is_err());
    }
}
