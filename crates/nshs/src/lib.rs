//! nshs: a TypeScript compiler and virtual machine to embed.
//!
//! A host makes a [`Vm`], registers the functions and classes programs may
//! use ([`HostModule`], [`ts_module`]) and loads programs into it. The
//! standard library's modules with system access are in [`modules`], each
//! behind a feature (`std-fs`, `std-net`, ...).
//!
//! Extensions that are built apart from the VM, statically or as a `cdylib`,
//! use [`native`] only: the features off, this crate is that.
//!
//! The compiler and the machine are the hidden modules: `syntax` parses (with
//! oxc), `types` checks and makes `hir`, `mir` lowers and optimizes it,
//! `bytecode` and `jit` make code of it, `interp` runs it on `runtime`, `gc`
//! and `mem`; `driver` puts the stages together and `vm` is the API.

// (The macros name the crate `::nshs`.)
extern crate self as nshs;

/// Where this crate's sources are, for the tests of the crates on it (which
/// run the programs of `tests/run` as they compile them).
#[doc(hidden)]
pub const SOURCE_DIR: &str = env!("CARGO_MANIFEST_DIR");

pub mod abi;
pub mod modules;
pub mod native;

#[cfg(feature = "vm")]
#[doc(hidden)]
pub mod bytecode;
#[cfg(feature = "vm")]
#[doc(hidden)]
pub mod diagnostics;
#[cfg(feature = "vm")]
#[doc(hidden)]
pub mod driver;
#[cfg(feature = "vm")]
#[doc(hidden)]
pub mod gc;
#[cfg(feature = "vm")]
#[doc(hidden)]
pub mod hir;
#[cfg(feature = "vm")]
#[doc(hidden)]
pub mod interp;
#[cfg(feature = "jit")]
#[doc(hidden)]
pub mod jit;
#[cfg(feature = "js")]
#[doc(hidden)]
pub mod js;
#[cfg(feature = "vm")]
#[doc(hidden)]
pub mod mem;
#[cfg(feature = "vm")]
#[doc(hidden)]
pub mod mir;
#[cfg(feature = "vm")]
#[doc(hidden)]
pub mod regex;
#[cfg(feature = "vm")]
#[doc(hidden)]
pub mod runtime;
#[cfg(feature = "vm")]
pub mod syntax;
#[cfg(feature = "vm")]
#[doc(hidden)]
pub mod types;
#[cfg(feature = "vm")]
mod vm;

#[cfg(feature = "vm")]
pub use vm::*;
