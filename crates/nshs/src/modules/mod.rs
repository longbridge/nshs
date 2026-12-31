//! The standard library's modules with a system part: each an extension
//! (`vm.register_extension(nshs::modules::path::entry)`) behind a feature
//! (`std-path`, ...; `std-all`).

#[cfg(feature = "std-crypto")]
pub mod crypto;
#[cfg(feature = "std-fs")]
pub mod fs;
#[cfg(feature = "std-net")]
pub mod net;
#[cfg(feature = "std-os")]
pub mod os;
#[cfg(feature = "std-path")]
pub mod path;
#[cfg(feature = "std-process")]
pub mod process;
#[cfg(feature = "std-zlib")]
pub mod zlib;
