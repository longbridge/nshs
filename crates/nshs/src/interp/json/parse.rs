//! JSON text as values of no particular type.

use crate::{
    mir::PrimKind,
    runtime::{Heap, Raw, RuntimeError, StrBuilder, Units, NULL},
};

pub(super) struct Parser<'a, 'h> {
    pub(super) s: Units<'a>,
    pub(super) i: usize,
    pub(super) heap: &'h mut Heap,
    /// The values so far of the arrays and objects around the position.
    values: Vec<Raw>,
}

/// The JSON value kind starting with `c`, for messages.
pub(super) fn token_kind(c: Option<char>) -> &'static str {
    match c {
        Some('{') => "an object",
        Some('[') => "an array",
        Some('"') => "a string",
        Some('t' | 'f') => "a boolean",
        Some('n') => "null",
        Some('-' | '0'..='9') => "a number",
        _ => "invalid JSON",
    }
}

/// Whether `u` holds the UTF-16 encoding of `s`.
fn units_eq(u: Units<'_>, s: &str) -> bool {
    if let Units::One(b) = u {
        if b.is_ascii() {
            return b == s.as_bytes();
        }
    }
    let mut n = 0;
    for (i, c) in s.encode_utf16().enumerate() {
        if i >= u.len() || u.at(i) != c {
            return false;
        }
        n = i + 1;
    }
    n == u.len()
}

/// The number of units of `text` before one that ends a string or stands for
/// another.
fn plain_len(text: Units<'_>) -> usize {
    const ONES: u64 = u64::MAX / 0xFF;
    const HIGH: u64 = ONES * 0x80;
    let special = |c: u16| c == u16::from(b'"') || c == u16::from(b'\\') || c < 0x20;
    let b = match text {
        Units::One(b) => b,
        Units::Two(w) => return w.iter().position(|&c| special(c)).unwrap_or(w.len()),
    };
    let (words, rest) = b.as_chunks::<8>();
    for (i, word) in words.iter().enumerate() {
        let word = u64::from_le_bytes(*word);
        // The high bits of the bytes less than `n` (and maybe of some after
        // the first such one).
        let less = |word: u64, n: u8| word.wrapping_sub(ONES * u64::from(n)) & !word;
        let is = |c: u8| less(word ^ (ONES * u64::from(c)), 1);
        let found = (less(word, 0x20) | is(b'"') | is(b'\\')) & HIGH;
        if found != 0 {
            return i * 8 + found.trailing_zeros() as usize / 8;
        }
    }
    let end = rest.iter().position(|&c| special(u16::from(c)));
    words.len() * 8 + end.unwrap_or(rest.len())
}

/// The number at the start of `b` and its length, when it has at most 15
/// digits and no exponent: such a number is one of two exact ones divided.
fn short_number(b: &[u8]) -> Option<(f64, usize)> {
    const POWERS: [f64; 16] = [
        1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
    ];
    let negative = b.first() == Some(&b'-');
    let start = usize::from(negative);
    let (mut i, mut digits, mut point) = (start, 0u64, None);
    while let Some(&c) = b.get(i) {
        match c {
            b'0'..=b'9' => digits = digits.wrapping_mul(10).wrapping_add(u64::from(c - b'0')),
            b'.' if point.is_none() && i > start => point = Some(i),
            b'.' | b'e' | b'E' => return None,
            _ => break,
        }
        i += 1;
        if i > start + 16 {
            return None;
        }
    }
    let whole = point.unwrap_or(i) - start;
    let after = point.map_or(0, |p| i - p - 1);
    let leading_zero = whole > 1 && b[start] == b'0';
    if whole == 0 || leading_zero || (point.is_some() && after == 0) || whole + after > 15 {
        return None;
    }
    let x = digits as f64 / POWERS[after];
    Some((if negative { -x } else { x }, i))
}

impl<'a, 'h> Parser<'a, 'h> {
    pub(super) fn new(s: Units<'a>, heap: &'h mut Heap) -> Self {
        Self {
            s,
            i: 0,
            heap,
            values: Vec::new(),
        }
    }

    /// The unit at the position, as a character (surrogates, which only
    /// occur inside strings, as U+FFFD).
    pub(crate) fn peek(&self) -> Option<char> {
        (self.i < self.s.len())
            .then(|| char::from_u32(self.s.at(self.i) as u32).unwrap_or('\u{fffd}'))
    }

    pub(crate) fn rest_starts_with(&self, word: &str) -> bool {
        self.s.starts_with_at(&Units::One(word.as_bytes()), self.i)
    }

    pub(crate) fn ws(&mut self) {
        while matches!(self.peek(), Some(' ' | '\t' | '\n' | '\r')) {
            self.i += 1;
        }
    }

    pub(crate) fn fail<T>(&self) -> Result<T, RuntimeError> {
        Err(RuntimeError::syntax(match self.peek() {
            Some(c) => format!("Unexpected token '{c}' in JSON at position {}", self.i),
            None => "Unexpected end of JSON input".into(),
        }))
    }

    pub(crate) fn eat(&mut self, c: char) -> Result<(), RuntimeError> {
        self.ws();
        if self.peek() == Some(c) {
            self.i += 1;
            Ok(())
        } else {
            self.fail()
        }
    }

    fn hex4(&mut self) -> Result<u16, RuntimeError> {
        let mut v = 0u16;
        for _ in 0..4 {
            let Some(d) = self.peek().and_then(|c| c.to_digit(16)) else {
                return self.fail();
            };
            v = v * 16 + d as u16;
            self.i += 1;
        }
        Ok(v)
    }

    pub(crate) fn string(&mut self) -> Result<StrBuilder, RuntimeError> {
        self.eat('"')?;
        let mut out = StrBuilder::new();
        loop {
            let Some(c) = self.peek() else {
                return self.fail();
            };
            let unit = self.s.at(self.i);
            self.i += 1;
            match c {
                '"' => break,
                '\\' => {
                    let Some(e) = self.peek() else {
                        return self.fail();
                    };
                    self.i += 1;
                    let u = match e {
                        '"' | '\\' | '/' => e as u16,
                        'n' => 0x0A,
                        'r' => 0x0D,
                        't' => 0x09,
                        'b' => 0x08,
                        'f' => 0x0C,
                        'u' => self.hex4()?,
                        _ => {
                            self.i -= 1;
                            return self.fail();
                        }
                    };
                    out.push_unit(u);
                }
                c if (c as u32) < 0x20 => {
                    self.i -= 1;
                    return self.fail();
                }
                _ => out.push_unit(unit),
            }
        }
        Ok(out)
    }

    /// The string at the position, as a value.
    pub(crate) fn text(&mut self) -> Result<Raw, RuntimeError> {
        self.ws();
        if self.peek() == Some('"') {
            let start = self.i + 1;
            let len = plain_len(self.s.slice(start, self.s.len()));
            let end = start + len;
            if end < self.s.len() && self.s.at(end) == u16::from(b'"') {
                self.i = end + 1;
                return Ok(self.heap.alloc_units(self.s.slice(start, end)));
            }
        }
        let built = self.string()?;
        Ok(self.heap.alloc_built(&built))
    }

    /// The property name at the position: its slot in an object of `shape`,
    /// which is given the property if it has none of the name.
    fn property(&mut self, shape: &mut u32) -> Result<u32, RuntimeError> {
        self.ws();
        if let (Units::One(b), Some('"')) = (self.s, self.peek()) {
            let rest = &b[self.i + 1..];
            // (Most objects are like the one before.)
            if let Some((next, key)) = self.heap.shapes().predicted(*shape) {
                if rest.get(key.len()) == Some(&b'"') && rest.starts_with(key) {
                    self.i += key.len() + 2;
                    let slot = self.heap.shapes().len_of(*shape);
                    *shape = next;
                    return Ok(slot);
                }
            }
            let len = plain_len(Units::One(rest));
            let key = &rest[..len];
            if let (Some(b'"'), true) = (rest.get(len), key.is_ascii()) {
                self.i += len + 2;
                let key = std::str::from_utf8(key).expect("ASCII");
                return Ok(self.heap.shapes().slot_or_add(shape, key));
            }
        }
        let key = self.string()?.units().to_string_lossy();
        Ok(self.heap.shapes().slot_or_add(shape, &key))
    }

    /// A number literal at the position.
    pub(crate) fn number(&mut self) -> Result<f64, RuntimeError> {
        if let Units::One(b) = self.s {
            if let Some((x, len)) = short_number(&b[self.i..]) {
                self.i += len;
                return Ok(x);
            }
        }
        let start = self.i;
        if self.peek() == Some('-') {
            self.i += 1;
        }
        let digits = |p: &mut Self| {
            let st = p.i;
            while p.peek().is_some_and(|c| c.is_ascii_digit()) {
                p.i += 1;
            }
            p.i > st
        };
        let first = self.i;
        if !digits(self) {
            return self.fail();
        }
        // (No digits after a first 0.)
        if self.i > first + 1 && self.s.at(first) == u16::from(b'0') {
            self.i = first + 1;
            return self.fail();
        }
        if self.peek() == Some('.') {
            self.i += 1;
            if !digits(self) {
                return self.fail();
            }
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            self.i += 1;
            if matches!(self.peek(), Some('+' | '-')) {
                self.i += 1;
            }
            if !digits(self) {
                return self.fail();
            }
        }
        let x = match self.s.slice(start, self.i) {
            Units::One(b) => std::str::from_utf8(b).ok().and_then(|t| t.parse().ok()),
            u => u.to_string_lossy().parse().ok(),
        };
        Ok(x.unwrap_or(f64::NAN))
    }

    /// A property key at the position, compared without decoding when it
    /// has no escapes: the index of the matching name in `names`, if any,
    /// looked for at `likely` first.
    pub(crate) fn key<T>(
        &mut self,
        names: &[(String, T)],
        likely: usize,
    ) -> Result<Option<usize>, RuntimeError> {
        let find = |key: Units<'_>| {
            let is = |n: &(String, T)| units_eq(key, &n.0);
            match names.get(likely).is_some_and(is) {
                true => Some(likely),
                false => names.iter().position(is),
            }
        };
        self.eat('"')?;
        let start = self.i;
        let end = start + plain_len(self.s.slice(start, self.s.len()));
        if end < self.s.len() && self.s.at(end) == u16::from(b'"') {
            self.i = end + 1;
            return Ok(find(self.s.slice(start, end)));
        }
        // Escapes (or an error): decode it.
        self.i = start - 1;
        let k = self.string()?;
        Ok(find(k.units()))
    }

    pub(crate) fn value(&mut self) -> Result<Raw, RuntimeError> {
        self.ws();
        let Some(c) = self.peek() else {
            return self.fail();
        };
        match c {
            '{' => {
                self.i += 1;
                let first = self.values.len();
                let mut shape = 0;
                self.ws();
                if self.peek() == Some('}') {
                    self.i += 1;
                } else {
                    loop {
                        let slot = self.property(&mut shape)? as usize;
                        self.eat(':')?;
                        let v = self.value()?;
                        // (A repeated key keeps the last value.)
                        match self.values.get_mut(first + slot) {
                            Some(known) => *known = v,
                            None => self.values.push(v),
                        }
                        self.ws();
                        match self.peek() {
                            Some(',') => self.i += 1,
                            Some('}') => {
                                self.i += 1;
                                break;
                            }
                            _ => return self.fail(),
                        }
                    }
                }
                let object = self.heap.alloc_dyn_of(shape, &self.values[first..]);
                self.values.truncate(first);
                Ok(object)
            }
            '[' => {
                self.i += 1;
                let first = self.values.len();
                self.ws();
                if self.peek() == Some(']') {
                    self.i += 1;
                } else {
                    loop {
                        let item = self.value()?;
                        self.values.push(item);
                        self.ws();
                        match self.peek() {
                            Some(',') => self.i += 1,
                            Some(']') => {
                                self.i += 1;
                                break;
                            }
                            _ => return self.fail(),
                        }
                    }
                }
                let array = self.heap.alloc_refs(&self.values[first..]);
                self.values.truncate(first);
                Ok(array)
            }
            '"' => self.text(),
            't' if self.rest_starts_with("true") => {
                self.i += 4;
                Ok(self.heap.alloc_prim(PrimKind::Bool.tag(), 1))
            }
            'f' if self.rest_starts_with("false") => {
                self.i += 5;
                Ok(self.heap.alloc_prim(PrimKind::Bool.tag(), 0))
            }
            'n' if self.rest_starts_with("null") => {
                self.i += 4;
                Ok(NULL)
            }
            '-' | '0'..='9' => {
                let x = self.number()?;
                Ok(self.heap.alloc_prim(PrimKind::F64.tag(), x.to_bits()))
            }
            _ => self.fail(),
        }
    }
}
