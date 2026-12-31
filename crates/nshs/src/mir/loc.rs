//! Where code comes from.

use super::{
    table::{Texts, Words},
    types::FuncId,
};

/// Where an instruction comes from, as one number (Cranelift keeps 31 bits
/// of a source location): nothing (0), a place of the sources (1 + an index
/// into [`Program::positions`]), or, with [`SourceLoc::INLINED`] set, an
/// inlined instruction (an index into [`Program::inline_locs`]).
///
/// [`Program::positions`]: super::Program::positions
/// [`Program::inline_locs`]: super::Program::inline_locs
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Default, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct SourceLoc(u32);

/// A place of the sources: a file (an index into [`Program::source_files`]),
/// a line and a column (from 1).
///
/// [`Program::source_files`]: super::Program::source_files
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Position {
    pub file: u32,
    pub line: u32,
    pub column: u32,
}

impl SourceLoc {
    pub const NONE: Self = Self(0);
    /// Set in the locations of inlined instructions.
    const INLINED: u32 = 1 << 30;

    /// The location of entry `index` of the positions (`NONE` when out of
    /// range).
    pub fn at(index: usize) -> Self {
        match u32::try_from(index) {
            Ok(i) if i < Self::INLINED - 1 => Self(i + 1),
            _ => Self::NONE,
        }
    }

    /// The location of entry `index` of the inlined ones (`NONE` when out of
    /// range).
    pub fn inlined(index: usize) -> Self {
        match u32::try_from(index) {
            Ok(i) if i < Self::INLINED => Self(i | Self::INLINED),
            _ => Self::NONE,
        }
    }

    /// The index into the inlined ones of an inlined location.
    pub fn inlined_index(self) -> Option<usize> {
        (self.0 & Self::INLINED != 0).then_some((self.0 & !Self::INLINED) as usize)
    }

    pub fn is_valid(self) -> bool {
        self.0 != 0
    }

    /// The place of a location that is not inlined.
    pub fn position(self, positions: &[Position]) -> Option<Position> {
        if self.0 & Self::INLINED != 0 {
            return None;
        }
        positions.get(self.0.checked_sub(1)? as usize).copied()
    }

    /// The number it is (below 2^31), as code keeps it.
    pub fn bits(self) -> u32 {
        self.0
    }

    /// The location of [`Self::bits`].
    pub fn from_bits(bits: u32) -> Self {
        Self(bits)
    }
}

/// Where an inlined instruction comes from: it runs as part of `func` at
/// `loc`, a body inlined at `call` (a location of the function it was
/// inlined into). Either location may itself be inlined, so an error raised
/// there shows the frames the calls would have had ([`Places::expand_frames`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct InlineLoc {
    pub func: FuncId,
    pub loc: SourceLoc,
    pub call: SourceLoc,
}

/// The places in the sources of a program's code, as they are kept.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Places {
    /// [`Program::source_files`](super::Program::source_files).
    files: Texts,
    /// [`Program::positions`](super::Program::positions), three words each.
    positions: Words,
    /// [`Program::inline_locs`](super::Program::inline_locs), likewise.
    inlined: Words,
}

impl Places {
    pub fn new(prog: &super::Program) -> Self {
        let positions = prog.positions.iter();
        let inlined = prog.inline_locs.iter();
        Self {
            files: Texts::new(&prog.source_files),
            positions: Words::new(positions.flat_map(|p| [p.file, p.line, p.column]).collect()),
            inlined: Words::new(
                (inlined.flat_map(|l| [l.func.0, l.loc.bits(), l.call.bits()])).collect(),
            ),
        }
    }

    /// The file, line and column of a location that is not inlined.
    pub fn find(&self, loc: SourceLoc) -> Option<(&str, u32, u32)> {
        if loc.inlined_index().is_some() {
            return None;
        }
        let at = loc.bits().checked_sub(1)? as usize * 3;
        let &[file, line, column] = self.positions.get(at..at + 3)? else {
            return None;
        };
        let file = self.files.get(file as usize).filter(|f| !f.is_empty())?;
        Some((file, line, column))
    }

    /// Calls `frame(func, loc)` for each frame, innermost first, that
    /// location `loc` of function `func` stands for: one, or one per inlined
    /// call.
    pub fn expand_frames(&self, func: u32, loc: SourceLoc, frame: &mut impl FnMut(u32, SourceLoc)) {
        let entry = loc.inlined_index().map(|i| i * 3);
        match entry.and_then(|at| self.inlined.get(at..at + 3)) {
            Some(&[of, at, call]) => {
                self.expand_frames(of, SourceLoc::from_bits(at), frame);
                self.expand_frames(func, SourceLoc::from_bits(call), frame);
            }
            _ => frame(func, loc),
        }
    }
}
