// SPDX-License-Identifier: GPL-3.0-or-later

//! CSP's shared string filter (`utils::node_match` and its `node_or` / `node_nor` / `node_and` /
//! `node_not` tree, dwrite.dll build 4305): an INI value's items become one matcher, and a name is
//! tested against it as a `utils::wstring_test_args` test does. CSP's configs use it to pick
//! materials, textures and nodes by name; the first user here is `data_paintable.ini
//! [CAR_PAINT_FILTERS]` (Task NH-3, the car repaint of phase 4). docs/csp/assettoserver.md §NH-3.8.
//!
//! * The items (sub_1814AE8A0): one `{…}` item is an expression, any other item one pattern; the
//!   items are OR-ed in order.
//! * An expression (sub_1814AD940 and below): `|` or `,` (OR) over `^` (XOR) over `&` (AND) over
//!   `!` (NOT, any number) over `( … )` or one pattern. Inside a pattern `"`, `'` and `` ` `` quote:
//!   an operator in quotes is text. Spaces around a pattern are dropped; a pattern in `"…"` or `'…'`
//!   loses the quotes.
//! * A pattern (sub_1815CDF10): `` `…` `` a `std::regex` (ECMAScript, the whole name must match,
//!   [`super::std_regex`]); `<?…>` options in front (`I`: ignore case); else a glob (sub_1815CF890):
//!   `?` any run of characters, ASCII letters folded when ignoring case, the name's trailing spaces
//!   and tabs ignored.
//!
//! `node_match` also keeps a `kind:` prefix and two flags (+40, +41, +48) for tests on scene nodes;
//! a string test never reads them, so they are not here (they come with the node filters).

use super::inipp::Sections;
use super::std_regex::Regex;

#[derive(Clone, Debug, PartialEq)]
pub enum Filter {
    /// one pattern (`utils::node_match`)
    Match(Vec<u16>),
    Or(Box<Filter>, Box<Filter>),
    /// CSP's `node_nor`: either side but not both
    Xor(Box<Filter>, Box<Filter>),
    And(Box<Filter>, Box<Filter>),
    Not(Box<Filter>),
}

impl Filter {
    /// An INI value's items as one filter (sub_1814AE8A0); `None` for no items (matches nothing).
    pub fn new(items: &[Vec<u16>]) -> Option<Filter> {
        let mut out: Option<Filter> = None;
        for item in items {
            let next = match braces(item) {
                Some(inner) => Parser { s: inner, at: 0 }.or(),
                None => Filter::Match(item.clone()),
            };
            out = Some(match out {
                Some(left) => Filter::Or(Box::new(left), Box::new(next)),
                None => next,
            });
        }
        out
    }

    /// The same from UTF-8 items, as CSP widens the INI's.
    pub fn from_utf8(items: &[Vec<u8>]) -> Option<Filter> {
        Filter::new(&items.iter().map(|i| String::from_utf8_lossy(i).encode_utf16().collect()).collect::<Vec<_>>())
    }

    /// The test (vtable +8 of each node); `ignore_case` is the test's flag (1 for the paint walk).
    pub fn test(&self, name: &[u16], ignore_case: bool) -> bool {
        match self {
            Filter::Match(p) => pattern(p, name, ignore_case),
            Filter::Or(a, b) => a.test(name, ignore_case) || b.test(name, ignore_case),
            Filter::Xor(a, b) => a.test(name, ignore_case) ^ b.test(name, ignore_case),
            Filter::And(a, b) => a.test(name, ignore_case) && b.test(name, ignore_case),
            Filter::Not(a) => !a.test(name, ignore_case),
        }
    }
}

/// `data_paintable.ini [CAR_PAINT_FILTERS]` (sub_180B22780): MAIN, SECONDARY, ROOF, RIMS, CALIPERS,
/// ROLL_CAGE, INTERIOR in that order; a missing key matches nothing.
pub fn paint_filters(ini: &Sections) -> [Option<Filter>; 7] {
    const KEYS: [&[u8]; 7] = [b"MAIN", b"SECONDARY", b"ROOF", b"RIMS", b"CALIPERS", b"ROLL_CAGE", b"INTERIOR"];
    let section = ini.iter().find(|(n, _)| n.as_slice() == b"CAR_PAINT_FILTERS");
    KEYS.map(|k| section.and_then(|(_, vars)| vars.iter().find(|(n, _)| n.as_slice() == k)).and_then(|(_, v)| Filter::from_utf8(v)))
}

/// sub_1814AE770: more than two characters, `{` first and `}` last.
fn braces(item: &[u16]) -> Option<&[u16]> {
    (item.len() > 2 && item[0] == b'{' as u16 && item[item.len() - 1] == b'}' as u16).then(|| &item[1..item.len() - 1])
}

fn is_space(c: u16) -> bool {
    c == 32 || c == 9 || c == 10
}

const QUOTES: [u16; 3] = [b'"' as u16, b'\'' as u16, b'`' as u16];

/// The expression reader; CSP's works on a NUL-ended copy, so past the end reads 0.
struct Parser<'a> {
    s: &'a [u16],
    at: usize,
}

impl Parser<'_> {
    fn ch(&self, i: usize) -> u16 {
        self.s.get(i).copied().unwrap_or(0)
    }

    /// Skips spaces from `at`; the operator `op` there moves past it (true).
    fn take(&mut self, op: u8) -> bool {
        let mut i = self.at;
        while self.ch(i) != 0 {
            let c = self.ch(i);
            if c == op as u16 {
                self.at = i + 1;
                return true;
            }
            if !is_space(c) {
                return false;
            }
            i += 1;
        }
        false
    }

    /// sub_1814AD940: OR (`|`, else `,`) of XORs.
    fn or(&mut self) -> Filter {
        let mut out = self.xor();
        while self.ch(self.at) != 0 && (self.take(b'|') || self.take(b',')) {
            let right = self.xor();
            out = Filter::Or(Box::new(out), Box::new(right));
        }
        out
    }

    /// sub_1814ADB70: XOR (`^`) of ANDs.
    fn xor(&mut self) -> Filter {
        let mut out = self.and();
        while self.ch(self.at) != 0 && self.take(b'^') {
            let right = self.and();
            out = Filter::Xor(Box::new(out), Box::new(right));
        }
        out
    }

    /// sub_1814ADC90: AND (`&`) of NOTs.
    fn and(&mut self) -> Filter {
        let mut out = self.not();
        while self.ch(self.at) != 0 && self.take(b'&') {
            let right = self.not();
            out = Filter::And(Box::new(out), Box::new(right));
        }
        out
    }

    /// sub_1814ADF20 (and the same inline after `&`): any number of `!`, one NOT for an odd count.
    fn not(&mut self) -> Filter {
        let mut odd = false;
        while self.ch(self.at) != 0 && self.take(b'!') {
            odd = !odd;
        }
        let atom = self.atom();
        if odd {
            Filter::Not(Box::new(atom))
        } else {
            atom
        }
    }

    /// sub_1814AE170: `( … )` or one pattern.
    fn atom(&mut self) -> Filter {
        if self.ch(self.at) != 0 && self.take(b'(') {
            let inner = self.or();
            // a `)` after spaces is taken; spaces then the end are left
            let mut i = self.at;
            while self.ch(i) != 0 {
                let c = self.ch(i);
                if c == b')' as u16 {
                    self.at = i + 1;
                    break;
                }
                if !is_space(c) {
                    break;
                }
                i += 1;
            }
            return inner;
        }
        let (mut out, mut spaces_from, mut quote) = (Vec::new(), None::<usize>, None::<u16>);
        let mut i = self.at;
        while self.ch(i) != 0 {
            let c = self.ch(i);
            if !is_space(c) {
                if QUOTES.contains(&c) {
                    quote = if quote == Some(c) { None } else { Some(c) };
                } else if quote.is_none() && self.ends(i) {
                    break;
                }
                // spaces between two kept characters are kept
                if let Some(from) = spaces_from.filter(|&f| f < i) {
                    out.extend_from_slice(&self.s[from..i]);
                }
                out.push(c);
                spaces_from = Some(i + 1);
            }
            i += 1;
        }
        self.at = i;
        if out.len() > 1 && out[0] != b'`' as u16 && QUOTES.contains(&out[0]) && out[0] == out[out.len() - 1] {
            out = out[1..out.len() - 1].to_vec();
        }
        Filter::Match(out)
    }

    /// sub_1814AE0F0: from `i`, after spaces, the end, an operator, or `)` followed by one of those.
    fn ends(&self, mut i: usize) -> bool {
        loop {
            let c = self.ch(i);
            if c == 0 {
                return true;
            }
            if !is_space(c) {
                return b"&|,^".iter().any(|&o| c == o as u16) || (c == b')' as u16 && self.ends(i + 1));
            }
            i += 1;
        }
    }
}

/// One pattern against a name (sub_1815CDF10).
pub fn pattern(p: &[u16], name: &[u16], mut ignore_case: bool) -> bool {
    let tick = b'`' as u16;
    if p.len() > 1 && p[0] == tick && p[p.len() - 1] == tick {
        return regex(&p[1..p.len() - 1]).is_some_and(|r| r.full_match(name));
    }
    let mut from = 0;
    if p.len() > 2 && p[0] == b'<' as u16 && p[1] == b'?' as u16 {
        if let Some(close) = (2..p.len()).find(|&i| p[i] == b'>' as u16) {
            ignore_case |= p[2..close].contains(&(b'I' as u16));
            from = close + 1;
        }
    }
    glob(&p[from..], name, ignore_case)
}

/// The `std::regex` of a pattern (sub_1815CF630; CSP keeps 62 by hash, which changes no answer);
/// `None`: `std::regex` refuses it.
fn regex(source: &[u16]) -> Option<Regex> {
    let r = Regex::new(source);
    if r.is_none() {
        static LOGGED: std::sync::Once = std::sync::Once::new();
        // unproven: std::regex throws regex_error here; what CSP's caller then does is not read
        LOGGED.call_once(|| eprintln!("CSP filter: a `regex` that std::regex refuses, taken as no match (unproven: filter.rs regex)"));
    }
    r
}

fn fold(c: u16) -> u16 {
    if (b'A' as u16..=b'Z' as u16).contains(&c) {
        c + 32
    } else {
        c
    }
}

/// sub_1815CF890: `?` any run (none included); the name's trailing spaces and tabs are dropped.
pub fn glob(p: &[u16], name: &[u16], ignore_case: bool) -> bool {
    let q = b'?' as u16;
    let mut m = name.len();
    while m > 0 && (name[m - 1] == 32 || name[m - 1] == 9) {
        m -= 1;
    }
    let s = &name[..m];
    let same = |a: u16, b: u16| if ignore_case { fold(a) == fold(b) } else { a == b };
    // the part before the first `?` must match from the start
    let (mut i, mut j) = (0, 0);
    while j < p.len() && p[j] != q {
        if i >= s.len() || !same(p[j], s[i]) {
            return false;
        }
        i += 1;
        j += 1;
    }
    // then the usual star search, back to the last `?` on a miss
    let (mut star_s, mut star_p) = (0usize, None::<usize>);
    while i < s.len() {
        if j < p.len() && p[j] == q {
            j += 1;
            star_s = i;
            star_p = Some(j);
            continue;
        }
        if j < p.len() && same(p[j], s[i]) {
            i += 1;
            j += 1;
            continue;
        }
        let Some(sp) = star_p else { return false };
        star_s += 1;
        j = sp;
        i = star_s;
    }
    while j < p.len() && p[j] == q {
        j += 1;
    }
    j == p.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn hit(items: &[&str], name: &str) -> bool {
        Filter::new(&items.iter().map(|s| w(s)).collect::<Vec<_>>()).is_some_and(|f| f.test(&w(name), true))
    }

    #[test]
    fn globs_and_expressions() {
        assert!(hit(&["rim_colo?r.dds"], "RIM_COLOUR.dds"));
        assert!(hit(&["rim_colo?r.dds"], "rim_color.dds  "));
        assert!(!hit(&["metal_detail_?.dds"], "metal_detail.dds"));
        assert!(hit(&["car_paint.?"], "car_paint."));
        assert!(hit(&["{a?&!?b}"], "axc"));
        assert!(!hit(&["{a?&!?b}"], "axb"));
        assert!(hit(&["{(x|y)^z?}"], "x"));
        assert!(!hit(&["{x^x}"], "x"));
        assert!(hit(&["{\"a|b\"}"], "a|b"));
        assert!(hit(&["<?I>ABC"], "abc"));
        assert!(hit(&["`a[0-9]+`"], "a42"));
        assert!(!hit(&["`a[0-9]+`"], "a42 "));
        assert!(!hit(&[], "x"));
    }
}
