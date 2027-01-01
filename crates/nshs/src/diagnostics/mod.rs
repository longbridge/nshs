//! Diagnostics shared by every stage of the nshs compiler.
//!
//! A [`Diagnostic`] carries an error code (`NSHSxxxx` for errors,
//! `NSHS-Pxxxx` for performance warnings), a message, an optional primary
//! [`Span`] and optional notes / help. [`SourceMap`] owns the source files
//! and renders diagnostics in a rustc-like format.

use std::{
    borrow::Cow,
    fmt::{self, Write as _},
    sync::OnceLock,
};

pub mod map;
pub mod names;
pub mod timing;

/// The name of a file as shown: without the version (`Counter?2.tsx`) that
/// tells the versions of a module in one program apart (`crate::driver::
/// Linking`).
pub fn shown_name(name: &str) -> Cow<'_, str> {
    if let Some((before, rest)) = name.rsplit_once('?') {
        let after = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        if after.len() < rest.len() && (after.is_empty() || after.starts_with('.')) {
            return format!("{before}{after}").into();
        }
    }
    name.into()
}

/// Identifies a file inside a [`SourceMap`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct FileId(pub u32);

/// A byte range inside one source file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Span {
    pub file: FileId,
    pub start: u32,
    pub end: u32,
}

impl Span {
    pub fn new(file: FileId, start: u32, end: u32) -> Self {
        Self { file, start, end }
    }

    /// The smallest span covering both `self` and `other` (same file).
    pub fn to(self, other: Span) -> Span {
        Span {
            file: self.file,
            start: self.start.min(other.start),
            end: self.end.max(other.end),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Info,
    Warning,
    Error,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Severity::Info => "info",
            Severity::Warning => "warning",
            Severity::Error => "error",
        })
    }
}

/// One compiler message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: &'static str,
    pub message: String,
    pub span: Option<Span>,
    /// Text shown under the caret of the primary span.
    pub label: Option<String>,
    pub notes: Vec<String>,
    pub help: Option<String>,
}

impl Diagnostic {
    pub fn error(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Error,
            code,
            message: message.into(),
            span: None,
            label: None,
            notes: Vec::new(),
            help: None,
        }
    }

    /// A note that is only shown on request (performance level P1).
    pub fn info(code: &'static str, message: impl Into<String>) -> Self {
        let mut d = Self::warning(code, message);
        d.severity = Severity::Info;
        d
    }

    /// Whether this is a performance warning (`NSHS-P...`).
    pub fn is_perf(&self) -> bool {
        self.code.starts_with("NSHS-P")
    }

    pub fn warning(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Warning,
            ..Self::error(code, message)
        }
    }

    pub fn with_span(mut self, span: Span) -> Self {
        self.span = Some(span);
        self
    }

    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }

    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = Some(help.into());
        self
    }
}

/// An ordered collection of diagnostics.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Diagnostics {
    items: Vec<Diagnostic>,
}

/// `text` without the namespaces of modules (`#m6.Point` is `Point` of the
/// sixth module, a name of the compiler's own); `None` where it has none.
pub fn without_modules(text: &str) -> Option<String> {
    let mut found = false;
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("#m") {
        let (before, name) = rest.split_at(at);
        out.push_str(before);
        let digits = (name[2..].bytes()).take_while(u8::is_ascii_digit).count();
        let end = 2 + digits;
        if digits > 0 && name[end..].starts_with('.') {
            found = true;
            rest = &name[end + 1..];
        } else {
            out.push_str("#m");
            rest = &name[2..];
        }
    }
    out.push_str(rest);
    found.then_some(out)
}

impl Diagnostics {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, mut diagnostic: Diagnostic) {
        let d = &mut diagnostic;
        let texts = (d.label.iter_mut().chain(&mut d.help)).chain(&mut d.notes);
        for text in texts.chain(std::iter::once(&mut d.message)) {
            if let Some(plain) = without_modules(text) {
                *text = plain;
            }
        }
        self.items.push(diagnostic);
    }

    pub fn extend(&mut self, other: Diagnostics) {
        self.items.extend(other.items);
    }

    /// Keeps the diagnostics for which `f` holds.
    pub fn retain(&mut self, f: impl FnMut(&Diagnostic) -> bool) {
        self.items.retain(f);
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Diagnostic> {
        self.items.iter_mut()
    }

    /// Removes and returns the diagnostics after the first `len`.
    pub fn split_off(&mut self, len: usize) -> Vec<Diagnostic> {
        self.items.split_off(len.min(self.items.len()))
    }

    /// Drops the diagnostics after the first `len`.
    pub fn truncate(&mut self, len: usize) {
        self.items.truncate(len);
    }

    pub fn has_errors(&self) -> bool {
        self.items.iter().any(|d| d.severity == Severity::Error)
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Diagnostic> {
        self.items.iter()
    }

    /// Removes consecutive duplicates (after [`Diagnostics::sort`]).
    pub fn dedup(&mut self) {
        self.items.dedup();
    }

    /// Sorts by file and position so output is deterministic.
    pub fn sort(&mut self) {
        self.items
            .sort_by_key(|d| d.span.map(|s| (s.file, s.start, s.end)).unwrap_or_default());
    }
}

impl IntoIterator for Diagnostics {
    type IntoIter = std::vec::IntoIter<Diagnostic>;
    type Item = Diagnostic;

    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter()
    }
}

/// The text of a source file (`&'static str` or `String`: one that the
/// program is built with is not copied).
pub type Text = Cow<'static, str>;

/// One source file.
#[derive(Debug, Clone)]
pub struct SourceFile {
    pub name: String,
    pub text: Text,
    /// Bytes put before `text` when parsing it (such as `export default ` for
    /// a JSON module), taken off in [`Self::line_col`].
    prefix: u32,
    /// Where its lines start, made when it is asked for.
    line_starts: OnceLock<Vec<u32>>,
}

impl SourceFile {
    pub fn new(name: impl Into<String>, text: impl Into<Text>) -> Self {
        Self {
            name: name.into(),
            text: text.into(),
            prefix: 0,
            line_starts: OnceLock::new(),
        }
    }

    fn line_starts(&self) -> &[u32] {
        self.line_starts.get_or_init(|| {
            let ends = self.text.bytes().zip(1..).filter(|(b, _)| *b == b'\n');
            std::iter::once(0).chain(ends.map(|(_, i)| i)).collect()
        })
    }

    /// Maps a byte offset in the parsed input to a zero-based line and
    /// one-based character column in the original text. For JSON modules,
    /// offsets include the wrapper prefix. The prefix maps to the start
    /// of the file and the suffix to its end. For unwrapped files, see
    /// [`place_in_text`] for offsets in copies of code.
    pub fn line_col(&self, offset: u32) -> (usize, usize) {
        let offset = if self.prefix > 0 {
            offset
                .saturating_sub(self.prefix)
                .min(self.text.len() as u32)
        } else {
            place_in_text(offset, self.text.len())
        };
        let line = match self.line_starts().binary_search(&offset) {
            Ok(l) => l,
            Err(l) => l - 1,
        };
        let start = self.line_starts()[line] as usize;
        let end = self
            .text
            .floor_char_boundary((offset as usize).min(self.text.len()));
        let col = self.text[start..end].chars().count() + 1;
        (line, col)
    }

    /// The text of a zero-based line, without the trailing newline.
    pub fn line_text(&self, line: usize) -> &str {
        let start = self.line_starts()[line] as usize;
        let end = self
            .line_starts()
            .get(line + 1)
            .map(|&e| e as usize)
            .unwrap_or(self.text.len());
        self.text[start..end].trim_end_matches(['\n', '\r'])
    }
}

/// Where in a text of `len` bytes the code at `offset` is written: copies of
/// code (each at places of its own, as names are known by them) are a
/// multiple of `len + 1` after it.
pub fn place_in_text(offset: u32, len: usize) -> u32 {
    match offset as usize > len {
        true => offset % (len as u32 + 1),
        false => offset,
    }
}

/// Owns every source file of a compilation.
#[derive(Debug, Clone, Default)]
pub struct SourceMap {
    files: Vec<SourceFile>,
}

impl SourceMap {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, name: impl Into<String>, text: impl Into<Text>) -> FileId {
        self.files.push(SourceFile::new(name, text));
        FileId(self.files.len() as u32 - 1)
    }

    /// Gives file `id` another text.
    pub fn replace(&mut self, id: FileId, text: impl Into<Text>) {
        let file = &mut self.files[id.0 as usize];
        *file = SourceFile::new(std::mem::take(&mut file.name), text);
    }

    /// Records how many bytes were put before file `id`'s text when parsing it.
    pub(crate) fn set_prefix(&mut self, id: FileId, bytes: u32) {
        self.files[id.0 as usize].prefix = bytes;
    }

    /// Number of files.
    pub fn len(&self) -> usize {
        self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    pub fn file(&self, id: FileId) -> &SourceFile {
        &self.files[id.0 as usize]
    }

    /// The files and their ids.
    pub fn iter(&self) -> impl Iterator<Item = (FileId, &SourceFile)> {
        (self.files.iter().enumerate()).map(|(i, f)| (FileId(i as u32), f))
    }

    /// The first file of this name.
    pub fn find(&self, name: &str) -> Option<FileId> {
        self.iter().find(|(_, f)| f.name == name).map(|(id, _)| id)
    }

    /// Renders one diagnostic in a rustc-like layout.
    pub fn render(&self, d: &Diagnostic) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "{}[{}]: {}", d.severity, d.code, d.message);
        if let Some(span) = d.span {
            let file = self.file(span.file);
            let (line, col) = file.line_col(span.start);
            let (end_line, end_col) = file.line_col(span.end.max(span.start));
            let line_no = (line + 1).to_string();
            let pad = " ".repeat(line_no.len());
            let name = shown_name(&file.name);
            let _ = writeln!(out, "{pad}--> {name}:{}:{col}", line + 1);
            let _ = writeln!(out, "{pad} |");
            let text = file.line_text(line);
            let _ = writeln!(out, "{line_no} | {text}");
            let width = if end_line == line {
                end_col.saturating_sub(col).max(1)
            } else {
                text.chars().count().saturating_sub(col - 1).max(1)
            };
            let mut caret = format!("{pad} | {}{}", " ".repeat(col - 1), "^".repeat(width));
            if let Some(label) = &d.label {
                caret.push(' ');
                caret.push_str(label);
            }
            let _ = writeln!(out, "{caret}");
            if !d.notes.is_empty() || d.help.is_some() {
                let _ = writeln!(out, "{pad} |");
            }
            for note in &d.notes {
                let _ = writeln!(out, "{pad} = note: {note}");
            }
            if let Some(help) = &d.help {
                let _ = writeln!(out, "{pad} = help: {help}");
            }
        } else {
            for note in &d.notes {
                let _ = writeln!(out, "  = note: {note}");
            }
            if let Some(help) = &d.help {
                let _ = writeln!(out, "  = help: {help}");
            }
        }
        out
    }

    /// Renders all diagnostics, separated by blank lines.
    pub fn render_all(&self, diags: &Diagnostics) -> String {
        diags
            .iter()
            .map(|d| self.render(d))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_caret_under_span() {
        let mut sm = SourceMap::new();
        let f = sm.add("main.ts", "let a = 1;\nlet b = a + true;\n");
        let d = Diagnostic::error("NSHS2001", "type mismatch")
            .with_span(Span::new(f, 19, 27))
            .with_label("here")
            .with_help("fix it");
        let text = sm.render(&d);
        assert_eq!(
            text,
            "error[NSHS2001]: type mismatch\n --> main.ts:2:9\n  |\n2 | let b = a + true;\n  |         ^^^^^^^^ here\n  |\n  = help: fix it\n"
        );
    }

    #[test]
    fn line_col_handles_last_line_without_newline() {
        let f = SourceFile::new("x", "ab\ncd");
        assert_eq!(f.line_col(4), (1, 2));
        assert_eq!(f.line_text(1), "cd");
    }

    #[test]
    fn line_col_with_prefix_handles_non_ascii_and_trailing_bytes() {
        let mut sm = SourceMap::new();
        let prefix = "export default ".len() as u32;
        let json = r#"{"a":"师师师师师师师师","b":"师师师师师师师师"}"#;
        let f = sm.add("names.json", json);
        sm.set_prefix(f, prefix);
        let file = sm.file(f);
        // Inside the synthetic prefix.
        assert_eq!(file.line_col(0), (0, 1));
        assert_eq!(file.line_col(prefix - 1), (0, 1));
        // Byte 5 of `json` (`"` before `师`) is byte 20 in the wrapped text,
        // which fell inside `师` (bytes 18..21) without subtracting `prefix`.
        assert_eq!(file.line_col(prefix + 5), (0, 6));
        assert_eq!(file.line_col(prefix + 32), (0, 17));
        // Trailing `;\n` past `text.len()` clamps rather than wrapping via
        // `place_in_text`.
        let short = sm.add("short.json", "你好");
        sm.set_prefix(short, prefix);
        assert_eq!(sm.file(short).line_col(prefix + 7), (0, 3));
        assert_eq!(sm.file(short).line_col(prefix + 8), (0, 3));
        // Empty JSON module.
        let empty = sm.add("empty.json", "");
        sm.set_prefix(empty, prefix);
        assert_eq!(sm.file(empty).line_col(prefix), (0, 1));
        assert_eq!(sm.file(empty).line_col(prefix + 1), (0, 1));
        // Replacing a file resets its prefix.
        sm.replace(short, "你好");
        assert_eq!(sm.file(short).line_col(3), (0, 2));
        // A byte offset inside a multi-byte character does not panic.
        assert_eq!(sm.file(short).line_col(1), (0, 1));
    }
}

/// Error and warning codes.
///
/// * `NSHS0xxx`: syntax errors and features that are planned but not
///   implemented yet.
/// * `NSHS1xxx`: features nshs does not support by design (design doc section
///   1.2.3).
/// * `NSHS2xxx`: type errors.
/// * `NSHS3xxx`: other semantic errors (control flow, declarations).
pub mod codes {
    pub const SYNTAX: &str = "NSHS0001";
    pub const NOT_IMPLEMENTED: &str = "NSHS0900";

    pub const WITH: &str = "NSHS1001";
    pub const EVAL: &str = "NSHS1002";
    pub const NEW_FUNCTION: &str = "NSHS1003";
    pub const ARGUMENTS: &str = "NSHS1004";
    pub const DECORATOR: &str = "NSHS1006";
    pub const REFLECTION: &str = "NSHS1007";
    pub const IMPLICIT_ANY: &str = "NSHS1008";
    pub const PROTOTYPE: &str = "NSHS1010";
    /// Intersection types that cannot be merged (classes, unions).
    pub const INTERSECTION: &str = "NSHS1012";
    /// What a JavaScript build cannot express.
    pub const NO_JAVASCRIPT: &str = "NSHS1013";

    pub const TYPE_MISMATCH: &str = "NSHS2001";
    pub const UNKNOWN_TYPE: &str = "NSHS2002";
    pub const UNRESOLVED_NAME: &str = "NSHS2003";
    pub const BAD_OPERANDS: &str = "NSHS2004";
    pub const NOT_CALLABLE: &str = "NSHS2005";
    pub const ARG_COUNT: &str = "NSHS2006";
    pub const NEEDS_RETURN_TYPE: &str = "NSHS2007";
    pub const MISSING_RETURN: &str = "NSHS2008";
    pub const LITERAL_RANGE: &str = "NSHS2009";
    pub const NO_PROPERTY: &str = "NSHS2010";
    pub const NOT_INDEXABLE: &str = "NSHS2011";
    pub const CANNOT_INFER: &str = "NSHS2012";
    pub const NOT_ITERABLE: &str = "NSHS2013";
    pub const NO_THIS: &str = "NSHS2014";
    pub const ACCESS: &str = "NSHS2015";
    pub const ABSTRACT: &str = "NSHS2016";
    pub const OVERRIDE: &str = "NSHS2017";
    pub const NOT_A_CLASS: &str = "NSHS2018";
    pub const SUPER: &str = "NSHS2019";
    pub const UNKNOWN_MODULE: &str = "NSHS2020";
    pub const NO_EXPORT: &str = "NSHS2021";
    pub const PRIVATE_MODULE: &str = "NSHS2022";
    pub const GENERIC_RECURSION: &str = "NSHS2023";

    pub const ASSIGN_CONST: &str = "NSHS3001";
    pub const INVALID_TARGET: &str = "NSHS3002";
    pub const DUPLICATE: &str = "NSHS3003";
    pub const BAD_JUMP: &str = "NSHS3004";
    pub const UNINITIALIZED: &str = "NSHS3005";

    // Performance warnings (design doc 1.2.4).
    /// A dictionary access (P1).
    pub const PERF_DICT: &str = "NSHS-P1001";
    /// Dynamic paths (design doc 11.17), each P2: a property of an `any`
    /// value read or written.
    pub const PERF_ANY_ACCESS: &str = "NSHS-P2001";
    /// A call through `any`.
    pub const PERF_ANY_CALL: &str = "NSHS-P2002";
    /// A property the value's type does not have, read through `as`, an
    /// intersection or `in` (from the value's dynamic area), or a checked
    /// conversion of an `any` value.
    pub const PERF_DYN_PROP: &str = "NSHS-P2003";
    /// A property added, defined or deleted at run time
    /// (`Object.defineProperty`, `delete`).
    pub const PERF_DYN_DEFINE: &str = "NSHS-P2004";
    /// An interface whose fields are served from dynamic areas (an object
    /// lacking them used as it).
    pub const PERF_OPEN_IFACE: &str = "NSHS-P2005";
    /// An operator on `any` values.
    pub const PERF_ANY_OP: &str = "NSHS-P2006";
}
