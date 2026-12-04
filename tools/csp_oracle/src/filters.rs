// SPDX-License-Identifier: GPL-3.0-or-later

//! Task NH-3 (Resume 2): CSP's shared string filter against `rustyac_physics::csp::filter`
//! (`--filters`), no GPU. CSP's own code builds every filter (sub_1814AE8A0, from the items in its
//! own heap) and tests every name (vtable +8 with a `utils::wstring_test_args`):
//!
//! * `data_paintable.ini [CAR_PAINT_FILTERS]`, the seven filters CSP's own loader makes
//!   (sub_180B22780), on every texture name of every installed car's kn5 files;
//! * random globs and `<?…>` options, both flag values;
//! * random `{…}` expressions (every operator, `!` runs, brackets, quotes);
//! * random `std::regex` patterns, alone and inside expressions.

use rustyac_physics::csp::filter::{paint_filters, Filter};
use std::collections::BTreeSet;

type New = extern "C" fn(usize) -> *mut u8;

struct Csp {
    dll: usize,
    new: New,
}

impl Csp {
    /// A `std::wstring` in place, its text in CSP's heap (CSP frees and moves it).
    unsafe fn wstring(&self, at: *mut u8, units: &[u16]) {
        std::ptr::write_bytes(at, 0, 32);
        let data = if units.len() < 8 {
            at
        } else {
            assert!(units.len() < 2000, "pattern too long for CSP's small-block free");
            let mem = (self.new)(2 * (units.len() + 1));
            *(at as *mut *mut u8) = mem;
            mem
        };
        std::ptr::copy_nonoverlapping(units.as_ptr(), data as *mut u16, units.len());
        *(data as *mut u16).add(units.len()) = 0;
        *(at.add(16) as *mut usize) = units.len();
        *(at.add(24) as *mut usize) = units.len().max(7);
    }

    /// sub_1814AE8A0 on the items; null for none.
    unsafe fn build(&self, items: &[Vec<u16>]) -> *mut u8 {
        let vec = if items.is_empty() { std::ptr::null_mut() } else { (self.new)(32 * items.len()) };
        for (k, item) in items.iter().enumerate() {
            self.wstring(vec.add(32 * k), item);
        }
        let mut list = [vec as usize, vec as usize + 32 * items.len(), vec as usize + 32 * items.len()];
        let mut out: *mut u8 = std::ptr::null_mut();
        let f: extern "C" fn(*mut *mut u8, *mut [usize; 3]) -> *mut u8 = std::mem::transmute(self.dll + 0x14a_e8a0);
        f(&mut out, &mut list);
        out
    }

    /// The node's test with a `utils::wstring_test_args` (vtable +0x237b7d8) on `name`: the args hold
    /// a pointer to a `{text, length}` view (the paint walk's from sub_180699B80) and the flag.
    unsafe fn test(&self, node: *mut u8, name: &[u16], flag: bool) -> bool {
        let view: [usize; 2] = [name.as_ptr() as usize, name.len()];
        let args: [usize; 3] = [self.dll + 0x237_b7d8, view.as_ptr() as usize, flag as usize];
        let vtable = *(node as *const *const usize);
        let f: extern "C" fn(*mut u8, *const [usize; 3]) -> u8 = std::mem::transmute(*vtable.add(1));
        f(node, &args) != 0
    }
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn pick<T: Copy>(&mut self, v: &[T]) -> T {
        v[self.below(v.len())]
    }

    fn text(&mut self, alphabet: &[&str], max: usize) -> String {
        (0..self.below(max + 1)).map(|_| self.pick(alphabet)).collect()
    }
}

fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// A pattern std::regex accepts (no lone quantifier, back-references only to closed groups).
fn regex(r: &mut Rng, depth: u32, closed: &mut Vec<u32>, open: &mut u32) -> String {
    let mut out = String::new();
    for _ in 0..1 + r.below(3) {
        let atom = match r.below(if depth > 2 { 9 } else { 13 }) {
            0..=2 => r.pick(&["a", "b", "A", "x", "_", " ", "é"]).to_string(),
            3 => ".".into(),
            4 => r.pick(&["[ab]", "[^a]", "[a-c]", "[\\d_]", "[^\\s]", "[\\w.]", "[A-Z]"]).into(),
            5 => r.pick(&["\\d", "\\D", "\\w", "\\W", "\\s", "\\S", "\\x61", "\\u00e9", "\\.", "\\t"]).into(),
            6 => r.pick(&["^", "$", "\\b", "\\B"]).into(),
            7 if !closed.is_empty() => format!("\\{}", r.pick(closed)),
            7 | 8 => "a".into(),
            9 => {
                *open += 1;
                let n = *open;
                let inner = regex(r, depth + 1, closed, open);
                closed.push(n);
                format!("({inner})")
            }
            10 => format!("(?:{})", regex(r, depth + 1, closed, open)),
            11 => return format!("{out}(?{}{})", r.pick(&["=", "!"]), regex(r, depth + 1, closed, open)),
            _ => format!("(?:{}|{})", regex(r, depth + 1, closed, open), regex(r, depth + 1, closed, open)),
        };
        let quantifiable = !matches!(atom.as_str(), "^" | "$" | "\\b" | "\\B");
        out += &atom;
        if quantifiable && r.below(3) == 0 {
            out += r.pick(&["*", "+", "?", "{2}", "{1,}", "{0,2}", "{1,3}"]);
            if r.below(3) == 0 {
                out += "?";
            }
        }
    }
    out
}

fn verdict(what: &str, cases: u32, different: u32) -> bool {
    let good = different == 0 && cases > 0;
    println!("filters: {what}: {cases} cases, {different} different ({})", if good { "IDENTICAL" } else { "DIFFERENT" });
    good
}

pub unsafe fn run(dll: usize, root: &str) {
    let csp = Csp { dll, new: std::mem::transmute::<usize, New>(dll + 0x181_a674) };
    // CSP_ORACLE_FILTERS_SEED=<n>: another random sequence
    let mut r = Rng(std::env::var("CSP_ORACLE_FILTERS_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or(0x0bad_cafe_1234_5678));
    let mut good = true;
    // CSP_ORACLE_FILTERS_PROBE=<file>: lines `item<TAB>name` (`\n` written as \n), CSP's and the port's answers
    if let Ok(file) = std::env::var("CSP_ORACLE_FILTERS_PROBE") {
        for line in std::fs::read_to_string(file).unwrap_or_default().lines() {
            let Some((item, name)) = line.split_once('\t') else { continue };
            let (items, name) = ([w(item)], w(&name.replace("\\n", "\n")));
            let node = csp.build(&items);
            let port = Filter::new(&items).unwrap();
            println!("filters: probe {item:?} on {:?}: CSP {}, port {}", String::from_utf16_lossy(&name), csp.test(node, &name, true), port.test(&name, true));
        }
        return;
    }
    let names_alphabet = ["a", "b", "A", "B", "x", ".", "_", " ", "\t", "é", "|", "?", "1"];

    // 0. `\w`, `\d`, `\s` and `.` on every UTF-16 code unit (MSVC's wide ctype tables);
    // CSP_ORACLE_FILTERS_DUMP=1 prints CSP's as ranges
    for class in ["\\w", "\\d", "\\s", "."] {
        let item = [w(&format!("`{class}`"))];
        let node = csp.build(&item);
        let port = Filter::new(&item).unwrap();
        let (mut different, mut ranges, mut from) = (0, Vec::new(), None::<u32>);
        for c in 0..=0x1_0000u32 {
            let theirs = c < 0x1_0000 && csp.test(node, &[c as u16], true);
            if c < 0x1_0000 {
                different += (theirs != port.test(&[c as u16], true)) as u32;
            }
            match (theirs, from) {
                (true, None) => from = Some(c),
                (false, Some(f)) => {
                    ranges.push(format!("({f:#06x}, {:#06x})", c - 1));
                    from = None;
                }
                _ => {}
            }
        }
        if std::env::var("CSP_ORACLE_FILTERS_DUMP").is_ok() {
            println!("filters: {class} ranges: [{}]", ranges.join(", "));
        }
        good &= verdict(&format!("`{class}` on every code unit"), 0x1_0000, different);
    }

    // 1. data_paintable.ini, CSP's own seven filters on every installed car's texture names
    let mut names = BTreeSet::new();
    for car in std::fs::read_dir(format!("{root}\\content\\cars")).into_iter().flatten().flatten() {
        for file in std::fs::read_dir(car.path()).into_iter().flatten().flatten() {
            let p = file.path();
            if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("kn5")) {
                if let Ok(kn5) = rustyac_content::kn5::Kn5::open(&p) {
                    names.extend(kn5.textures.iter().map(|t| t.name.display().into_owned()));
                    for m in &kn5.materials {
                        names.extend(m.textures.iter().map(|t| t.texture.display().into_owned()));
                    }
                }
            }
        }
    }
    let ini = std::fs::read(format!("{root}\\extension\\config\\data_paintable.ini")).unwrap_or_default();
    let port = paint_filters(&rustyac_physics::csp::inipp::parse(&ini));
    let load: extern "C" fn() -> *mut u8 = std::mem::transmute(dll + 0xb2_2780);
    let list = load();
    let (nodes, count) = (*(list as *const *const *mut u8), *(list.add(8) as *const u32) as usize);
    let (mut cases, mut different, mut hits) = (0, 0, [0u32; 7]);
    if count != 7 {
        println!("filters: CSP's loader made {count} filters, not 7");
        different += 1;
    }
    for name in &names {
        let name = w(name);
        for (k, port) in port.iter().enumerate().take(count) {
            let node = *nodes.add(k);
            let theirs = !node.is_null() && csp.test(node, &name, true);
            let ours = port.as_ref().is_some_and(|f| f.test(&name, true));
            hits[k] += theirs as u32;
            cases += 1;
            different += (theirs != ours) as u32;
        }
    }
    println!("filters: {} texture names, matches per channel (MAIN..INTERIOR) {hits:?}", names.len());
    good &= verdict("data_paintable.ini on the installed cars' textures", cases, different);

    // 2. one pattern: globs, `<?…>` options, both flags
    let pattern_alphabet = ["a", "b", "A", "x", "?", "??", ".", "_", " ", "\t", "é", "<?", "<?I>", ">", "I"];
    let (mut cases, mut different) = (0, 0);
    let mut seen = [0u32; 4];
    for _ in 0..20000 {
        let p = w(&r.text(&pattern_alphabet, 7));
        let node = csp.build(std::slice::from_ref(&p));
        let port = Filter::new(std::slice::from_ref(&p)).unwrap();
        seen[if p.starts_with(&w("<?")) { if p.contains(&(b'>' as u16)) { 1 } else { 2 } } else if p.contains(&(b'?' as u16)) { 3 } else { 0 }] += 1;
        for _ in 0..4 {
            let name = w(&r.text(&names_alphabet, 7));
            for flag in [false, true] {
                cases += 1;
                different += (csp.test(node, &name, flag) != port.test(&name, flag)) as u32;
            }
        }
    }
    println!("filters: patterns: plain {}, options {}, unclosed `<?` {}, globs {}", seen[0], seen[1], seen[2], seen[3]);
    good &= verdict("one pattern (sub_1815CDF10, sub_1815CF890)", cases, different);

    // 3. `{…}` expressions and lists of items
    let expr_alphabet = ["a", "b", "x", "?", " ", "\t", "|", ",", "^", "&", "!", "!!", "(", ")", "\"", "'", "a b", "<?I>"];
    let (mut cases, mut different) = (0, 0);
    for _ in 0..20000 {
        let items: Vec<Vec<u16>> = (0..1 + r.below(3)).map(|_| if r.below(4) == 0 { w(&r.text(&["a", "b", "?", "{", "}", ","], 4)) } else { w(&format!("{{{}}}", r.text(&expr_alphabet, 9))) }).collect();
        let node = csp.build(&items);
        let port = Filter::new(&items).unwrap();
        for _ in 0..4 {
            let name = w(&r.text(&names_alphabet, 5));
            cases += 1;
            different += (csp.test(node, &name, true) != port.test(&name, true)) as u32;
        }
    }
    good &= verdict("expressions and lists (sub_1814AE8A0, sub_1814AD940..AE170)", cases, different);

    // 4. std::regex: alone, and as a backtick-quoted atom of an expression
    let (mut cases, mut different) = (0, 0);
    for k in 0..20000 {
        // a bare alternation at the top as well
        let source = if k % 5 == 1 { format!("{}|{}", regex(&mut r, 0, &mut Vec::new(), &mut 0), r.pick(&["a", "b+", ""])) } else { regex(&mut r, 0, &mut Vec::new(), &mut 0) };
        let item = if k % 4 == 0 { format!("{{`{source}`{}}}", r.pick(&["", "|b", "&!a?", " , x"])) } else { format!("`{source}`") };
        let items = [w(&item)];
        // CSP_ORACLE_FILTERS_LAST=1: each pattern is printed before CSP builds it (a throw aborts the run)
        if std::env::var("CSP_ORACLE_FILTERS_LAST").is_ok() {
            eprintln!("filters: building {item:?}");
        }
        let node = csp.build(&items);
        let port = Filter::new(&items).unwrap();
        for _ in 0..6 {
            let name = w(&r.text(&["a", "b", "A", "x", "_", " ", "é", "1", "\n", "\r", "\u{2028}"], 5));
            let (theirs, ours) = (csp.test(node, &name, true), port.test(&name, true));
            cases += 1;
            if theirs != ours {
                different += 1;
                if different <= 10 {
                    println!("filters: regex {item:?} on {:?}: CSP {theirs}, port {ours}", String::from_utf16_lossy(&name));
                }
            }
        }
    }
    good &= verdict("std::regex (sub_1815CF630, sub_18103C080)", cases, different);
    println!("filters: {}", if good { "IDENTICAL" } else { "DIFFERENT" });
}
