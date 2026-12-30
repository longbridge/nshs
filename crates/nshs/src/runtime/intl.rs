//! The languages of the embedding program: what `Intl`, `toLocaleString`
//! and `localeCompare` (`prelude/intl.ts`) ask it.

use crate::runtime::{Heap, RuntimeError};

/// Writes numbers, dates, lists and relative times, and compares strings,
/// in the languages of people: what TypeScript's `Intl` is made on. Without
/// one, numbers and dates are written as `en-US` does.
pub trait Intl {
    /// Answers `op` for a formatter made of `spec`, given `value`. A
    /// formatter is described anew at each call, so that nothing is kept
    /// for it: a host keeps those it made lately.
    ///
    /// `spec` is the JSON `{"locales": [tag...], "options": {...}}`, both
    /// left out when the code gives none. `op` is one of
    ///
    /// - `{class}.resolvedOptions` (`NumberFormat`, `DateTimeFormat`,
    ///   `ListFormat`, `RelativeTimeFormat`, `Collator`): the options used, as
    ///   `resolvedOptions()` gives them, as JSON;
    /// - `{class}.format` and `{class}.formatToParts`: `value` as text, or its
    ///   parts as JSON (`[{"type", "value"}]`). `value` is, for a number, `n`
    ///   and the number or `s` and its decimal digits; for a date, its time;
    ///   for a list, a JSON array of strings; for a relative time, the number
    ///   (and `op` ends with `:` and the unit). The `format` of a date ends
    ///   with `:` and the fields written when the options name none: `date`,
    ///   `time` or `any` (both) as `toLocaleDateString`, ... do, or `any-date`
    ///   as `DateTimeFormat`;
    /// - `Collator.compare`: -1, 0 or 1, of the two strings of the JSON array
    ///   `value`;
    /// - `supportedLocalesOf` and `getCanonicalLocales`: a JSON array;
    /// - `supportedValuesOf`, with the key as `spec`: a JSON array.
    ///
    /// An error is thrown as the class its kind names (`RangeError`,
    /// `TypeError`).
    fn call(&mut self, op: &str, spec: &str, value: &str) -> Result<String, RuntimeError>;
}

impl Heap {
    /// Has TypeScript code write and compare as `intl` does.
    pub fn set_intl(&mut self, intl: Box<dyn Intl>) {
        self.intl = Some(intl);
    }

    /// The `native:intl` primitive: with an empty `op`, whether the host
    /// provides languages (`""`: it does not).
    pub(crate) fn intl(
        &mut self,
        op: &str,
        spec: &str,
        value: &str,
    ) -> Result<String, RuntimeError> {
        match &mut self.intl {
            Some(_) if op.is_empty() => Ok("yes".into()),
            Some(intl) => intl.call(op, spec, value),
            None if op.is_empty() => Ok(String::new()),
            None => Err(RuntimeError::range(
                "Intl: the embedding program provides no languages",
            )),
        }
    }
}
