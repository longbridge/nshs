//! `encodeURIComponent` and its like: characters as `%XX` escapes of their
//! UTF-8 bytes, and back.

use crate::runtime::string::{StrBuilder, Units};

/// `text` with the characters that are no ASCII letters or digits nor in
/// `keep` as escapes; `None` when it has half of a surrogate pair.
pub fn encode(text: &Units<'_>, keep: &Units<'_>) -> Option<String> {
    let kept = ascii_set(keep);
    let mut out = String::with_capacity(text.len() * 3);
    let mut i = 0;
    while i < text.len() {
        let c = text.at(i) as u32;
        i += 1;
        if c < 128 && kept[c as usize] {
            out.push(c as u8 as char);
            continue;
        }
        let c = match c {
            0xD800..=0xDBFF if i < text.len() => {
                let low = text.at(i) as u32;
                i += 1;
                let low = low.checked_sub(0xDC00).filter(|&low| low < 0x400)?;
                0x10000 + ((c - 0xD800) << 10) + low
            }
            c => c,
        };
        let mut utf8 = [0; 4];
        for &byte in char::from_u32(c)?.encode_utf8(&mut utf8).as_bytes() {
            let digit = |d: u8| char::from(b"0123456789ABCDEF"[usize::from(d)]);
            out.extend(['%', digit(byte >> 4), digit(byte & 15)]);
        }
    }
    Some(out)
}

/// `text` with its escapes as characters, but those of ASCII characters in
/// `reserved`; `None` when one is malformed.
pub fn decode(text: &Units<'_>, reserved: &Units<'_>) -> Option<StrBuilder> {
    let hex = |i: usize| {
        let c = u8::try_from((i < text.len()).then(|| text.at(i))?).ok()?;
        char::from(c).to_digit(16)
    };
    let byte = |i: usize| {
        let escape = i < text.len() && text.at(i) == u16::from(b'%');
        escape.then_some(())?;
        Some((hex(i + 1)? << 4 | hex(i + 2)?) as u8)
    };
    let mut out = StrBuilder::new();
    let mut i = 0;
    while i < text.len() {
        if text.at(i) != u16::from(b'%') {
            out.push_unit(text.at(i));
            i += 1;
            continue;
        }
        let first = byte(i)?;
        let n = match first {
            0..=0x7F => {
                let unit = u16::from(first);
                if (0..reserved.len()).any(|k| reserved.at(k) == unit) {
                    (i..i + 3).for_each(|k| out.push_unit(text.at(k)));
                } else {
                    out.push_unit(unit);
                }
                i += 3;
                continue;
            }
            0xC0..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xF7 => 4,
            _ => return None,
        };
        let mut utf8 = [first, 0, 0, 0];
        for (k, next) in utf8[..n].iter_mut().enumerate().skip(1) {
            *next = byte(i + 3 * k)?;
        }
        // (Checks that they are one character, as short as can be.)
        let c = std::str::from_utf8(&utf8[..n]).ok()?.chars().next()?;
        out.push_code_point(c as u32);
        i += 3 * n;
    }
    Some(out)
}

/// The ASCII letters and digits, and the characters of `more`.
fn ascii_set(more: &Units<'_>) -> [bool; 128] {
    let mut set = [false; 128];
    for (c, is) in (0u8..).zip(&mut set) {
        *is = c.is_ascii_alphanumeric();
    }
    for i in 0..more.len() {
        if let Some(is) = set.get_mut(more.at(i) as usize) {
            *is = true;
        }
    }
    set
}
