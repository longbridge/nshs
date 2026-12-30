//! SDK for nshs native extensions (static `rlib` or dynamic `cdylib`,
//! design doc 6.8). It depends only on the stable ABI ([`abi`]), not on the
//! VM (`default-features = false` leaves it out).
//!
//! An extension bundles zero or more Rust host modules (`#[ts_module]`) and
//! zero or more embedded TypeScript wrapper modules (`include_str!`), and can
//! be linked either statically (`Vm::register_extension(my_ext::entry)`) or
//! dynamically (`Vm::load_native("my_ext.dll")`).
//!
//! ```ignore
//! use nshs::native::{ts_module, Extension};
//!
//! #[ts_module(name = "host:text")]
//! mod text {
//!     #[ts_fn]
//!     pub fn shout(s: &str) -> String {
//!         s.to_uppercase()
//!     }
//! }
//!
//! pub fn extension() -> Extension {
//!     Extension::new("ext:text")
//!         .host_module(text::module())
//!         .ts_module("ext:text", include_str!("text.ts"))
//! }
//!
//! nshs::native::export_extension!(extension());
//! ```
//!
//! The API mirrors `nshs` (`HostModule`, `HostCx`, `TsValue`, `HostError`,
//! `TsFunc`, `async #[ts_fn]`); values are converted through the VM's function
//! table instead of touching VM memory.

mod class;
mod desc;
mod module;
mod task;
mod values;
mod work;

pub use nshs_macros::{native_module as ts_module, ts_class, ts_constructor, ts_fn};

pub use self::{
    class::{CtorResult, HostClass, HostRef, IntoHostCtor, IntoHostMethod},
    module::{Extension, HostModule},
    values::{Args, ArrayElem, HostCx, HostError, HostResult, Ret, TsFunc, TsValue},
    work::{sleep_ms, spawn_blocking},
};
use crate::abi::NshsRaw;
pub use crate::{abi, define_extension, export, export_extension};

/// A raw VM value.
pub type Raw = NshsRaw;

/// An optional wrapper executed around `Future::poll` for async host functions
/// (for example entering a Tokio runtime handle).
pub type PollGuard = fn(&mut dyn FnMut());

#[doc(hidden)]
#[path = "private.rs"]
pub mod __private;

/// Defines a statically linkable extension entry point `pub unsafe extern "C"
/// fn entry(...)` without exporting a `#[no_mangle]` C symbol (safe to
/// statically link alongside any number of other extensions).
///
/// Register on a VM with `vm.register_extension(my_crate::entry)?;`.
#[macro_export]
macro_rules! define_extension {
    ($ext:expr) => {
        /// Static extension entry point for `Vm::register_extension`.
        ///
        /// # Safety
        ///
        /// Called by the VM with its function table.
        pub unsafe extern "C" fn entry(
            api: *const $crate::abi::NshsHostApi,
        ) -> *const $crate::abi::NshsExtensionDesc {
            static DESC: ::std::sync::OnceLock<usize> = ::std::sync::OnceLock::new();
            // SAFETY: the VM passes its function table.
            unsafe { $crate::native::__private::export_extension_cached(&DESC, api, || $ext) }
        }
    };
}

/// Defines BOTH the static entry point `pub unsafe extern "C" fn entry(...)`
/// (`Vm::register_extension`) AND the `#[no_mangle]` `cdylib` symbol
/// `nshs_native_module_v1` (`Vm::load_native`).
#[macro_export]
macro_rules! export_extension {
    ($ext:expr) => {
        $crate::define_extension!($ext);

        /// Dynamic extension entry point for `Vm::load_native`.
        ///
        /// # Safety
        ///
        /// Called by the VM with its function table.
        #[no_mangle]
        pub unsafe extern "C" fn nshs_native_module_v1(
            api: *const $crate::abi::NshsHostApi,
        ) -> *const $crate::abi::NshsExtensionDesc {
            // SAFETY: delegates to the same cached entry point.
            unsafe { entry(api) }
        }
    };
}

/// Shorthand for exporting a single public [`HostModule`] as both a static and
/// dynamic extension: `nshs::native::export!(text::module());`.
#[macro_export]
macro_rules! export {
    ($module:expr) => {
        $crate::export_extension!({
            let m: $crate::native::HostModule = $module;
            let name = m.name().to_string();
            $crate::native::Extension::new(name).public_host_module(m)
        });
    };
}
