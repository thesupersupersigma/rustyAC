// SPDX-License-Identifier: GPL-3.0-or-later

//! The `std::regex` CSP's filter builds for a `` `…` `` pattern (sub_1815CF630: `wregex` with
//! ECMAScript syntax and nothing else, so case counts) and its test (sub_18103C080:
//! `regex_match` with `match_any`: the whole name must match). A backtracking matcher on UTF-16
//! units; only the yes / no answer is used, so captures matter only to back-references.
//!
//! The grammar is ECMAScript's as Microsoft's `<regex>` reads it: alternation, groups `( )`,
//! `(?: )`, look-aheads `(?= )` `(?! )`, back-references `\1`..`\9`, `^` `$` `\b` `\B`, `.`, classes
//! with ranges and `\d \w \s` (and their capitals), quantifiers `* + ? {n} {n,} {n,m}` greedy or lazy.
//! `None` from [`Regex::new`] where `std::regex` throws `regex_error`.

#[derive(Clone, Debug)]
enum Node {
    Char(u16),
    /// `.`: anything but a line feed, a carriage return, U+2028 and U+2029
    Any,
    Class(bool, Vec<Item>),
    Start,
    End,
    Word(bool),
    Group(Box<Node>, Option<usize>),
    Look(Box<Node>, bool),
    Back(usize),
    Seq(Vec<Node>),
    Alt(Vec<Node>),
    /// inner, min, max, greedy, simple (MSVC's `_Simple_loop`)
    Rep(Box<Node>, u32, Option<u32>, bool, bool),
}

#[derive(Clone, Debug)]
enum Item {
    Range(u16, u16),
    /// `d`, `w`, `s`, or a capital for its negation
    Kind(u8),
}

pub struct Regex {
    root: Node,
    groups: usize,
}

/// MSVC's limits (sub_18103C080: `_Max_complexity_count` 10,000,000, `_Max_stack_count` 600);
/// past either `std::regex` throws.
const MAX_STEPS: u64 = 10_000_000;

// MSVC's wide classes as CSP's `std::regex` sees them (`regex_traits<wchar_t>::isctype`: alnum and
// `_`, digit, space; `.` is anything but these four ranges' gaps), every UTF-16 unit read from CSP
// in process (`csp_oracle --filters` with CSP_ORACLE_FILTERS_DUMP=1, Task NH-3 Resume 2).
const WORD: &[(u16, u16)] = &[
    (0x0030, 0x0039), (0x0041, 0x005a), (0x005f, 0x005f), (0x0061, 0x007a), (0x00aa, 0x00aa), (0x00b2, 0x00b3),
    (0x00b5, 0x00b5), (0x00b9, 0x00ba), (0x00c0, 0x00d6), (0x00d8, 0x00f6), (0x00f8, 0x02b8), (0x02bb, 0x02c1),
    (0x02d0, 0x02d1), (0x02e0, 0x02e4), (0x02ee, 0x02ee), (0x0370, 0x0373), (0x0376, 0x0377), (0x037a, 0x037d),
    (0x0386, 0x0386), (0x0388, 0x038a), (0x038c, 0x038c), (0x038e, 0x03a1), (0x03a3, 0x03f5), (0x03f7, 0x0481),
    (0x048a, 0x0523), (0x0531, 0x0556), (0x0559, 0x0559), (0x0561, 0x0587), (0x05d0, 0x05ea), (0x05f0, 0x05f2),
    (0x0621, 0x064a), (0x0660, 0x0669), (0x066e, 0x066f), (0x0671, 0x06d3), (0x06d5, 0x06d5), (0x06e5, 0x06e6),
    (0x06ee, 0x06fc), (0x06ff, 0x06ff), (0x0710, 0x0710), (0x0712, 0x072f), (0x074d, 0x07a5), (0x07b1, 0x07b1),
    (0x07c0, 0x07ea), (0x07f4, 0x07f5), (0x07fa, 0x07fa), (0x0904, 0x0939), (0x093d, 0x093d), (0x0950, 0x0950),
    (0x0958, 0x0961), (0x0966, 0x096f), (0x0971, 0x0972), (0x097b, 0x097f), (0x0985, 0x098c), (0x098f, 0x0990),
    (0x0993, 0x09a8), (0x09aa, 0x09b0), (0x09b2, 0x09b2), (0x09b6, 0x09b9), (0x09bd, 0x09bd), (0x09ce, 0x09ce),
    (0x09dc, 0x09dd), (0x09df, 0x09e1), (0x09e6, 0x09f1), (0x0a05, 0x0a0a), (0x0a0f, 0x0a10), (0x0a13, 0x0a28),
    (0x0a2a, 0x0a30), (0x0a32, 0x0a33), (0x0a35, 0x0a36), (0x0a38, 0x0a39), (0x0a59, 0x0a5c), (0x0a5e, 0x0a5e),
    (0x0a66, 0x0a6f), (0x0a72, 0x0a74), (0x0a85, 0x0a8d), (0x0a8f, 0x0a91), (0x0a93, 0x0aa8), (0x0aaa, 0x0ab0),
    (0x0ab2, 0x0ab3), (0x0ab5, 0x0ab9), (0x0abd, 0x0abd), (0x0ad0, 0x0ad0), (0x0ae0, 0x0ae1), (0x0ae6, 0x0aef),
    (0x0b05, 0x0b0c), (0x0b0f, 0x0b10), (0x0b13, 0x0b28), (0x0b2a, 0x0b30), (0x0b32, 0x0b33), (0x0b35, 0x0b39),
    (0x0b3d, 0x0b3d), (0x0b5c, 0x0b5d), (0x0b5f, 0x0b61), (0x0b66, 0x0b6f), (0x0b71, 0x0b71), (0x0b83, 0x0b83),
    (0x0b85, 0x0b8a), (0x0b8e, 0x0b90), (0x0b92, 0x0b95), (0x0b99, 0x0b9a), (0x0b9c, 0x0b9c), (0x0b9e, 0x0b9f),
    (0x0ba3, 0x0ba4), (0x0ba8, 0x0baa), (0x0bae, 0x0bb9), (0x0bd0, 0x0bd0), (0x0be6, 0x0bef), (0x0c05, 0x0c0c),
    (0x0c0e, 0x0c10), (0x0c12, 0x0c28), (0x0c2a, 0x0c33), (0x0c35, 0x0c39), (0x0c3d, 0x0c3d), (0x0c58, 0x0c59),
    (0x0c60, 0x0c61), (0x0c66, 0x0c6f), (0x0c85, 0x0c8c), (0x0c8e, 0x0c90), (0x0c92, 0x0ca8), (0x0caa, 0x0cb3),
    (0x0cb5, 0x0cb9), (0x0cbd, 0x0cbd), (0x0cde, 0x0cde), (0x0ce0, 0x0ce1), (0x0ce6, 0x0cef), (0x0d05, 0x0d0c),
    (0x0d0e, 0x0d10), (0x0d12, 0x0d28), (0x0d2a, 0x0d39), (0x0d3d, 0x0d3d), (0x0d60, 0x0d61), (0x0d66, 0x0d6f),
    (0x0d7a, 0x0d7f), (0x0d85, 0x0d96), (0x0d9a, 0x0db1), (0x0db3, 0x0dbb), (0x0dbd, 0x0dbd), (0x0dc0, 0x0dc6),
    (0x0e01, 0x0e3a), (0x0e40, 0x0e4e), (0x0e50, 0x0e59), (0x0e81, 0x0e82), (0x0e84, 0x0e84), (0x0e87, 0x0e88),
    (0x0e8a, 0x0e8a), (0x0e8d, 0x0e8d), (0x0e94, 0x0e97), (0x0e99, 0x0e9f), (0x0ea1, 0x0ea3), (0x0ea5, 0x0ea5),
    (0x0ea7, 0x0ea7), (0x0eaa, 0x0eab), (0x0ead, 0x0eb0), (0x0eb2, 0x0eb3), (0x0ebd, 0x0ebd), (0x0ec0, 0x0ec4),
    (0x0ec6, 0x0ec6), (0x0ed0, 0x0ed9), (0x0edc, 0x0edd), (0x0f00, 0x0f00), (0x0f20, 0x0f29), (0x0f40, 0x0f47),
    (0x0f49, 0x0f6c), (0x0f88, 0x0f8b), (0x1000, 0x102a), (0x103f, 0x1049), (0x1050, 0x1055), (0x105a, 0x105d),
    (0x1061, 0x1061), (0x1065, 0x1066), (0x106e, 0x1070), (0x1075, 0x1081), (0x108e, 0x108e), (0x1090, 0x1099),
    (0x10a0, 0x10c5), (0x10d0, 0x10fa), (0x10fc, 0x10fc), (0x1100, 0x1159), (0x115f, 0x11a2), (0x11a8, 0x11f9),
    (0x1200, 0x1248), (0x124a, 0x124d), (0x1250, 0x1256), (0x1258, 0x1258), (0x125a, 0x125d), (0x1260, 0x1288),
    (0x128a, 0x128d), (0x1290, 0x12b0), (0x12b2, 0x12b5), (0x12b8, 0x12be), (0x12c0, 0x12c0), (0x12c2, 0x12c5),
    (0x12c8, 0x12d6), (0x12d8, 0x1310), (0x1312, 0x1315), (0x1318, 0x135a), (0x1380, 0x138f), (0x13a0, 0x13f4),
    (0x1401, 0x166c), (0x166f, 0x1676), (0x1681, 0x169a), (0x16a0, 0x16ea), (0x16ee, 0x16f0), (0x1700, 0x170c),
    (0x170e, 0x1711), (0x1720, 0x1731), (0x1740, 0x1751), (0x1760, 0x176c), (0x176e, 0x1770), (0x1780, 0x17b3),
    (0x17d7, 0x17d7), (0x17dc, 0x17dc), (0x17e0, 0x17e9), (0x1810, 0x1819), (0x1820, 0x1877), (0x1880, 0x18a8),
    (0x18aa, 0x18aa), (0x1900, 0x191c), (0x1946, 0x196d), (0x1970, 0x1974), (0x1980, 0x19a9), (0x19c1, 0x19c7),
    (0x19d0, 0x19d9), (0x1a00, 0x1a16), (0x1b05, 0x1b33), (0x1b45, 0x1b4b), (0x1b50, 0x1b59), (0x1b83, 0x1ba0),
    (0x1bae, 0x1bb9), (0x1c00, 0x1c23), (0x1c40, 0x1c49), (0x1c4d, 0x1c7d), (0x1d00, 0x1dbf), (0x1e00, 0x1f15),
    (0x1f18, 0x1f1d), (0x1f20, 0x1f45), (0x1f48, 0x1f4d), (0x1f50, 0x1f57), (0x1f59, 0x1f59), (0x1f5b, 0x1f5b),
    (0x1f5d, 0x1f5d), (0x1f5f, 0x1f7d), (0x1f80, 0x1fb4), (0x1fb6, 0x1fbc), (0x1fbe, 0x1fbe), (0x1fc2, 0x1fc4),
    (0x1fc6, 0x1fcc), (0x1fd0, 0x1fd3), (0x1fd6, 0x1fdb), (0x1fe0, 0x1fec), (0x1ff2, 0x1ff4), (0x1ff6, 0x1ffc),
    (0x2071, 0x2071), (0x207f, 0x207f), (0x2090, 0x2094), (0x2102, 0x2102), (0x2107, 0x2107), (0x210a, 0x2113),
    (0x2115, 0x2115), (0x2119, 0x211d), (0x2124, 0x2124), (0x2126, 0x2126), (0x2128, 0x2128), (0x212a, 0x212d),
    (0x212f, 0x2139), (0x213c, 0x213f), (0x2145, 0x2149), (0x214e, 0x214e), (0x2160, 0x2188), (0x2c00, 0x2c2e),
    (0x2c30, 0x2c5e), (0x2c60, 0x2c6f), (0x2c71, 0x2c7d), (0x2c80, 0x2ce4), (0x2d00, 0x2d25), (0x2d30, 0x2d65),
    (0x2d6f, 0x2d6f), (0x2d80, 0x2d96), (0x2da0, 0x2da6), (0x2da8, 0x2dae), (0x2db0, 0x2db6), (0x2db8, 0x2dbe),
    (0x2dc0, 0x2dc6), (0x2dc8, 0x2dce), (0x2dd0, 0x2dd6), (0x2dd8, 0x2dde), (0x3005, 0x3007), (0x3021, 0x3029),
    (0x3031, 0x3035), (0x3038, 0x303c), (0x3041, 0x3096), (0x309d, 0x309f), (0x30a1, 0x30fa), (0x30fc, 0x30ff),
    (0x3105, 0x312d), (0x3131, 0x318e), (0x31a0, 0x31b7), (0x31f0, 0x31ff), (0x3400, 0x4db5), (0x4e00, 0x9fc3),
    (0xa000, 0xa48c), (0xa500, 0xa60c), (0xa610, 0xa62b), (0xa640, 0xa65f), (0xa662, 0xa66e), (0xa680, 0xa697),
    (0xa722, 0xa787), (0xa78b, 0xa78c), (0xa7fb, 0xa801), (0xa803, 0xa805), (0xa807, 0xa80a), (0xa80c, 0xa822),
    (0xa840, 0xa873), (0xa882, 0xa8b3), (0xa8d0, 0xa8d9), (0xa900, 0xa925), (0xa930, 0xa946), (0xaa00, 0xaa28),
    (0xaa40, 0xaa42), (0xaa44, 0xaa4b), (0xaa50, 0xaa59), (0xac00, 0xd7a3), (0xf900, 0xfa2d), (0xfa30, 0xfa6a),
    (0xfa70, 0xfad9), (0xfb00, 0xfb06), (0xfb13, 0xfb17), (0xfb1d, 0xfb1d), (0xfb1f, 0xfb28), (0xfb2a, 0xfb36),
    (0xfb38, 0xfb3c), (0xfb3e, 0xfb3e), (0xfb40, 0xfb41), (0xfb43, 0xfb44), (0xfb46, 0xfbb1), (0xfbd3, 0xfd3d),
    (0xfd50, 0xfd8f), (0xfd92, 0xfdc7), (0xfdf0, 0xfdfb), (0xfe70, 0xfe74), (0xfe76, 0xfefc), (0xff10, 0xff19),
    (0xff21, 0xff3a), (0xff41, 0xff5a), (0xff66, 0xffbe), (0xffc2, 0xffc7), (0xffca, 0xffcf), (0xffd2, 0xffd7),
    (0xffda, 0xffdc),
];

const DIGIT: &[(u16, u16)] = &[
    (0x0030, 0x0039), (0x00b2, 0x00b3), (0x00b9, 0x00b9), (0x0660, 0x0669), (0x06f0, 0x06f9), (0x07c0, 0x07c9),
    (0x0966, 0x096f), (0x09e6, 0x09ef), (0x0a66, 0x0a6f), (0x0ae6, 0x0aef), (0x0b66, 0x0b6f), (0x0be6, 0x0bef),
    (0x0c66, 0x0c6f), (0x0ce6, 0x0cef), (0x0d66, 0x0d6f), (0x0e50, 0x0e59), (0x0ed0, 0x0ed9), (0x0f20, 0x0f29),
    (0x1040, 0x1049), (0x1090, 0x1099), (0x17e0, 0x17e9), (0x1810, 0x1819), (0x1946, 0x194f), (0x19d0, 0x19d9),
    (0x1b50, 0x1b59), (0x1bb0, 0x1bb9), (0x1c40, 0x1c49), (0x1c50, 0x1c59), (0xa620, 0xa629), (0xa8d0, 0xa8d9),
    (0xa900, 0xa909), (0xaa50, 0xaa59), (0xff10, 0xff19),
];

const SPACE: &[(u16, u16)] = &[
    (0x0009, 0x000d), (0x0020, 0x0020), (0x0085, 0x0085), (0x00a0, 0x00a0), (0x1680, 0x1680), (0x180e, 0x180e),
    (0x2000, 0x200a), (0x2028, 0x2029), (0x202f, 0x202f), (0x205f, 0x205f), (0x3000, 0x3000), (0xfeff, 0xfeff),
];

const DOT: &[(u16, u16)] = &[
    (0x0000, 0x0009), (0x000b, 0x000c), (0x000e, 0x2027), (0x202a, 0xffff),
];

fn within(table: &[(u16, u16)], c: u16) -> bool {
    let i = table.partition_point(|&(_, hi)| hi < c);
    i < table.len() && table[i].0 <= c
}

/// `\b`'s word character (MSVC's `_Is_word`): ASCII letters, digits and `_` only, unlike `\w`.
fn is_word(c: u16) -> bool {
    c == b'_' as u16 || (c < 128 && (c as u8).is_ascii_alphanumeric())
}

fn kind(k: u8, c: u16) -> bool {
    let yes = match k.to_ascii_lowercase() {
        b'd' => within(DIGIT, c),
        b'w' => within(WORD, c),
        _ => within(SPACE, c),
    };
    yes != k.is_ascii_uppercase()
}

struct Parse<'a> {
    s: &'a [u16],
    i: usize,
    groups: usize,
    /// the groups whose `)` was read: MSVC refuses a back-reference to any other (error_backref)
    closed: Vec<usize>,
}

impl Parse<'_> {
    fn peek(&self) -> Option<u16> {
        self.s.get(self.i).copied()
    }

    fn eat(&mut self, c: u8) -> bool {
        if self.peek() == Some(c as u16) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    fn alt(&mut self) -> Option<Node> {
        let mut alts = vec![self.seq()?];
        while self.eat(b'|') {
            alts.push(self.seq()?);
        }
        Some(if alts.len() == 1 { alts.pop().unwrap() } else { Node::Alt(alts) })
    }

    fn seq(&mut self) -> Option<Node> {
        let mut items = Vec::new();
        while let Some(c) = self.peek() {
            if c == b'|' as u16 || c == b')' as u16 {
                break;
            }
            let atom = self.atom()?;
            let quantifiable = !matches!(atom, Node::Start | Node::End | Node::Word(_) | Node::Look(..));
            if let Some((min, max)) = self.quantifier()? {
                if !quantifiable {
                    return None;
                }
                let greedy = !self.eat(b'?');
                items.push(Node::Rep(Box::new(atom), min, max, greedy, false));
            } else {
                items.push(atom);
            }
        }
        Some(Node::Seq(items))
    }

    fn number(&mut self) -> Option<u32> {
        let from = self.i;
        let mut n: u32 = 0;
        while let Some(c) = self.peek().filter(|c| (b'0' as u16..=b'9' as u16).contains(c)) {
            n = n.checked_mul(10)?.checked_add((c - b'0' as u16) as u32)?;
            self.i += 1;
        }
        (self.i > from).then_some(n)
    }

    fn quantifier(&mut self) -> Option<Option<(u32, Option<u32>)>> {
        Some(Some(match self.peek() {
            Some(c) if c == b'*' as u16 => {
                self.i += 1;
                (0, None)
            }
            Some(c) if c == b'+' as u16 => {
                self.i += 1;
                (1, None)
            }
            Some(c) if c == b'?' as u16 => {
                self.i += 1;
                (0, Some(1))
            }
            Some(c) if c == b'{' as u16 => {
                self.i += 1;
                let min = self.number()?;
                let max = if self.eat(b',') { if self.peek() == Some(b'}' as u16) { None } else { Some(self.number()?) } } else { Some(min) };
                if !self.eat(b'}') || max.is_some_and(|m| m < min) {
                    return None;
                }
                (min, max)
            }
            _ => return Some(None),
        }))
    }

    fn atom(&mut self) -> Option<Node> {
        let c = self.peek()?;
        self.i += 1;
        Some(match c as u8 {
            _ if c >= 128 => Node::Char(c),
            b'.' => Node::Any,
            b'^' => Node::Start,
            b'$' => Node::End,
            b'(' => {
                let node = if self.eat(b'?') {
                    if self.eat(b':') {
                        Node::Group(Box::new(self.alt()?), None)
                    } else if self.eat(b'=') {
                        Node::Look(Box::new(self.alt()?), false)
                    } else if self.eat(b'!') {
                        Node::Look(Box::new(self.alt()?), true)
                    } else {
                        return None;
                    }
                } else {
                    self.groups += 1;
                    let n = self.groups;
                    Node::Group(Box::new(self.alt()?), Some(n))
                };
                if !self.eat(b')') {
                    return None;
                }
                if let Node::Group(_, Some(n)) = node {
                    self.closed.push(n);
                }
                node
            }
            b'[' => self.class()?,
            b'\\' => self.escape(false)?,
            b'*' | b'+' | b'?' | b'{' | b')' => return None,
            _ => Node::Char(c),
        })
    }

    /// After `\`; `in_class`: `\b` is a backspace there.
    fn escape(&mut self, in_class: bool) -> Option<Node> {
        let c = self.peek()?;
        self.i += 1;
        if c >= 128 {
            return Some(Node::Char(c));
        }
        Some(match c as u8 {
            k @ (b'd' | b'D' | b'w' | b'W' | b's' | b'S') => Node::Class(false, vec![Item::Kind(k)]),
            b'b' if in_class => Node::Char(8),
            b'b' => Node::Word(true),
            b'B' if !in_class => Node::Word(false),
            b'1'..=b'9' if !in_class => {
                self.i -= 1;
                let n = self.number()? as usize;
                if !self.closed.contains(&n) {
                    return None;
                }
                Node::Back(n)
            }
            b'0' => Node::Char(0),
            b't' => Node::Char(9),
            b'n' => Node::Char(10),
            b'v' => Node::Char(11),
            b'f' => Node::Char(12),
            b'r' => Node::Char(13),
            b'c' => {
                let l = self.peek().filter(|&l| l < 128 && (l as u8).is_ascii_alphabetic())?;
                self.i += 1;
                Node::Char(l % 32)
            }
            b'x' | b'u' => {
                let n = if c == b'x' as u16 { 2 } else { 4 };
                let digits = self.s.get(self.i..self.i + n)?;
                let mut v = 0u16;
                for &d in digits {
                    v = v * 16 + (d < 128).then(|| (d as u8 as char).to_digit(16)).flatten()? as u16;
                }
                self.i += n;
                Node::Char(v)
            }
            _ => Node::Char(c),
        })
    }

    fn class(&mut self) -> Option<Node> {
        let neg = self.eat(b'^');
        let mut items = Vec::new();
        loop {
            let c = self.peek()?;
            if c == b']' as u16 {
                self.i += 1;
                break;
            }
            let lo = self.class_atom()?;
            if self.peek() == Some(b'-' as u16) && self.s.get(self.i + 1).is_some_and(|&n| n != b']' as u16) {
                self.i += 1;
                let hi = self.class_atom()?;
                match (lo, hi) {
                    (Item::Range(a, _), Item::Range(b, _)) if a <= b => items.push(Item::Range(a, b)),
                    _ => return None,
                }
            } else {
                items.push(lo);
            }
        }
        Some(Node::Class(neg, items))
    }

    fn class_atom(&mut self) -> Option<Item> {
        let c = self.peek()?;
        self.i += 1;
        if c != b'\\' as u16 {
            return Some(Item::Range(c, c));
        }
        Some(match self.escape(true)? {
            Node::Char(c) => Item::Range(c, c),
            Node::Class(_, mut items) => items.pop()?,
            _ => return None,
        })
    }
}

/// One group as MSVC's matcher keeps it: the "matched" bit (`_Grp_valid`) and the bounds, which
/// outlive the bit.
#[derive(Clone, Copy, Debug, Default)]
struct Cap {
    valid: bool,
    begin: usize,
    end: usize,
}

type State = Vec<Cap>;

/// MSVC's `_Matcher` (sub_1804FD1E0 `_Match_pat`, sub_1804FEDC0 `_Do_if`, sub_1804FF000 `_Do_rep`,
/// sub_180500CC0 `_Do_rep0`): the state is changed in place and put back only where MSVC puts it
/// back, so what a failed try leaves behind is what MSVC's leaves.
struct Run<'a> {
    s: &'a [u16],
    state: State,
    steps: u64,
    over: bool,
}

type Next<'k> = &'k mut dyn FnMut(&mut Run, usize) -> bool;

impl Run<'_> {
    fn one(&self, n: &Node, i: usize) -> Option<bool> {
        let c = *self.s.get(i)?;
        Some(match n {
            Node::Char(x) => *x == c,
            Node::Any => within(DOT, c),
            Node::Class(neg, items) => items.iter().any(|it| match it {
                Item::Range(a, b) => (*a..=*b).contains(&c),
                Item::Kind(k) => kind(*k, c),
            }) != *neg,
            _ => return None,
        })
    }

    /// `n` at `i`, then `k` (the rest of the pattern) from where it ends.
    fn m(&mut self, n: &Node, i: usize, k: Next) -> bool {
        self.steps += 1;
        if self.steps > MAX_STEPS {
            self.over = true;
        }
        if self.over {
            return false;
        }
        match n {
            Node::Char(_) | Node::Any | Node::Class(..) => self.one(n, i) == Some(true) && k(self, i + 1),
            // `^` / `$` also hold after / before a line feed
            Node::Start => (i == 0 || self.s[i - 1] == 10) && k(self, i),
            Node::End => (i == self.s.len() || self.s[i] == 10) && k(self, i),
            Node::Word(at) => {
                // an empty text is a boundary
                let n = self.s.len();
                let bound = if i > 0 { if i == n { is_word(self.s[i - 1]) } else { is_word(self.s[i - 1]) != is_word(self.s[i]) } } else { n == 0 || is_word(self.s[0]) };
                bound == *at && k(self, i)
            }
            Node::Group(inner, None) => self.m(inner, i, k),
            Node::Group(inner, Some(g)) => {
                // the group's start forgets it and every later group
                let g = *g;
                self.state[g].begin = i;
                for c in &mut self.state[g..] {
                    c.valid = false;
                }
                self.m(inner, i, &mut |r: &mut Run, j| {
                    r.state[g].valid = true;
                    r.state[g].end = j;
                    k(r, j)
                })
            }
            Node::Look(inner, neg) => {
                let valid: Vec<bool> = self.state.iter().map(|c| c.valid).collect();
                let found = self.m(inner, i, &mut |_, _| true);
                if found == *neg {
                    // only the bits go back; a failed negative's leftovers stay
                    for (c, v) in self.state.iter_mut().zip(valid) {
                        c.valid = v;
                    }
                    return false;
                }
                k(self, i)
            }
            Node::Back(g) => {
                let c = self.state[*g];
                if !c.valid {
                    return k(self, i);
                }
                let len = c.end - c.begin;
                if i + len > self.s.len() || self.s[c.begin..c.end] != self.s[i..i + len] {
                    return false;
                }
                k(self, i + len)
            }
            Node::Seq(items) => self.seq(items, i, k),
            Node::Alt(alts) => {
                let entry = self.state.clone();
                for a in alts {
                    self.state.clone_from(&entry);
                    if self.m(a, i, k) {
                        return true;
                    }
                }
                false
            }
            Node::Rep(inner, min, max, greedy, true) => self.rep0(inner, *min, *max, *greedy, i, k),
            Node::Rep(inner, min, max, greedy, false) => self.rep(inner, *min, *max, *greedy, 0, i, None, k),
        }
    }

    fn seq(&mut self, items: &[Node], i: usize, k: Next) -> bool {
        match items.split_first() {
            None => k(self, i),
            Some((first, rest)) => self.m(first, i, &mut |r: &mut Run, j| r.seq(rest, j, k)),
        }
    }

    /// `_Do_rep` (sub_1804FF000): `count` iterations done, the last from `last`.
    #[allow(clippy::too_many_arguments)]
    fn rep(&mut self, inner: &Node, min: u32, max: Option<u32>, greedy: bool, count: u32, i: usize, last: Option<usize>, k: Next) -> bool {
        let entry = self.state.clone();
        let progress = count == 0 || last != Some(i);
        let found = if max.is_some_and(|m| m <= count) {
            k(self, i)
        } else if count < min {
            // after an empty iteration the required ones left count as done
            if progress {
                self.more(inner, min, max, greedy, count, i, k)
            } else {
                k(self, i)
            }
        } else if !greedy {
            k(self, i) || (progress && {
                self.state.clone_from(&entry);
                self.more(inner, min, max, greedy, count, i, k)
            })
        } else if progress {
            self.more(inner, min, max, greedy, count, i, k) || {
                self.state.clone_from(&entry);
                k(self, i)
            }
        } else if count > 1 {
            false
        } else {
            // only after an empty first iteration: the rest, with what it captured
            self.state.clone_from(&entry);
            k(self, i)
        };
        if !found {
            self.state = entry;
        }
        found
    }

    #[allow(clippy::too_many_arguments)]
    fn more(&mut self, inner: &Node, min: u32, max: Option<u32>, greedy: bool, count: u32, i: usize, k: Next) -> bool {
        self.m(inner, i, &mut |r: &mut Run, j| r.rep(inner, min, max, greedy, count + 1, j, Some(i), k))
    }

    /// The body once (a simple loop's has one way), its end.
    fn once(&mut self, inner: &Node, i: usize) -> Option<usize> {
        let mut end = None;
        self.m(inner, i, &mut |_, j| {
            end = Some(j);
            true
        })
        .then_some(end?)
    }

    /// `_Do_rep0` (sub_180500CC0), a loop with no alternative and no loop in it: the required
    /// iterations, then the rest after each further one (greedy: the last that matched wins).
    fn rep0(&mut self, inner: &Node, min: u32, max: Option<u32>, greedy: bool, i: usize, k: Next) -> bool {
        let entry = self.state.clone();
        let (mut n, mut at) = (0u32, i);
        if min > 0 {
            loop {
                let Some(j) = self.once(inner, at) else {
                    self.state = entry;
                    return false;
                };
                if j == at {
                    // an empty one: the others would be too
                    n = min - 1;
                }
                at = j;
                n += 1;
                if n >= min {
                    break;
                }
            }
        }
        let mut best: Option<State> = None;
        if k(self, at) {
            if !greedy {
                return true;
            }
            best = Some(self.state.clone());
        }
        loop {
            if max.is_some_and(|m| n >= m) {
                break;
            }
            n += 1;
            // back to where the last iteration ended, the bits as at the start
            for (c, e) in self.state.iter_mut().zip(&entry) {
                c.valid = e.valid;
            }
            let Some(j) = self.once(inner, at) else { break };
            if k(self, j) {
                if !greedy {
                    return true;
                }
                best = Some(self.state.clone());
            }
            if j == at {
                break;
            }
            at = j;
        }
        let found = best.is_some();
        self.state = best.unwrap_or(entry);
        found
    }
}

/// MSVC's loop simplicity (the walk at the end of sub_1804F2050): a loop is simple (`_Do_rep0`)
/// unless an alternative or a loop is inside it or a loop around it; a look-ahead's inside is
/// walked on its own.
fn simplify(n: Node, in_loop: bool) -> Node {
    fn branches(n: &Node) -> bool {
        match n {
            Node::Alt(_) | Node::Rep(..) => true,
            Node::Group(x, _) => branches(x),
            Node::Seq(v) => v.iter().any(branches),
            _ => false,
        }
    }
    match n {
        Node::Rep(x, min, max, greedy, _) => {
            let simple = !in_loop && !branches(&x);
            Node::Rep(Box::new(simplify(*x, true)), min, max, greedy, simple)
        }
        Node::Group(x, g) => Node::Group(Box::new(simplify(*x, in_loop)), g),
        Node::Look(x, neg) => Node::Look(Box::new(simplify(*x, false)), neg),
        Node::Seq(v) => Node::Seq(v.into_iter().map(|x| simplify(x, in_loop)).collect()),
        Node::Alt(v) => Node::Alt(v.into_iter().map(|x| simplify(x, in_loop)).collect()),
        other => other,
    }
}

impl Regex {
    /// `None` where `std::regex`'s constructor throws.
    pub fn new(source: &[u16]) -> Option<Regex> {
        let mut p = Parse { s: source, i: 0, groups: 0, closed: Vec::new() };
        let root = p.alt()?;
        (p.i == source.len()).then(|| Regex { root: simplify(root, false), groups: p.groups })
    }

    /// `regex_match`: the whole of `s`.
    pub fn full_match(&self, s: &[u16]) -> bool {
        let mut run = Run { s, state: vec![Cap::default(); self.groups + 1], steps: 0, over: false };
        let n = s.len();
        let found = run.m(&self.root, 0, &mut |_, j| j == n);
        if run.over {
            static LOGGED: std::sync::Once = std::sync::Once::new();
            // unproven: std::regex throws error_complexity / error_stack (sub_1817FEA1C 11 / 12) at its
            // own counts of _Match_pat calls; these steps are not those counts, and what CSP's caller
            // does with the throw is not read. shortcut: step count of this port, upgrade with the throw.
            LOGGED.call_once(|| eprintln!("CSP filter: a `regex` past the step limit, taken as no match (unproven: std_regex.rs full_match)"));
            return false;
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(p: &str, s: &str) -> bool {
        Regex::new(&p.encode_utf16().collect::<Vec<_>>()).unwrap().full_match(&s.encode_utf16().collect::<Vec<_>>())
    }

    #[test]
    fn ecmascript_basics() {
        assert!(ok("a|ab", "ab"));
        assert!(ok("(a+)b\\1", "aabaa"));
        assert!(!ok("(a+)b\\1", "aaba"));
        assert!(ok("[^\\d]{2,3}", "xy"));
        assert!(!ok("(?!x).", "x"));
        assert!(ok("(?=a)\\w+", "ab"));
        assert!(ok("(a*)*b", "b"));
        assert!(!ok(".", "\n"));
        assert!(Regex::new(&"(a".encode_utf16().collect::<Vec<_>>()).is_none());
        assert!(Regex::new(&"\\2(a)".encode_utf16().collect::<Vec<_>>()).is_none());
    }
}
