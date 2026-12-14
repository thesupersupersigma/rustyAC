// SPDX-License-Identifier: GPL-3.0-or-later

//! CSP's 1D lookup tables: the inline `(x=y|...)` and `.lut` file parsers and the value at `x`,
//! shared by the Lua natives (csp::lua_natives) and the tyre compound loader (csp::tyre_compound).

// CSP's SSE maxss / minss: the second operand when the first does not win (NaN included).
pub(crate) fn maxss(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

pub(crate) fn minss(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

/// sub_1814A2670: a point kept in x order, after the points of the same x.
pub(crate) fn add(v: &mut Vec<[f32; 2]>, x: f32, y: f32) {
    match v.last() {
        Some(last) if x < last[0] => {
            let at = v.iter().position(|p| x < p[0]).unwrap_or(v.len());
            v.insert(at, [x, y]);
        }
        _ => v.push([x, y]),
    }
}

/// sub_1814A3780 (two points or more): the segment around `x` as (i0, i1, index, width, t).
fn segment(v: &[[f32; 2]], x: f32) -> (usize, usize, i32, f32, f32) {
    let n = v.len() as u32;
    let (mut count, mut lo) = (n, 0u32);
    while count != 0 {
        let half = count >> 1;
        if x >= v[(lo + half) as usize][0] {
            lo += half + 1;
            count -= half + 1;
        } else {
            count = half;
        }
    }
    let i1 = if lo == n { lo - 1 } else { lo } as usize;
    let i0 = if lo == 0 { 0 } else { lo - 1 } as usize;
    let w = maxss(v[i1][0] - v[i0][0], f32::EPSILON);
    let t = maxss(x - v[i0][0], 0.0) / w;
    let t = if t >= 0.0 { minss(t, 1.0) } else { 0.0 };
    (i0, i1, lo as i32 - 1, w, t)
}

/// sub_1814A38A0: the slope around point `i`, neighbours clamped to the table.
fn tangent(v: &[[f32; 2]], i: i32) -> f32 {
    let clamp = |j: i32| if j < 0 { 0 } else if j >= v.len() as i32 { v.len() - 1 } else { j as usize };
    let (a, b) = (clamp(i - 1), clamp(i + 1));
    (v[b][1] - v[a][1]) / maxss(v[b][0] - v[a][0], f32::EPSILON)
}

/// sub_1814A2120 (linear) and sub_1814A21F0 (cubic Hermite): the value at `x`.
// spelled as CSP's branches so NaN takes the same path
#[allow(clippy::neg_cmp_op_on_partial_ord)]
pub(crate) fn lut_value(v: &[[f32; 2]], x: f32, cubic: bool, extrapolate: bool) -> f32 {
    match v.len() {
        0 => return 0.0,
        1 => return v[0][1],
        _ => {}
    }
    if extrapolate {
        let ([x1, y1], [xl, yl]) = (v[v.len() - 2], v[v.len() - 1]);
        if x > xl {
            return (yl - y1) / (xl - x1) * (x - xl) + yl;
        }
        let ([x0, y0], [x1, y1]) = (v[0], v[1]);
        if !(x >= x0) {
            return (y0 - y1) / (x0 - x1) * (x - x0) + y0;
        }
    }
    let (i0, i1, index, w, t) = segment(v, x);
    let (y0, y1) = (v[i0][1], v[i1][1]);
    if !cubic {
        return (y1 - y0) * t + y0;
    }
    if i0 == i1 {
        return y1;
    }
    let (t2, t3) = (t * t, t * t * t);
    let (c3, t3x2) = (t2 * 3.0, t3 + t3);
    let a = tangent(v, index + 1) * ((t3 - t2) * w);
    let b = tangent(v, index) * (((t3 - (t2 + t2)) + t) * w);
    (a + b) + (((t3x2 - c3) + 1.0) * y0 + (c3 - t3x2) * y1)
}

/// sub_1814A23C0: {min, max} of the points; one point at x 0 spans x 0..1.
#[allow(clippy::neg_cmp_op_on_partial_ord)]
pub(crate) fn bounds(v: &[[f32; 2]]) -> ([f32; 2], [f32; 2]) {
    let Some(&first) = v.first() else { return ([0.0; 2], [0.0; 2]) };
    let (mut min, mut max) = (first, first);
    if v.len() == 1 && first[0] == 0.0 {
        max[0] = 1.0;
    }
    // CSP takes four points a round, the last three of each the other way round: which NaN wins
    let rounds = (v.len() - 1) / 4 * 4;
    for (i, p) in v[1..].iter().enumerate() {
        for k in 0..2 {
            if i < rounds && i % 4 != 0 {
                min[k] = minss(min[k], p[k]);
                max[k] = maxss(max[k], p[k]);
            } else {
                min[k] = minss(p[k], min[k]);
                max[k] = maxss(p[k], max[k]);
            }
        }
    }
    (min, max)
}

/// CSP's float parser over the number at the start of `text` (0 when there is none).
pub(crate) fn float(text: &[u8]) -> f32 {
    let n = text.iter().take_while(|c| c.is_ascii_digit() || b"+-.eE".contains(c)).count();
    super::parse_float(std::str::from_utf8(&text[..n]).unwrap(), 0.0) as f32
}

pub(crate) fn trim<'a>(text: &'a [u8], cut: &[u8]) -> &'a [u8] {
    let start = text.iter().position(|c| !cut.contains(c)).unwrap_or(text.len());
    let end = text.iter().rposition(|c| !cut.contains(c)).map_or(start, |e| e + 1);
    &text[start..end]
}

/// The output of a `x|y,...` or `x=y,...` pair: its first `,` piece, trimmed of ' ', '\t', '\r'.
fn first_piece(text: &[u8]) -> f32 {
    float(trim(text.split(|&c| c == b',').next().unwrap(), b" \t\r"))
}

/// sub_1814A3160: inline `(x=y|x=y)` when there is a `=`, else a `.lut` file's lines when there is
/// a digit, sign or comment, else nothing; points kept in their order.
pub(crate) fn parse_lut(text: &[u8]) -> Vec<[f32; 2]> {
    let t = trim(text, b"\n\r\t ");
    let (mut i, mut file) = (0, false);
    while i < t.len() {
        match t[i] {
            b'=' => return parse_inline(t),
            b';' | b'#' => file = true,
            b'/' if t.get(i + 1) == Some(&b'/') => file = true,
            c if c.is_ascii_digit() || c == b'+' || c == b'-' => {
                file = true;
                i += 1;
                continue;
            }
            _ => {
                i += 1;
                continue;
            }
        }
        // a comment: up to the line's end
        while i < t.len() && t[i] != b'\n' {
            i += 1;
        }
        i += 1;
    }
    if file { parse_file(text) } else { Vec::new() }
}

fn parse_inline(s: &[u8]) -> Vec<[f32; 2]> {
    let (mut out, mut i, mut start, mut key) = (Vec::new(), 0, 0, f32::MAX);
    while i < s.len() {
        match s[i] {
            b'(' => start = i + 1,
            b'=' => {
                if i != start {
                    key = float(&s[start..]);
                }
                start = i + 1;
            }
            b'|' => {
                if i != start && key != f32::MAX {
                    out.push([key, first_piece(&s[start..i])]);
                    key = f32::MAX;
                }
                start = i + 1;
            }
            b')' => break,
            b'\t' | b'\r' | b' ' if start == i => start += 1,
            _ => {}
        }
        i += 1;
    }
    if i != start && key != f32::MAX {
        out.push([key, first_piece(&s[start..i])]);
    }
    out
}

/// sub_1814A1B30: a `.lut` file: lines trimmed, empty and comment lines skipped, `x|y` points.
pub(crate) fn parse_file(text: &[u8]) -> Vec<[f32; 2]> {
    let lines = text.split(|&c| c == b'\n' || c == 0).map(|l| trim(l, b" \t\r"));
    let lines = lines.filter(|l| !l.is_empty() && !l.starts_with(b";") && !l.starts_with(b"#") && !l.starts_with(b"//"));
    lines
        .filter_map(|l| {
            let p = l.iter().position(|&c| c == b'|')?;
            (p != 0 && p + 1 < l.len()).then(|| [float(l), first_piece(&l[p + 1..])])
        })
        .collect()
}
