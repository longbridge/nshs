//! nshs: an embeddable TypeScript virtual machine.
//!
//! ```
//! use nshs::{Type, Vm};
//!
//! let mut vm = Vm::new();
//! vm.register_fn("log", &[Type::Str], Type::Void, |cx, args| {
//!     println!("{}", cx.str(args[0]));
//!     Ok(0)
//! })
//! .unwrap();
//! vm.load(
//!     "main.ts",
//!     "export function add(a: number, b: number): number { return a + b; }",
//! )
//! .unwrap();
//! let add = vm.get_func::<(i32, i32), i32>("add").unwrap();
//! assert_eq!(add.call(&mut vm, (1, 2)).unwrap(), 3);
//! ```

extern crate self as nshs;

mod asyncs;
mod binary;
mod bindgen;
mod cache;
mod callback;
mod class;
mod declarations;
mod error;
mod host;
mod jit;
#[cfg(feature = "js")]
mod js;
mod load;
mod native;
mod register;
mod send_vm;
mod std_core;
mod value;

use std::{collections::HashMap, marker::PhantomData};

pub use asyncs::IntoAsyncHostFn;
pub use binary::{CompiledModule, ExportSig};
pub use bindgen::generate_rust_bindings;
pub use cache::map_file;
pub use callback::{GcRef, Root, RootOf, TsFunc};
pub use class::{CtorResult, HostClass, HostRef, IntoHostCtor, IntoHostMethod};
pub use error::{Error, Result};
pub use host::{HostError, HostModule, HostResult, IntoHostFn};
pub use jit::jit_available;
#[cfg(feature = "js")]
pub use js::{JsModule, JsOptions, JsProgram, Jsx, JS_RUNTIME};
pub use nshs_macros::{ts_class, ts_constructor, ts_fn, ts_module, TsValue};
/// The nshs AST and parsing, for [`Project::transforms`]
/// ([`syntax::SyntaxTransform`]).
pub use send_vm::SendVm;
pub use value::{__derive, AnyValue, Args, Ret, TsValue};

pub use crate::{
    diagnostics::{Diagnostic, Diagnostics, FileId, Severity, SourceMap, Span},
    driver::{
        FileModules, Input, Inputs, Linking, Project, Resolve, Resolver, Transforms, Versions,
    },
    hir::Ty as Type,
    interp::{
        ExecMode, HeapTypeStats, HostCx, HostData, HostFn, Options as VmConfig, ValueRef, ValueView,
    },
    mir::table::Bytes,
    runtime::{Clock, ErrorKind, GcConfig, GcStats, Intl, Raw, RuntimeError},
};
use crate::{driver::ExportInfo, hir::HostSig, interp::Machine};

/// A virtual machine running one TypeScript module.
pub struct Vm {
    sources: SourceMap,
    host_sigs: Vec<HostSig>,
    host_fns: Vec<HostFn>,
    /// Host data set before a module is loaded.
    data: HostData,
    /// Names of the registered host modules.
    modules: Vec<String>,
    /// Number of built-in host signatures (timers + built-in `std_core`)
    /// omitted from user-facing `host_declarations()`.
    builtin_host_count: usize,
    /// `(extension_name, required_module_name)` pairs validated before load.
    ext_requires: Vec<(String, String)>,
    /// Parameter names and documentation of each host function.
    host_docs: Vec<(Vec<String>, Option<String>)>,
    interrupt: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// The host's check of running code, until a module is loaded.
    watch: Option<Box<dyn FnMut() -> Option<String>>>,
    /// The host's clock, until the machine takes it.
    clock: Option<Box<dyn Clock>>,
    /// The host's languages, until the machine takes them.
    intl: Option<Box<dyn Intl>>,
    machine: Option<Machine>,
    /// Identifies the loaded module (unique in the process), so that a
    /// [`TypedFunc`] is only called on the module it was looked up in.
    module_id: u64,
    exports: HashMap<String, ExportInfo>,
    warnings: Diagnostics,
    config: VmConfig,
    on_compiled: Option<OnCompiled>,
    timings: LoadTimings,
    /// Module settings of the project the scripts belong to.
    project: Project,
}

/// See [`Vm::on_compiled`].
pub(crate) type OnCompiled = std::sync::Arc<dyn Fn() + Send + Sync>;

/// Stops a VM's execution from any thread ([`Vm::interrupt_handle`]).
#[derive(Debug, Clone)]
pub struct InterruptHandle(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl InterruptHandle {
    /// Requests the running TypeScript code to stop.
    pub fn interrupt(&self) {
        self.0.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// The result of [`Vm::check`].
#[derive(Debug, Clone)]
pub struct CheckResult {
    /// Errors, warnings and performance notes (P1 notes have severity
    /// `Info`).
    pub diagnostics: Diagnostics,
    /// A per-function summary of the performance diagnostics.
    pub perf_report: String,
}

/// Durations of the phases of [`Vm::load`] (and [`Vm::load_bytes`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LoadTimings {
    /// Parsing, type checking and lowering to bytecode and MIR (zero for a
    /// precompiled module).
    pub compile: std::time::Duration,
    /// Decoding a `.nshsc` binary ([`Vm::load_bytes`]).
    pub decode: std::time::Duration,
    /// Generating native code.
    pub jit: std::time::Duration,
    /// Running the module's top-level code.
    pub init: std::time::Duration,
}

/// What calling a host function every VM has does (see
/// [`crate::driver::builtin_hosts`]).
fn builtin_host_fn(sig: &HostSig) -> HostFn {
    match sig.name.as_str() {
        "__timerStart" => Box::new(asyncs::timer_start),
        "__timerCancel" => Box::new(asyncs::timer_cancel),
        name => unreachable!("no built-in host function `{name}`"),
    }
}

impl Default for Vm {
    fn default() -> Self {
        Self::new()
    }
}

impl Vm {
    pub fn new() -> Self {
        Self::with_config(VmConfig::default())
    }

    pub fn with_config(config: VmConfig) -> Self {
        let host_sigs = crate::driver::builtin_hosts();
        let host_fns = host_sigs.iter().map(builtin_host_fn).collect();
        let host_docs = vec![(Vec::new(), None); host_sigs.len()];
        let mut data = HostData::default();
        data.insert(
            std::any::TypeId::of::<native::NativeData>(),
            Box::new(native::NativeData::default()),
        );
        data.insert(
            std::any::TypeId::of::<native::VmArgs>(),
            Box::new(native::VmArgs::default()),
        );
        let mut vm = Self {
            sources: SourceMap::new(),
            host_sigs,
            host_fns,
            data,
            modules: Vec::new(),
            builtin_host_count: 0,
            ext_requires: Vec::new(),
            host_docs,
            interrupt: Default::default(),
            watch: None,
            clock: None,
            on_compiled: None,
            intl: None,
            machine: None,
            module_id: 0,
            exports: HashMap::new(),
            warnings: Diagnostics::new(),
            config,
            timings: LoadTimings::default(),
            project: Project::default(),
        };
        std_core::register(&mut vm);
        vm.builtin_host_count = vm.host_sigs.len();
        vm
    }

    /// Sets the module settings of the project the scripts belong to (a
    /// `tsconfig.json`'s `paths` and global declaration files), used by
    /// [`Vm::check`] and [`Vm::load`].
    pub fn set_project(&mut self, project: Project) {
        self.project = project;
    }

    /// Statistics of the garbage collector (all zero before a module is
    /// loaded).
    pub fn gc_stats(&self) -> GcStats {
        self.machine
            .as_ref()
            .map(|m| m.gc_stats())
            .unwrap_or_default()
    }

    /// Walks live heap objects and returns per-type object counts and byte
    /// footprints sorted by bytes descending (empty before a module is loaded).
    pub fn heap_dump(&self) -> Vec<HeapTypeStats> {
        self.machine
            .as_ref()
            .map(|m| m.heap_dump())
            .unwrap_or_default()
    }

    /// Forces a full stop-the-world major garbage collection (clearing dead
    /// weak references and ephemerons immediately).
    pub fn collect_gc(&mut self) {
        if let Some(m) = self.machine.as_mut() {
            m.collect_gc();
        }
    }

    /// Does some of what the program would have to stop for soon, a fraction
    /// of a millisecond of it: puts native code in place that was compiled
    /// meanwhile, and collects garbage. To be called while the program has
    /// nothing else to do, until it returns `false`.
    pub fn work_while_idle(&mut self) -> bool {
        self.machine.as_mut().is_some_and(|m| m.work_while_idle())
    }

    /// From now on functions are compiled after `calls` more calls, instead
    /// of [`VmConfig::jit_tier_calls`]: a program that has started runs the
    /// same functions again and again, where starting it ran most of them
    /// a few times. `ready_calls`: the same instead of
    /// [`VmConfig::jit_ready_calls`], for functions without loops; those with
    /// loops use such code at once. (For compilation as calls need it:
    /// `jit_lazy`.)
    pub fn compile_after(&mut self, calls: u32, ready_calls: u32) {
        if let Some(m) = self.machine.as_mut() {
            m.compile_after(calls, ready_calls);
        }
    }

    /// Has `f` called, on another thread, when native code of the modules
    /// loaded from now on was compiled in the background: for
    /// [`Vm::work_while_idle`] to put it in place (else the program does,
    /// when it calls the function).
    pub fn on_compiled(&mut self, f: impl Fn() + Send + Sync + 'static) {
        self.on_compiled = Some(std::sync::Arc::new(f));
    }

    /// The program let go of a lot: [`Vm::work_while_idle`] collects it,
    /// however little memory it allocated since.
    pub fn collect_soon(&mut self) {
        if let Some(m) = self.machine.as_mut() {
            m.heap().collect_soon();
        }
    }

    /// Gives the memory that is free back to the system. Code that runs next
    /// is slower for a moment: call it when the program is idle, after
    /// [`Vm::collect_gc`].
    pub fn trim_memory(&mut self) {
        if let Some(m) = self.machine.as_mut() {
            m.trim();
        }
    }

    fn is_loaded(&self) -> bool {
        self.machine.is_some()
    }

    /// Type-checks `source` (named `name`) against the registered host API
    /// and the host functions declared in `declarations` (`(file name,
    /// text)` of `.d.ts` files), without compiling or running it. Errors in
    /// a declaration file are returned as [`Error::Compile`]; the script's
    /// own diagnostics, including performance notes, are in the result.
    pub fn check(
        &mut self,
        name: &str,
        source: &str,
        declarations: &[(&str, &str)],
    ) -> Result<CheckResult> {
        let mut hosts = self.host_sigs.clone();
        for (decl_name, text) in declarations {
            let file = self.sources.add(*decl_name, text.to_string());
            let (sigs, diags) = crate::driver::host_declarations(&self.sources, file);
            if diags.has_errors() {
                return Err(Error::compile(&self.sources, diags));
            }
            hosts.extend(sigs);
        }
        let file = self.sources.add(name, source.to_owned());
        let diagnostics =
            crate::driver::check_project(&mut self.sources, file, &hosts, &self.project);
        let perf_report = crate::driver::perf_report(&self.sources, file, &diagnostics);
        Ok(CheckResult {
            diagnostics,
            perf_report,
        })
    }

    /// The built-in prelude's TypeScript sources (`(logical name, text)`),
    /// for documentation tools (`nshs doc`).
    pub fn prelude_sources() -> Vec<(&'static str, &'static str)> {
        crate::driver::prelude_sources()
    }

    /// Renders diagnostics (with source excerpts) like the compiler does.
    pub fn render(&self, diagnostics: &Diagnostics) -> String {
        self.sources.render_all(diagnostics)
    }

    /// A handle that stops this VM's execution from any thread (requires
    /// `VmConfig::interruptible`). The running call returns an
    /// `Interrupted` error; later calls run normally.
    pub fn interrupt_handle(&self) -> InterruptHandle {
        InterruptHandle(self.interrupt.clone())
    }

    /// Has `watch` asked now and then while TypeScript code runs, on the
    /// VM's thread (requires `VmConfig::interruptible`): when it returns
    /// `Some(why)`, the running call ends with an `Interrupted` error `why`
    /// that the code cannot catch, and so does what is called later while it
    /// still does. For a time budget, or a stop flag of the host's.
    pub fn set_watch(&mut self, watch: impl FnMut() -> Option<String> + 'static) {
        let watch = Box::new(watch);
        match &mut self.machine {
            Some(m) => m.set_watch(watch),
            None => self.watch = Some(watch),
        }
    }

    /// Has TypeScript code read `clock` instead of the system's:
    /// `Date.now()`, `new Date()`, `performance.now()` (which counts from
    /// now, or from [`Vm::load`]) and the deadlines of timers
    /// ([`Vm::next_timer`]). A program driven by
    /// [`Vm::poll_pending`] still sleeps in real time.
    pub fn set_clock(&mut self, clock: impl Clock + 'static) {
        let clock = Box::new(clock);
        match &mut self.machine {
            Some(m) => m.heap().set_clock(clock),
            None => self.clock = Some(clock),
        }
    }

    /// Has TypeScript code write numbers, dates and lists for people and
    /// compare strings as `intl` does: `Intl`, `toLocaleString` and
    /// `localeCompare`. Without one, numbers and dates are written as
    /// `en-US` does.
    pub fn set_intl(&mut self, intl: impl Intl + 'static) {
        let intl = Box::new(intl);
        match &mut self.machine {
            Some(m) => m.heap().set_intl(intl),
            None => self.intl = Some(intl),
        }
    }

    /// Sets the remaining fuel (requires `VmConfig::fuel`).
    pub fn set_fuel(&mut self, fuel: u64) {
        match &mut self.machine {
            Some(m) => m.set_fuel(fuel),
            None => self.config.fuel = Some(fuel),
        }
    }

    /// The remaining fuel, if limited.
    pub fn fuel(&self) -> Option<u64> {
        match &self.machine {
            Some(m) => m.fuel(),
            None => self.config.fuel,
        }
    }

    /// Where the host's values are: with the machine once a module is loaded.
    fn host_data(&mut self) -> &mut HostData {
        match &mut self.machine {
            Some(m) => m.data_mut(),
            None => &mut self.data,
        }
    }

    /// Makes `value` available to host functions as `cx.data::<T>()`
    /// (replacing an earlier value of the same type).
    pub fn set_data<T: 'static>(&mut self, value: T) {
        self.host_data()
            .insert(std::any::TypeId::of::<T>(), Box::new(value));
    }

    /// The host's value of type `T`.
    pub fn data<T: 'static>(&mut self) -> Option<&mut T> {
        self.host_data()
            .get_mut(&std::any::TypeId::of::<T>())
            .and_then(|b| b.downcast_mut())
    }

    /// Sets the VM's CLI / script argument list (exposed to native extensions
    /// via `crate::native::HostCx::vm_args`, e.g. `process`'s
    /// `process.argv`).
    pub fn set_args(&mut self, args: Vec<String>) {
        self.set_data(native::VmArgs(args));
    }

    /// The VM's CLI / script argument list.
    pub fn args(&self) -> &[String] {
        let data = match &self.machine {
            Some(m) => m.data(),
            None => &self.data,
        };
        data.get(&std::any::TypeId::of::<native::VmArgs>())
            .and_then(|b| b.downcast_ref::<native::VmArgs>())
            .map(|a| a.0.as_slice())
            .unwrap_or(&[])
    }

    /// Where `console.log` / `console.info` / `console.debug` (`false`) and
    /// `console.error` / `console.warn` (`true`) write; by default standard
    /// output and standard error.
    pub fn set_console(&mut self, f: impl FnMut(bool, &str) + 'static) {
        self.set_data(crate::runtime::Console(Box::new(f)));
    }

    /// Runs the callbacks of settled promises (and those they queue) until
    /// none are left. [`Vm::load`] does this after the module's top-level
    /// code; call it after calling into TypeScript (e.g. an `async`
    /// function) or settling promises from the host.
    pub fn run_microtasks(&mut self) -> Result<()> {
        self.call_prelude("__runMicrotasks")
    }

    /// Runs the callbacks of settled promises (and those they queue) until
    /// none are left or one throws (the others then wait for the next
    /// call): [`Vm::run_microtasks`] without its check for unhandled
    /// rejections ([`Vm::unhandled_rejection`]).
    pub fn run_jobs(&mut self) -> Result<()> {
        self.call_prelude("__runJobs")
    }

    /// The next promise rejected while no handler was on it (and still
    /// none is), as the error it was rejected with; `None` when there is
    /// none. Each is given once.
    pub fn unhandled_rejection(&mut self) -> Option<Error> {
        let mut error = self.call_prelude("__throwUnhandled").err()?;
        if let Error::Runtime(e) = &mut error {
            // (One of the host's has no stack but that of throwing it here.)
            e.stack
                .retain(|frame| !frame.starts_with("__throwUnhandled"));
        }
        Some(error)
    }

    /// Calls the prelude's function `name` (none before a module is loaded).
    fn call_prelude(&mut self, name: &str) -> Result<()> {
        let Some(func) = self.exports.get(name).map(|e| e.func) else {
            return Ok(());
        };
        self.machine_mut()?.call(func, &[])?;
        Ok(())
    }

    /// Runs `f` with what host functions get, outside any call: to make
    /// values, call functions kept in [`Root`]s with them and read what
    /// they return ([`AnyValue`]). (Microtasks queued meanwhile run with
    /// [`Vm::run_microtasks`].)
    pub fn enter<R>(&mut self, f: impl FnOnce(&mut HostCx<'_>) -> R) -> Result<R> {
        Ok(self.machine_mut()?.enter(f))
    }

    /// How long the phases of the last [`Vm::load`] took.
    pub fn load_timings(&self) -> LoadTimings {
        self.timings
    }

    /// Names of the loaded module's natively compiled functions and of its
    /// interpreted functions.
    pub fn function_tiers(&self) -> (Vec<&str>, Vec<&str>) {
        self.machine
            .as_ref()
            .map(|m| m.function_tiers())
            .unwrap_or_default()
    }

    /// Number of functions of the loaded module that run as native code.
    pub fn native_functions(&self) -> usize {
        self.machine
            .as_ref()
            .map(|m| m.native_functions())
            .unwrap_or(0)
    }

    /// Warnings produced while compiling the loaded module.
    pub fn warnings(&self) -> &Diagnostics {
        &self.warnings
    }

    /// Frees the texts of the modules registered: for a VM that compiles
    /// nothing more (modules it imports would be empty).
    pub fn forget_sources(&mut self) {
        for file in 0..self.sources.len() as u32 {
            self.sources.replace(FileId(file), "");
        }
    }

    /// The source files known to the VM, for rendering diagnostics.
    pub fn sources(&self) -> &SourceMap {
        &self.sources
    }

    /// Looks up an exported function and checks its signature against the
    /// Rust types `A` (a tuple of arguments) and `R`.
    pub fn get_func<A: Args, R: Ret>(&self, name: &str) -> Result<TypedFunc<A, R>> {
        let info = self
            .exports
            .get(name)
            .ok_or_else(|| Error::NotFound(name.to_string()))?;
        let params = A::types();
        if params != info.params || R::ts_type() != info.ret {
            let show = |ts: &[Type]| ts.iter().map(|t| t.name()).collect::<Vec<_>>().join(", ");
            return Err(Error::Signature(format!(
                "`{name}` is `({}) => {}` in TypeScript, but `({}) => {}` was requested",
                show(&info.params),
                info.ret,
                show(&params),
                R::ts_type()
            )));
        }
        Ok(TypedFunc {
            func: info.func,
            module_id: self.module_id,
            _marker: PhantomData,
        })
    }

    pub(crate) fn machine_mut(&mut self) -> Result<&mut Machine> {
        self.machine
            .as_mut()
            .ok_or_else(|| Error::State("no module is loaded".into()))
    }
}

/// A handle to an exported TypeScript function with a checked signature.
pub struct TypedFunc<A, R> {
    func: u32,
    module_id: u64,
    _marker: PhantomData<fn(A) -> R>,
}

impl<A, R> Clone for TypedFunc<A, R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A, R> Copy for TypedFunc<A, R> {}

impl<A: Args, R: Ret> TypedFunc<A, R> {
    /// Calls the function in `vm`, which must be the VM (and module) it was
    /// looked up in (otherwise `Error::State`).
    pub fn call(&self, vm: &mut Vm, args: A) -> Result<R> {
        if vm.module_id != self.module_id {
            return Err(Error::State(
                "the function belongs to another VM or module".into(),
            ));
        }
        let machine = vm
            .machine
            .as_mut()
            .ok_or_else(|| Error::State("no module is loaded".into()))?;
        let raw = args.to_raws(machine.heap());
        let out = machine.call(self.func, &raw)?;
        Ok(R::from_raw(out))
    }
}

/// Element types of arrays that host functions can borrow as `&[T]` /
/// `&mut [T]` (with the macros): their array elements have `T`'s layout.
/// Rust integers other than `u8` cross as `number` and are not borrowable.
pub trait ArrayElem: TsValue + Copy + sealed::Sealed {}

mod sealed {
    pub trait Sealed {}
}

macro_rules! array_elem {
    ($($t:ty),*) => {
        $(
            impl sealed::Sealed for $t {}
            impl ArrayElem for $t {}
        )*
    };
}

array_elem!(u8, f64, bool);

#[doc(hidden)]
pub mod __private {
    //! Used by code generated by the macros.

    /// A `&str` argument of a host function (borrowed when the string is
    /// ASCII).
    ///
    /// # Safety
    ///
    /// `raw` must be a string argument of a running host function; the
    /// result must not outlive the call.
    pub unsafe fn str_arg<'a>(
        _: &mut crate::vm::HostCx<'_>,
        raw: crate::vm::Raw,
    ) -> std::borrow::Cow<'a, str> {
        // SAFETY: guaranteed by the caller.
        unsafe { crate::runtime::str_ref(raw) }
    }

    pub fn ty<T: crate::vm::TsValue>() -> crate::vm::Type {
        T::ts_type()
    }

    pub fn str_ty() -> crate::vm::Type {
        crate::vm::Type::Str
    }

    pub fn slice_ty<T: crate::vm::ArrayElem>() -> crate::vm::Type {
        crate::vm::Type::array(T::ts_type())
    }

    pub fn ret_ty<R: crate::vm::HostResult>() -> crate::vm::Type {
        R::ts_type()
    }

    pub fn arg<T: crate::vm::TsValue>(_: &mut crate::vm::HostCx<'_>, raw: crate::vm::Raw) -> T {
        T::from_raw(raw)
    }

    pub fn ret<R: crate::vm::HostResult>(
        cx: &mut crate::vm::HostCx<'_>,
        r: R,
    ) -> Result<crate::vm::Raw, crate::vm::RuntimeError> {
        r.into_result(cx.heap())
    }

    pub fn start_async<R: crate::vm::HostResult + 'static>(
        cx: &mut crate::vm::HostCx<'_>,
        future: impl std::future::Future<Output = R> + 'static,
        fulfill: crate::vm::Raw,
        reject: crate::vm::Raw,
    ) -> Result<crate::vm::Raw, crate::vm::RuntimeError> {
        crate::vm::asyncs::start(cx, future, fulfill, reject)
    }

    /// The elements of an array argument, borrowed immutably.
    ///
    /// # Safety
    ///
    /// `raw` must be an array argument of type `T[]` of a running host
    /// function; the result must not outlive the call.
    pub unsafe fn slice_arg_ref<'a, T: crate::vm::ArrayElem>(
        _: &mut crate::vm::HostCx<'_>,
        raw: crate::vm::Raw,
    ) -> &'a [T] {
        // SAFETY: guaranteed by the caller; arrays of `T` store their
        // elements contiguously with `T`'s size (`ArrayElem`), after the
        // buffer header.
        unsafe {
            let len = crate::runtime::array_len(raw) as usize;
            if len == 0 {
                return &[];
            }
            let buffer = *((raw as *const u8).add(8) as *const *const u8);
            std::slice::from_raw_parts(buffer.add(8) as *const T, len)
        }
    }

    /// The elements of an array argument, borrowed.
    ///
    /// # Safety
    ///
    /// `raw` must be an array argument of type `T[]` of a running host
    /// function; the result must not outlive the call, and no other
    /// reference to the elements may be in use.
    pub unsafe fn slice_arg<'a, T: crate::vm::ArrayElem>(
        _: &mut crate::vm::HostCx<'_>,
        raw: crate::vm::Raw,
    ) -> &'a mut [T] {
        // SAFETY: guaranteed by the caller; arrays of `T` store their
        // elements contiguously with `T`'s size (`ArrayElem`), after the
        // buffer header.
        unsafe {
            let len = crate::runtime::array_len(raw) as usize;
            if len == 0 {
                return &mut [];
            }
            let buffer = *((raw as *const u8).add(8) as *const *mut u8);
            std::slice::from_raw_parts_mut(buffer.add(8) as *mut T, len)
        }
    }
}

// `null` and `undefined` are part of the native module ABI.
const _: () = assert!(crate::abi::NSHS_NULL == crate::runtime::NULL);

const _: () = assert!(crate::abi::NSHS_UNDEFINED == crate::runtime::UNDEFINED);
