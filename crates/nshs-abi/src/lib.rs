//! The stable C ABI between nshs and native extensions (static or
//! dynamically linked, design doc 6.8).
//!
//! An extension exposes an [`EntryFn`] (statically via a Rust function pointer
//! passed to `Vm::register_extension`, or dynamically via a `cdylib` exporting
//! [`ENTRY_SYMBOL`] loaded with `Vm::load_native`). The VM calls it once with
//! its function table ([`NshsHostApi`]) and receives the extension's
//! description ([`NshsExtensionDesc`]), which may bundle zero or more Rust host
//! modules ([`NshsModuleDesc`]) and zero or more embedded TypeScript wrapper
//! modules ([`NshsTsModuleDesc`]).
//!
//! Everything that crosses the boundary is `#[repr(C)]`, starts with its
//! `size` (so that fields can be appended later) and uses only C types.
//! Values are raw 64-bit VM values ([`NshsRaw`]); the extension never reads VM
//! memory itself, only through the function table. Memory is freed by the
//! side that allocated it.

#![no_std]

use core::ffi::c_void;

/// Version of this ABI; the VM refuses extensions built for another version.
pub const ABI_VERSION: u32 = 1;

/// The symbol a dynamically linked extension exports.
pub const ENTRY_SYMBOL: &str = "nshs_native_module_v1";

/// The extension's entry point: returns its description, which must stay
/// valid as long as the process runs.
pub type EntryFn = unsafe extern "C" fn(api: *const NshsHostApi) -> *const NshsExtensionDesc;

/// A raw VM value: a number, a boolean, or an opaque reference.
pub type NshsRaw = u64;

/// `undefined` as a reference value.
pub const NSHS_UNDEFINED: NshsRaw = 0;

/// `null` as a reference value.
pub const NSHS_NULL: NshsRaw = 8;

/// UTF-8 text borrowed for the duration of a call (or longer, as stated).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct NshsStr {
    pub ptr: *const u8,
    pub len: usize,
}

impl NshsStr {
    pub const EMPTY: NshsStr = NshsStr {
        ptr: core::ptr::null(),
        len: 0,
    };

    pub fn new(s: &str) -> Self {
        Self {
            ptr: s.as_ptr(),
            len: s.len(),
        }
    }

    /// # Safety
    ///
    /// `self` must describe valid UTF-8 that outlives `'a`.
    pub unsafe fn as_str<'a>(self) -> &'a str {
        if self.len == 0 {
            return "";
        }
        // SAFETY: guaranteed by the caller.
        unsafe { core::str::from_utf8_unchecked(core::slice::from_raw_parts(self.ptr, self.len)) }
    }
}

/// The VM's side of one host function call (opaque to extensions).
#[repr(C)]
pub struct NshsCx {
    _private: [u8; 0],
}

/// Status of a native function call.
pub const NSHS_OK: i32 = 0;
/// The call failed; the error is in the [`NshsError`].
pub const NSHS_ERROR: i32 = 1;

/// Poll result of [`NshsAsyncTask::poll`]: task is not ready yet.
pub const NSHS_POLL_PENDING: i32 = 0;
/// Poll result of [`NshsAsyncTask::poll`]: task finished; call `finish`.
pub const NSHS_POLL_READY: i32 = 1;

/// Kinds of errors returned by native functions.
pub mod error_kind {
    pub const ERROR: u32 = 0;
    pub const TYPE_ERROR: u32 = 1;
    pub const RANGE_ERROR: u32 = 2;
    /// Ends the program (`process.exit`); the message is the exit code in
    /// decimal. TypeScript code cannot catch it.
    pub const EXIT: u32 = 3;
}

/// Bit flags on [`NshsFnDesc::flags`].
pub mod fn_flags {
    /// Function is asynchronous: TypeScript sees `Promise<R>` and the VM
    /// appends `(fulfill, reject)` callbacks to the call arguments; the
    /// function starts an async task via [`super::NshsHostApi::start_async`].
    pub const ASYNC: u32 = 1 << 0;
}

/// Bit flags on [`NshsModuleDesc::flags`].
pub mod module_flags {
    /// Module is private to the extension that defines it: only embedded
    /// TypeScript modules belonging to the same [`super::NshsExtensionDesc`]
    /// may `import` it, and it is omitted from public host declarations.
    pub const PRIVATE: u32 = 1 << 0;
}

/// An error returned by a native function, or by a TypeScript function it
/// called. `message` was allocated by the side that filled it in, which
/// also provides `free`.
#[repr(C)]
pub struct NshsError {
    pub kind: u32,
    pub message: NshsStr,
    pub free: Option<unsafe extern "C" fn(message: NshsStr)>,
}

/// An opaque VM waker passed into [`NshsAsyncTask::poll`].
///
/// The waker passed to `poll` is borrowed for the duration of `poll`; calling
/// `clone_fn` returns an owned [`NshsWaker`] that may be sent across threads
/// and must eventually be consumed by `wake_fn` or `drop_fn`.
#[repr(C)]
pub struct NshsWaker {
    pub data: *mut c_void,
    pub clone_fn: unsafe extern "C" fn(data: *mut c_void) -> NshsWaker,
    pub wake_fn: unsafe extern "C" fn(data: *mut c_void),
    pub wake_by_ref_fn: unsafe extern "C" fn(data: *mut c_void),
    pub drop_fn: unsafe extern "C" fn(data: *mut c_void),
}

/// An async host task started by an `async #[ts_fn]`.
#[repr(C)]
pub struct NshsAsyncTask {
    pub state: *mut c_void,
    /// Polls the task once. Returns [`NSHS_POLL_PENDING`] or
    /// [`NSHS_POLL_READY`]. Must not touch the VM heap or unwind.
    pub poll: unsafe extern "C" fn(state: *mut c_void, waker: *const NshsWaker) -> i32,
    /// Converts the finished result into a VM value (or [`NshsError`]) on the
    /// VM thread and frees `state`. Returns [`NSHS_OK`] or [`NSHS_ERROR`].
    /// Must not unwind.
    pub finish: unsafe extern "C" fn(
        state: *mut c_void,
        api: *const NshsHostApi,
        cx: *mut NshsCx,
        ret: *mut NshsRaw,
        error: *mut NshsError,
    ) -> i32,
    /// Frees `state` if the task is dropped before `finish` runs (e.g. when
    /// the VM is dropped while tasks are still pending).
    pub drop_fn: unsafe extern "C" fn(state: *mut c_void),
}

/// The functions the VM provides to native extensions.
#[repr(C)]
pub struct NshsHostApi {
    pub size: u32,
    pub abi_version: u32,
    /// The text of a string value (valid during the call).
    pub str_get: unsafe extern "C" fn(cx: *mut NshsCx, s: NshsRaw) -> NshsStr,
    /// A new string value with a copy of `text`.
    pub str_new: unsafe extern "C" fn(cx: *mut NshsCx, text: NshsStr) -> NshsRaw,
    pub array_len: unsafe extern "C" fn(cx: *mut NshsCx, array: NshsRaw) -> u32,
    pub array_get: unsafe extern "C" fn(cx: *mut NshsCx, array: NshsRaw, index: u32) -> NshsRaw,
    /// A new array of `len` zero elements of `elem_size` bytes (1, 4 or 8;
    /// `is_ref` for references; `prim` is the primitive kind as for
    /// `box_prim`, or 255 for references). When `is_ref != 0`, the VM uses its
    /// own reference slot size (8 bytes).
    pub array_new: unsafe extern "C" fn(
        cx: *mut NshsCx,
        elem_size: u32,
        is_ref: u32,
        prim: u32,
        len: u32,
    ) -> NshsRaw,
    pub array_set: unsafe extern "C" fn(cx: *mut NshsCx, array: NshsRaw, index: u32, v: NshsRaw),
    /// The array's elements, stored contiguously (valid during the call).
    pub array_data: unsafe extern "C" fn(cx: *mut NshsCx, array: NshsRaw) -> *mut u8,
    /// Boxes a primitive (kind in the order f64, f32, i32, i64, u8,
    /// boolean) for a union such as `number | null`.
    pub box_prim: unsafe extern "C" fn(cx: *mut NshsCx, kind: u32, v: NshsRaw) -> NshsRaw,
    /// The value of a boxed primitive.
    pub unbox_prim: unsafe extern "C" fn(cx: *mut NshsCx, v: NshsRaw) -> NshsRaw,
    /// Calls a TypeScript function value with `n` arguments; on failure
    /// fills `error` (to be freed with its `free`).
    pub call: unsafe extern "C" fn(
        cx: *mut NshsCx,
        func: NshsRaw,
        args: *const NshsRaw,
        n: u32,
        ret: *mut NshsRaw,
        error: *mut NshsError,
    ) -> i32,
    /// Schedules an async host task whose completion settles `(fulfill,
    /// reject)`. Returns [`NSHS_OK`] on success or [`NSHS_ERROR`] if async is
    /// not set up (in which case `task.drop_fn` is called by the VM).
    pub start_async: unsafe extern "C" fn(
        cx: *mut NshsCx,
        task: NshsAsyncTask,
        fulfill: NshsRaw,
        reject: NshsRaw,
    ) -> i32,
    /// Retrieves per-VM extension state previously stored under `key` (null if
    /// absent).
    pub vm_data_get: unsafe extern "C" fn(cx: *mut NshsCx, key: NshsStr) -> *mut c_void,
    /// Stores per-VM extension state under `key`, replacing (and dropping via
    /// its `drop_fn`) any previous value.
    pub vm_data_set: unsafe extern "C" fn(
        cx: *mut NshsCx,
        key: NshsStr,
        ptr: *mut c_void,
        drop_fn: Option<unsafe extern "C" fn(*mut c_void)>,
    ),
    /// Number of VM CLI/script arguments (`Vm::set_args`).
    pub vm_args_len: unsafe extern "C" fn(cx: *mut NshsCx) -> u32,
    /// Argument `index` of the VM's argument list (valid during the call).
    pub vm_args_get: unsafe extern "C" fn(cx: *mut NshsCx, index: u32) -> NshsStr,
    /// Runs `work(data)` on the VM's managed blocking thread pool.
    pub spawn_blocking:
        unsafe extern "C" fn(work: unsafe extern "C" fn(data: *mut c_void), data: *mut c_void),
    /// Invokes `on_done(data)` after `ms` milliseconds on the VM's timer.
    pub sleep_ms: unsafe extern "C" fn(
        ms: u64,
        on_done: unsafe extern "C" fn(data: *mut c_void),
        data: *mut c_void,
    ),
    /// Allocates a GC-managed host object owning `ptr`, calling `drop_fn(ptr)`
    /// when the object is collected or the VM is dropped.
    pub host_obj_new: unsafe extern "C" fn(
        cx: *mut NshsCx,
        ptr: *mut c_void,
        drop_fn: unsafe extern "C" fn(*mut c_void),
    ) -> NshsRaw,
    /// Returns the opaque Rust pointer owned by a host object created via
    /// [`NshsHostApi::host_obj_new`].
    pub host_obj_ptr: unsafe extern "C" fn(cx: *mut NshsCx, obj: NshsRaw) -> *mut c_void,
}

/// A function exported by a native host module.
#[repr(C)]
pub struct NshsFnDesc {
    pub size: u32,
    /// Bitmask of [`fn_flags`].
    pub flags: u32,
    pub name: NshsStr,
    /// Parameter and result types in TypeScript declaration syntax
    /// (`number`, `string[]`, `i32 | null`, ...).
    pub params: *const NshsStr,
    pub n_params: u32,
    /// Return type (for async functions, the awaited inner type `R` of
    /// `Promise<R>`).
    pub ret: NshsStr,
    /// Parameter names (`n_params` of them) and documentation, for
    /// declarations; may be empty.
    pub param_names: *const NshsStr,
    pub doc: NshsStr,
    /// Passed back to `call`.
    pub data: *mut c_void,
    /// Runs the function: reads `n_params` arguments (plus `fulfill`, `reject`
    /// when `flags & fn_flags::ASYNC != 0`), writes the result to `ret` and
    /// returns [`NSHS_OK`], or fills `error` and returns [`NSHS_ERROR`].
    /// Must not unwind.
    pub call: unsafe extern "C" fn(
        data: *mut c_void,
        api: *const NshsHostApi,
        cx: *mut NshsCx,
        args: *const NshsRaw,
        ret: *mut NshsRaw,
        error: *mut NshsError,
    ) -> i32,
}

/// A host class exported by a native host module.
#[repr(C)]
pub struct NshsClassDesc {
    pub size: u32,
    /// Class name in TypeScript, e.g. `Account`.
    pub name: NshsStr,
    /// Optional constructor (`null` if TypeScript cannot call `new Name(...)`).
    pub ctor: *const NshsFnDesc,
    /// Instance methods (`n_methods` entries); each method's `call` receives
    /// `this` as `args[0]` followed by its `n_params` arguments.
    pub methods: *const NshsFnDesc,
    pub n_methods: u32,
}

/// A native host module's description (one `host:*` / `native:*` namespace).
#[repr(C)]
pub struct NshsModuleDesc {
    pub size: u32,
    /// Bitmask of [`module_flags`].
    pub flags: u32,
    /// The module name used in `import`, e.g. `native:path` or `host:math`.
    pub name: NshsStr,
    pub funcs: *const NshsFnDesc,
    pub n_funcs: u32,
    pub classes: *const NshsClassDesc,
    pub n_classes: u32,
}

/// A virtual TypeScript module bundled with an extension.
#[repr(C)]
pub struct NshsTsModuleDesc {
    pub size: u32,
    /// The module name used in `import`, e.g. `ext:image` or `fs`.
    pub name: NshsStr,
    /// The UTF-8 TypeScript source code.
    pub source: NshsStr,
}

/// Top-level descriptor returned by an extension's [`EntryFn`].
///
/// An extension can bundle any number of Rust host modules and virtual
/// TypeScript wrapper modules, and declare required module names validated
/// before running scripts.
#[repr(C)]
pub struct NshsExtensionDesc {
    pub size: u32,
    pub abi_version: u32,
    /// Extension name (returned by `Vm::register_extension` /
    /// `Vm::load_native`).
    pub name: NshsStr,
    pub modules: *const NshsModuleDesc,
    pub n_modules: u32,
    pub ts_modules: *const NshsTsModuleDesc,
    pub n_ts_modules: u32,
    /// Required host or virtual TS module names (e.g. `"buffer"`).
    pub requires: *const NshsStr,
    pub n_requires: u32,
}
