// SPDX-License-Identifier: GPL-3.0-or-later

//! CSP's 2D lookup tables: the inline and `.2Dlut` file parsers, the bilinear grid and its value,
//! shared by the Lua natives (csp::lua_natives) and the THERMAL_MODEL objects (csp::tyre_thermal).

use super::inipp::Sections;
use super::lut::{float, minss, trim};
use super::tyre_ext::{text, values};

/// sub_1814A52A0's table as a config map holds it: the first 0x70 bytes (bounds, mode 0 =
/// bilinear, the vector slots +0x20 / +0x38 left zero, the +0x50 offset, the FLT_MAX triples),
/// its keys and values, and the grid.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub head: Vec<u8>,
    pub keys: Vec<[f32; 2]>,
    pub values: Vec<f32>,
}

impl Table {
    fn new(keys: Vec<[f32; 2]>, values: Vec<f32>) -> (Table, Grid) {
        let g = build2d(&keys, &values);
        let mut head = vec![0u8; 0x70];
        let mut put = |at: usize, v: f32| head[at..at + 4].copy_from_slice(&v.to_le_bytes());
        for (i, v) in g.min.iter().chain(&g.max).enumerate() {
            put(4 * i, *v);
        }
        for i in 0..3 {
            put(0x58 + 4 * i, f32::MAX);
            put(0x64 + 4 * i, -f32::MAX);
        }
        (Table { head, keys, values }, g)
    }
}

/// sub_181587E30: a 2D lookup table key, `(x,y=v|...)` inline (its values joined by `,`), else the
/// name of a `.2Dlut` file. None (a null slot) when the key or the file is missing; else the
/// 16-byte holder (+8 = 0) with its table, None for a table without values.
// shortcut: as csp::tyre_compound::lut, only the car's data is searched for the file
pub(crate) fn config_map(s: &Sections, sec: &str, key: &str, file: &dyn Fn(&str) -> Option<Vec<u8>>) -> Option<Option<(Table, Grid)>> {
    let v = values(s, sec, key)?;
    let (keys, values) = if text(v).starts_with('(') {
        Some(parse_inline2d(&v.join(&b","[..])))
    } else {
        parse_file2d(&file(text(v))?)
    }
    .unzip();
    Some(keys.zip(values).filter(|(_, v)| !v.is_empty()).map(|(k, v)| Table::new(k, v)))
}

/// sub_1814A55E0's bilinear grid: the y and x axes, a cell's corner values over its area, bounds.
pub(crate) struct Grid {
    pub(crate) y: Vec<f32>,
    pub(crate) x: Vec<f32>,
    coefs: Vec<[f32; 4]>,
    pub(crate) min: [f32; 3],
    pub(crate) max: [f32; 3],
}

/// CRT strtof (sub_181DAE96C): the number at the start of `text` after white space, 0 when none.
// shortcut: no inf / nan / hex forms, upgrade when a table spells one
pub(crate) fn strtof(text: &[u8]) -> f32 {
    let t = &text[text.iter().position(|c| !b" \t\n\x0b\x0c\r".contains(c)).unwrap_or(text.len())..];
    let digits = |from: usize| t[from.min(t.len())..].iter().take_while(|c| c.is_ascii_digit()).count();
    let mut n = usize::from(matches!(t.first(), Some(b'+' | b'-')));
    let int = digits(n);
    n += int;
    let mut frac = 0;
    if t.get(n) == Some(&b'.') {
        frac = digits(n + 1);
        n += 1 + frac;
    }
    if int + frac == 0 {
        return 0.0;
    }
    if matches!(t.get(n), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(t.get(n + 1), Some(b'+' | b'-')));
        let e = digits(n + 1 + sign);
        if e > 0 {
            n += 1 + sign + e;
        }
    }
    std::str::from_utf8(&t[..n]).unwrap().parse().unwrap_or(0.0)
}

/// sub_1815FE960 over a key's `,` pieces (trimmed of ' ', '\t'): x, then y (x again for one piece).
pub(crate) fn key2d(text: &[u8]) -> [f32; 2] {
    let pieces: Vec<&[u8]> = text.split(|&c| c == b',').map(|p| trim(p, b" \t")).collect();
    let x = float(pieces[0]);
    [x, if pieces.len() == 1 { x } else { float(pieces[1]) }]
}

/// sub_1814A63E0: inline `(x,y=v|x,y=v)`, kept in order; a value whose key x is NaN (no key)
/// is dropped (`ucomiss xmm6, xmm6` at 0x1814a6740 / 0x1814a697f).
pub(crate) fn parse_inline2d(s: &[u8]) -> (Vec<[f32; 2]>, Vec<f32>) {
    let (mut keys, mut values, mut key) = (Vec::new(), Vec::new(), [f32::NAN; 2]);
    let (mut i, mut start) = (0, 0);
    while i < s.len() {
        match s[i] {
            b'(' => start = i + 1,
            b'=' => {
                if i > start {
                    key = key2d(&s[start..i]);
                }
                start = i + 1;
            }
            b'|' => {
                if i > start && !key[0].is_nan() {
                    values.push(strtof(&s[start..i]));
                    keys.push(key);
                    key = [f32::NAN; 2];
                }
                start = i + 1;
            }
            b')' => break,
            _ => {}
        }
        i += 1;
    }
    if i > start && !key[0].is_nan() {
        values.push(strtof(&s[start..i]));
        keys.push(key);
    }
    (keys, values)
}

/// sub_1814A6E70: a `.2Dlut` file: lines trimmed, comment lines skipped; the first holds the xs,
/// each other a y then a value per x. None for no header or a row of another length.
// shortcut: the binary / encrypted forms (a magic prefix) are read as text, upgrade when a car ships one
pub(crate) fn parse_file2d(text: &[u8]) -> Option<(Vec<[f32; 2]>, Vec<f32>)> {
    let lines = text.split(|&c| c == b'\n' || c == 0).map(|l| trim(l, b"\t\r "));
    let mut lines = lines.filter(|l| !l.is_empty() && !l.starts_with(b";") && !l.starts_with(b"#") && !l.starts_with(b"//"));
    // sub_18142B3D0: pieces between spaces / tabs, a number when it looks like one, else NaN
    let pieces = |l: &[u8]| -> Vec<f32> {
        let number = |p: &[u8]| p[0].is_ascii_digit() || (matches!(p[0], b'-' | b'.') && p.len() > 1);
        l.split(|&c| c == b' ' || c == b'\t').filter(|p| !p.is_empty()).map(|p| if number(p) { strtof(p) } else { f32::NAN }).collect()
    };
    let head = pieces(lines.next()?);
    if head.is_empty() {
        return None;
    }
    let (mut keys, mut values) = (Vec::new(), Vec::new());
    for row in lines.map(pieces) {
        if row.len() != head.len() + 1 {
            return None;
        }
        for (k, &x) in head.iter().enumerate() {
            keys.push([x, row[0]]);
            values.push(row[k + 1]);
        }
    }
    Some((keys, values))
}

/// sub_1814A55E0 (bilinear) and sub_1814A9BC0: bounds over the values that are not NaN, the row
/// length as the leading keys sharing the first y, each cell's corners over its area.
pub(crate) fn build2d(keys: &[[f32; 2]], values: &[f32]) -> Grid {
    let n = values.len();
    let (mut min, mut max) = ([f32::MAX; 3], [-f32::MAX; 3]);
    let (mut ys, mut xs, mut vs) = (vec![0.0f32; n], vec![0.0f32; n], vec![0.0f32; n]);
    for i in (0..n).rev() {
        let ([x, y], v) = (keys[i], values[i]);
        if v.is_nan() {
            continue;
        }
        // fminf / fmaxf: the number when the other is NaN
        // shortcut: a -0 / +0 tie may keep the other zero than CSP's, upgrade when a table has both
        min = [min[0].min(x), y.min(min[1]), v.min(min[2])];
        max = [max[0].max(x), y.max(max[1]), v.max(max[2])];
        (ys[i], xs[i], vs[i]) = (y, x, v);
    }
    // CSP divides by zero on a table of one value (n1 = 0), so does this (a panic, an abort)
    let n1 = (0..n - 1).take_while(|&k| { let d = (ys[k] - ys[0]).abs(); (d as f64) < 1e-40 || d.is_nan() }).count();
    let ny = n / n1;
    let (y, x): (Vec<f32>, Vec<f32>) = ((0..ny).map(|i| ys[n1 * i]).collect(), xs[..n1].to_vec());
    let (ny1, nx1) = (ny - 1, n1 - 1);
    let mut coefs = vec![[0.0f32; 4]; ny1 * nx1];
    for iy in 0..ny1 {
        for jx in 0..nx1 {
            let p = jx + n1 * iy;
            let inv = 1.0 / ((y[iy + 1] - y[iy]) * (x[jx + 1] - x[jx]));
            coefs[iy + ny1 * jx] = [inv * vs[p], inv * vs[p + n1], inv * vs[p + 1], inv * vs[p + n1 + 1]];
        }
    }
    Grid { y, x, coefs, min, max }
}

/// std::lower_bound as MSVC writes it: the first element not below `v` (`v <= e` goes left).
#[allow(clippy::neg_cmp_op_on_partial_ord)]
pub(crate) fn lower_bound(axis: &[f32], v: f32) -> usize {
    let (mut lo, mut count) = (0, axis.len());
    while count > 0 {
        let half = count / 2;
        if !(v <= axis[lo + half]) {
            lo += half + 1;
            count -= half + 1;
        } else {
            count = half;
        }
    }
    lo
}

/// sub_1814A98C0: 0 off the grid, else the cell's bilinear value in CSP's operation order.
pub(crate) fn eval2d(g: &Grid, y: f32, x: f32) -> f32 {
    if y < g.y[0] || y > g.y[g.y.len() - 1] || x < g.x[0] || x > g.x[g.x.len() - 1] {
        return 0.0;
    }
    let (j, k) = (lower_bound(&g.y, y).saturating_sub(1), lower_bound(&g.x, x).saturating_sub(1));
    let (a, b, cx, d) = (g.y[j + 1] - y, y - g.y[j], g.x[k + 1] - x, x - g.x[k]);
    let c = g.coefs[j + (g.y.len() - 1) * k];
    ((b * c[3]) + (a * c[2])) * d + ((b * c[1]) + (a * c[0])) * cx
}

/// sub_1814A6100: the key less the table's +0x50 offset (x, y), each held to the grid's bounds (a
/// NaN to the lower one), the grid's value there, 0 when that is not finite.
pub(crate) fn get2d(g: &Grid, offset: [f32; 2], key: [f32; 2]) -> f32 {
    let clamp = |v: f32, lo: f32, hi: f32| if v >= lo { minss(hi, v) } else { lo };
    let r = eval2d(g, clamp(key[1] - offset[1], g.min[1], g.max[1]), clamp(key[0] - offset[0], g.min[0], g.max[0]));
    if r.is_finite() { r } else { 0.0 }
}
