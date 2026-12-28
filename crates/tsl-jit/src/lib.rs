//! Native code generation with Cranelift (design doc 5.3).
//!
//! Functions are compiled ahead of time or on their first call, in batches:
//! a function together with the not yet compiled functions it calls
//! directly, so that direct calls stay direct. Calls to interpreted
//! functions and dynamically dispatched calls go through runtime helpers,
//! which may compile the callee or run the interpreter. Strings, arrays,
//! objects and unions are handled inline or by runtime helpers provided by the
//! interpreter ([`HelperTable`]). Native functions use the platform calling
//! convention with the [`VmCtx`](tsl_runtime::native::VmCtx) pointer as their
//! first parameter; errors are reported through
//! [`VmCtx::pending`](tsl_runtime::native::VmCtx::pending) and every caller
//! returns as soon as it sees one. A trampoline per function adapts the
//! interpreter's raw-value calling convention.
//!
//! The thread that runs the program translates a function into Cranelift's
//! form and puts its machine code in place; what is between, nearly all the
//! work, happens on another thread ([`Config::background`]) while the
//! function goes on interpreted.

mod generate;
mod later;
mod memory;
mod translate;
mod worker;

use std::{collections::VecDeque, sync::Arc};

use cranelift_codegen::{
    ir::{types, AbiParam, Function, Signature},
    isa::{self, CallConv, TargetIsa},
    settings::{self, Configurable},
};
use cranelift_frontend::FunctionBuilderContext;
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{default_libcall_names, FuncId, Linkage, Module};
use generate::{generate, Body, Code, CodeInfo};
use later::Later;
use memory::CodeMemory;
use tsl_diagnostics::map::{HashMap, HashSet};
use tsl_mir::{self as mir, Inst, MTy, Packed};
use tsl_runtime::native::{
    Arg, Compiled, Compiler, Finished, Helper, HelperTable, NativeCode, NativeFn,
};
use worker::Worker;

/// Errors while generating native code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JitError(pub String);

impl std::fmt::Display for JitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for JitError {}

/// Runtime helpers called by generated code.
pub(crate) struct Helpers {
    pub pow: FuncId,
    pub fmod: FuncId,
    pub fmodf: FuncId,
    pub f64_to_i32: FuncId,
    pub f64_to_i64: FuncId,
    /// Indexed by [`Helper`].
    pub rt: Vec<FuncId>,
    /// Emit fuel checks (design doc 6.7).
    pub limits: bool,
    /// Allocate objects inline (off under `gc_stress`, which collects at
    /// every allocation).
    pub inline_alloc: bool,
    pub prog: Arc<Packed>,
}

extern "C" fn rt_pow(a: f64, b: f64) -> f64 {
    tsl_runtime::num::js_pow(a, b)
}
extern "C" fn rt_fmod(a: f64, b: f64) -> f64 {
    a % b
}
extern "C" fn rt_fmodf(a: f32, b: f32) -> f32 {
    a % b
}
extern "C" fn rt_f64_to_i32(x: f64) -> i32 {
    tsl_runtime::num::f64_to_i32(x)
}
extern "C" fn rt_f64_to_i64(x: f64) -> i64 {
    tsl_runtime::num::f64_to_i64(x)
}

/// The machine type of a MIR value type.
pub(crate) fn clif_ty(t: MTy) -> types::Type {
    match t {
        MTy::Bool => types::I8,
        MTy::I32 => types::I32,
        MTy::I64 | MTy::Str | MTy::Ref => types::I64,
        MTy::F32 => types::F32,
        MTy::F64 => types::F64,
    }
}

fn arg_ty(a: Arg) -> types::Type {
    match a {
        Arg::Ptr => types::I64,
        Arg::I32 => types::I32,
        Arg::F64 => types::F64,
    }
}

fn insts(f: &mir::Function) -> impl Iterator<Item = &Inst> {
    f.blocks.iter().flat_map(|b| &b.insts)
}

/// A code for the native signature `(ctx, params) -> ret` (the types as
/// produced by [`clif_ty`]); 0 when there are more than 8 parameters.
/// Indirect calls compare it with the callee's code before calling the
/// callee's code directly.
pub(crate) fn sig_code(params: &[types::Type], ret: Option<types::Type>) -> u32 {
    fn code(t: types::Type) -> u32 {
        match t {
            types::I8 => 1,
            types::I32 => 2,
            types::I64 => 3,
            types::F32 => 4,
            types::F64 => 5,
            _ => unreachable!("not a value type: {t}"),
        }
    }
    if params.len() > 8 {
        return 0;
    }
    let mut c = 1 << 31 | (params.len() as u32) << 27 | ret.map_or(0, code);
    for (i, &p) in params.iter().enumerate() {
        c |= code(p) << (3 + 3 * i);
    }
    c
}

/// The [`sig_code`] of `f`.
fn func_sig(f: &mir::Function) -> u32 {
    let params: Vec<types::Type> = f
        .params
        .iter()
        .map(|p| clif_ty(f.vars[p.0 as usize]))
        .collect();
    sig_code(&params, f.ret.map(clif_ty))
}

/// The calling convention between compiled TypeScript functions.
///
/// On Windows x86_64 we prefer `SystemV` over `WindowsFastcall` because it has
/// more argument registers, fewer callee-saved registers (no callee-saved XMM),
/// and no shadow space. On all other targets (Linux, macOS x86_64/ARM64, etc.)
/// we use the platform's native calling convention (e.g., `AppleAarch64` on
/// Apple Silicon, `SystemV` on Linux/macOS x86_64). Code called from Rust
/// (trampolines) and Rust helpers always use `platform`.
pub(crate) fn internal_call_conv(platform: CallConv) -> CallConv {
    if platform == CallConv::WindowsFastcall {
        CallConv::SystemV
    } else {
        platform
    }
}

/// The signature of a compiled function ([`internal_call_conv`]).
fn signature(platform: CallConv, f: &mir::Function) -> Signature {
    let mut sig = Signature::new(internal_call_conv(platform));
    sig.params.push(AbiParam::new(types::I64));
    for &p in &f.params {
        sig.params
            .push(AbiParam::new(clif_ty(f.vars[p.0 as usize])));
    }
    if let Some(r) = f.ret {
        sig.returns.push(AbiParam::new(clif_ty(r)));
    }
    sig
}

/// Which functions are compiled, by index and name.
pub type Select<'a> = &'a dyn Fn(u32, &str) -> bool;

/// How a program is compiled ([`compile`]).
pub struct Config<'a> {
    /// The functions compiled (all when `None`).
    pub select: Option<Select<'a>>,
    /// Whether a function is compiled when it is called often, instead of
    /// all of them now.
    pub lazy: bool,
    /// Whether to check interrupts and limits.
    pub limits: bool,
    /// Whether to allocate inline.
    pub inline_alloc: bool,
    /// Calls from interpreted code or the host before a function is
    /// compiled (`lazy`).
    pub tier_calls: u32,
    /// Rounds of a function's loops before the interpreter goes on in
    /// native code ([`NativeCode::entry_at`]).
    pub loop_rounds: u32,
    /// Whether functions that turn out to be used often are compiled on
    /// another thread, interpreted until they are ready (else at once).
    pub background: bool,
    /// Where the program's code comes from.
    pub places: &'a mir::Places,
}

/// Native code for the functions of `prog`, calling the runtime through
/// `rt`.
pub fn compile(
    prog: &Arc<Packed>,
    rt: &HelperTable,
    config: &Config<'_>,
) -> Result<NativeCode, JitError> {
    let setup = Setup::new(prog, rt, config);
    let n = prog.funcs.len();
    let (compiler, ready): (Box<dyn Compiler>, _) = if config.lazy {
        native_isa()?;
        (Box::new(Later::new(setup)), Vec::new())
    } else {
        let mut jit = Jit::new(setup)?;
        let all: Vec<u32> = (0..n as u32).collect();
        jit.compile_batch(&all)?;
        jit.finish_code();
        let ready = jit.done.drain(..).flat_map(|f| f.codes).collect();
        (Box::new(jit), ready)
    };
    Ok(NativeCode::new(
        n,
        compiler,
        ready,
        config.lazy,
        config.tier_calls,
        config.loop_rounds,
    ))
}

/// The code generator for this machine, to be given flags.
fn native_isa() -> Result<isa::Builder, JitError> {
    cranelift_native::builder().map_err(|e| JitError(format!("unsupported host: {e}")))
}

/// What a [`Jit`] is made of ([`Config`]).
struct Setup {
    prog: Arc<Packed>,
    rt: HelperTable,
    /// Where the functions are declared, for [`perf_map`] (when it is on).
    places: Option<mir::Places>,
    /// The functions that may be compiled (`None`: all).
    selected: Option<Vec<bool>>,
    limits: bool,
    inline_alloc: bool,
    background: bool,
    with_callees: bool,
}

impl Setup {
    fn new(prog: &Arc<Packed>, rt: &HelperTable, config: &Config<'_>) -> Self {
        let selected = config.select.map(|select| {
            (prog.funcs.unpack_all().zip(0..))
                .map(|(f, i)| select(i, &f.name))
                .collect()
        });
        Self {
            prog: prog.clone(),
            rt: rt.clone(),
            places: (std::env::var_os("TSL_PERF_MAP").is_some()).then(|| config.places.clone()),
            selected,
            limits: config.limits,
            inline_alloc: config.inline_alloc,
            background: config.background,
            with_callees: config.tier_calls == 0,
        }
    }
}

/// Functions are not entered at a loop when more instructions than this
/// follow (the top-level code of a large program is all its modules in one
/// function, whose loops are not worth compiling the rest for).
const LARGE_REST: usize = 5000;

/// The native functions generated code calls directly, by MIR function: the
/// compiled ones, those of the batch being compiled and those that will be
/// in place before it.
#[derive(Default)]
pub(crate) struct Callable(HashMap<u32, Native>);

/// A function of [`Callable`].
pub(crate) struct Native {
    pub id: FuncId,
    /// Its signature code ([`sig_code`]).
    pub sig: u32,
    /// Whether it is a leaf function that can never fail (set
    /// `VmCtx::pending`).
    pub no_fail: bool,
    /// Whether it (and everything it calls directly) can never allocate or
    /// trigger garbage collection.
    pub no_gc: bool,
}

impl Callable {
    pub fn get(&self, func: u32) -> Option<&Native> {
        self.0.get(&func)
    }

    pub fn no_gc(&self, func: u32) -> bool {
        self.get(func).is_some_and(|f| f.no_gc)
    }

    pub fn set_no_gc(&mut self, func: u32, no_gc: bool) {
        self.0.get_mut(&func).expect("declared").no_gc = no_gc;
    }
}

/// The machine code of functions, once it is made: what is done with it.
enum Work {
    /// The stubs to the runtime's helpers.
    Stubs,
    /// Functions to call, for the request to compile `func`.
    Functions {
        func: u32,
        functions: Vec<(u32, Symbols)>,
    },
    /// The rest of `func` from MIR block `block` on.
    Rest {
        func: u32,
        block: u32,
        symbols: Symbols,
    },
}

/// The module's names for a function and its trampoline.
#[derive(Clone, Copy)]
struct Symbols {
    direct: FuncId,
    trampoline: FuncId,
}

/// The functions of a [`Work`]: to be generated, or already in place.
#[derive(Default)]
struct Parts {
    bodies: Vec<Body>,
    infos: Vec<(FuncId, CodeInfo)>,
}

/// The code generator of one program.
pub struct Jit {
    /// Where the functions are declared, for [`perf_map`] (when it is on).
    places: Option<mir::Places>,
    module: Option<JITModule>,
    isa: Arc<dyn TargetIsa>,
    code: CodeMemory,
    /// Generates code while the program goes on, if it is to.
    worker: Option<Worker>,
    /// What the worker makes code for, in its order.
    waiting: VecDeque<Work>,
    /// What to tell of next ([`Compiler::finished`]).
    done: Vec<Finished>,
    call_conv: CallConv,
    helpers: Helpers,
    callable: Callable,
    /// The functions that may be compiled (`None`: all).
    selected: Option<Vec<bool>>,
    /// A batch also compiles the functions its roots call directly
    /// (transitively). Off with tiered compilation: callees are compiled
    /// when they become hot themselves.
    with_callees: bool,
    /// Something failed; nothing more is compiled.
    broken: bool,
}

impl Jit {
    /// Prepares code generation; compiles nothing yet.
    fn new(setup: Setup) -> Result<Self, JitError> {
        let mut flags = settings::builder();
        let set = |b: &mut settings::Builder, k: &str, v: &str| {
            b.set(k, v)
                .map_err(|e| JitError(format!("cranelift setting {k}: {e}")))
        };
        set(&mut flags, "opt_level", "speed")?;
        // (The verifier checks what this crate makes: for its tests.)
        let verify = if cfg!(debug_assertions) {
            "true"
        } else {
            "false"
        };
        set(&mut flags, "enable_verifier", verify)?;
        // Stack traces follow the frame pointer chain.
        set(&mut flags, "preserve_frame_pointers", "true")?;
        set(&mut flags, "use_colocated_libcalls", "false")?;
        set(&mut flags, "is_pic", "false")?;
        let isa = native_isa()?
            .finish(settings::Flags::new(flags))
            .map_err(|e| JitError(format!("cranelift: {e}")))?;
        let call_conv = isa.default_call_conv();
        let mut builder = JITBuilder::with_isa(isa.clone(), default_libcall_names());
        builder.symbol("tsl_pow", rt_pow as *const u8);
        builder.symbol("tsl_fmod", rt_fmod as *const u8);
        builder.symbol("tsl_fmodf", rt_fmodf as *const u8);
        builder.symbol("tsl_f64_to_i32", rt_f64_to_i32 as *const u8);
        builder.symbol("tsl_f64_to_i64", rt_f64_to_i64 as *const u8);
        for &h in Helper::ALL {
            builder.symbol(h.symbol(), setup.rt.get(h));
        }
        let code = CodeMemory::default();
        builder.memory_provider(code.provider());
        let mut module = JITModule::new(builder);

        let mut helper = |name: &str, params: &[types::Type], ret: types::Type| {
            let mut sig = Signature::new(call_conv);
            sig.params.extend(params.iter().map(|t| AbiParam::new(*t)));
            sig.returns.push(AbiParam::new(ret));
            module
                .declare_function(name, Linkage::Import, &sig)
                .map_err(|e| JitError(format!("declaring {name}: {e}")))
        };
        let mut helpers = Helpers {
            pow: helper("tsl_pow", &[types::F64, types::F64], types::F64)?,
            fmod: helper("tsl_fmod", &[types::F64, types::F64], types::F64)?,
            fmodf: helper("tsl_fmodf", &[types::F32, types::F32], types::F32)?,
            f64_to_i32: helper("tsl_f64_to_i32", &[types::F64], types::I32)?,
            f64_to_i64: helper("tsl_f64_to_i64", &[types::F64], types::I64)?,
            rt: Vec::new(),
            limits: setup.limits,
            inline_alloc: setup.inline_alloc,
            prog: setup.prog,
        };
        // Generated code calls each helper through a stub that records its
        // frame pointer in `VmCtx::exit_fp`, so that the runtime can find
        // the native frames (stack traces).
        let mut stubs = Vec::new();
        let mut fctx = FunctionBuilderContext::new();
        for &h in Helper::ALL {
            let mut sig = Signature::new(call_conv);
            sig.params
                .extend(h.params().iter().map(|a| AbiParam::new(arg_ty(*a))));
            if let Some(r) = h.ret() {
                sig.returns.push(AbiParam::new(arg_ty(r)));
            }
            let id = module
                .declare_function(h.symbol(), Linkage::Import, &sig)
                .map_err(|e| JitError(format!("declaring {}: {e}", h.symbol())))?;
            if !h.takes_ctx() {
                // No exit stub: it records the frame in the context.
                helpers.rt.push(id);
                continue;
            }
            let stub = module
                .declare_function(&format!("x_{}", h.symbol()), Linkage::Local, &sig)
                .map_err(|e| JitError(format!("declaring a stub: {e}")))?;
            let mut func = Function::new();
            func.signature = sig;
            translate::stubs::exit_stub(&mut module, &mut func, &mut fctx, id);
            stubs.push(Body {
                id: stub,
                func,
                name: format!("x_{}", h.symbol()),
            });
            helpers.rt.push(stub);
        }

        let mut jit = Self {
            places: setup.places,
            module: Some(module),
            isa,
            code,
            worker: setup.background.then(Worker::new),
            waiting: VecDeque::new(),
            done: Vec::new(),
            call_conv,
            helpers,
            callable: Callable::default(),
            selected: setup.selected,
            with_callees: setup.with_callees,
            broken: false,
        };
        let mut parts = Parts::default();
        for stub in stubs {
            jit.add(stub, &mut parts)?;
        }
        jit.start(Work::Stubs, parts)?;
        Ok(jit)
    }

    fn function(&self, func: u32) -> mir::Function {
        self.helpers.prog.funcs.unpack(func as usize)
    }

    /// Makes sure that all code can run, also after an error.
    fn finish_code(&self) {
        self.code.finish().expect("code can be made executable");
    }

    fn may_compile(&self, func: u32) -> bool {
        (self.selected.as_ref()).is_none_or(|s| s[func as usize])
    }

    fn module(&mut self) -> &mut JITModule {
        self.module.as_mut().expect("module")
    }

    /// Generates the code of `body` now, or leaves it to the worker.
    fn add(&mut self, body: Body, parts: &mut Parts) -> Result<(), JitError> {
        if self.worker.is_some() {
            parts.bodies.push(body);
            return Ok(());
        }
        let code = generate(&*self.isa, body)?;
        parts.infos.push(self.define(code)?);
        Ok(())
    }

    /// Finishes `work`, whose functions are `parts`, now or when the worker
    /// has made their code.
    fn start(&mut self, work: Work, parts: Parts) -> Result<(), JitError> {
        if let Some(worker) = &self.worker {
            worker.make(&self.isa, parts.bodies);
            self.waiting.push_back(work);
            return Ok(());
        }
        self.finish(work, parts.infos)
    }

    /// Puts `code` in place.
    fn define(&mut self, code: Code) -> Result<(FuncId, CodeInfo), JitError> {
        self.module()
            .define_function_bytes(code.id, code.align, &code.bytes, &code.relocs)
            .map_err(|e| JitError(format!("placing code: {e:?}")))?;
        Ok((code.id, code.info))
    }

    /// Makes the code of `work` ready to run, whose functions are in place.
    fn finish(&mut self, work: Work, infos: Vec<(FuncId, CodeInfo)>) -> Result<(), JitError> {
        self.module()
            .finalize_definitions()
            .map_err(|e| JitError(format!("finalizing: {e}")))?;
        let mut infos: HashMap<FuncId, CodeInfo> = infos.into_iter().collect();
        let finished = match work {
            Work::Stubs => return Ok(()),
            Work::Functions { func, functions } => {
                let codes = (functions.into_iter())
                    .map(|(f, symbols)| {
                        let sig = self.callable.get(f).expect("declared").sig;
                        self.compiled(f, sig, symbols, &mut infos, "")
                    })
                    .collect();
                Finished {
                    func,
                    block: None,
                    codes,
                }
            }
            Work::Rest {
                func,
                block,
                symbols,
            } => Finished {
                func,
                block: Some(block),
                codes: vec![self.compiled(func, 0, symbols, &mut infos, " (loop)")],
            },
        };
        self.done.push(finished);
        Ok(())
    }

    fn compiled(
        &mut self,
        func: u32,
        sig: u32,
        symbols: Symbols,
        infos: &mut HashMap<FuncId, CodeInfo>,
        what: &str,
    ) -> Compiled {
        let info = infos.remove(&symbols.direct).expect("its code");
        let entry = self.module().get_finalized_function(symbols.trampoline);
        let direct = self.module().get_finalized_function(symbols.direct);
        if let Some(places) = &self.places {
            let name = place_name(&self.function(func), places) + what;
            perf_map(direct, info.len, &name);
        }
        Compiled {
            func,
            // SAFETY: the trampoline was generated with the `NativeFn`
            // signature in the platform calling convention.
            entry: unsafe { std::mem::transmute::<*const u8, NativeFn>(entry) },
            direct,
            sig,
            code_len: info.len,
            stack_maps: info.stack_maps,
            src_locs: info.src_locs,
        }
    }

    /// Compiles `roots` and the not yet compiled functions they call
    /// directly (transitively).
    fn compile_batch(&mut self, roots: &[u32]) -> Result<(), JitError> {
        let mut in_batch = HashSet::default();
        let mut batch: Vec<(u32, mir::Function)> = Vec::new();
        let mut stack = roots.to_vec();
        while let Some(f) = stack.pop() {
            let compiled = self.callable.get(f).is_some();
            if compiled || !self.may_compile(f) || !in_batch.insert(f) {
                continue;
            }
            let func = self.function(f);
            let callees = insts(&func).filter(|_| self.with_callees);
            for inst in callees {
                match inst {
                    Inst::Call { func, .. } => stack.push(func.0),
                    Inst::CallIface { iface, method, .. } => {
                        let targets = self.helpers.prog.iface_targets(*iface, *method);
                        stack.extend(targets.iter().map(|[_, func]| *func));
                    }
                    _ => {}
                }
            }
            batch.push((f, func));
        }
        batch.sort_unstable_by_key(|b| b.0);
        // (The batch's functions call each other and the compiled ones
        // directly.)
        for (i, f) in &batch {
            let sig = signature(self.call_conv, f);
            let id = self
                .module()
                .declare_function(&format!("f{i}"), Linkage::Local, &sig)
                .map_err(|e| JitError(format!("declaring `{}`: {e}", f.name)))?;
            let native = Native {
                id,
                sig: func_sig(f),
                no_fail: !self.helpers.limits && translate::analysis::is_no_fail(f),
                no_gc: false,
            };
            self.callable.0.insert(*i, native);
        }
        if !self.helpers.limits {
            translate::analysis::compute_no_gc(&batch, &mut self.callable);
        }
        let mut parts = Parts::default();
        let mut functions = Vec::with_capacity(batch.len());
        for (i, f) in &batch {
            let direct = self.callable.get(*i).expect("declared").id;
            functions.push((*i, self.translate(*i, f, direct, &mut parts)?));
        }
        let func = roots.first().copied().unwrap_or(0);
        self.start(Work::Functions { func, functions }, parts)
    }

    /// Compiles `f`, the rest of function `func` from `block` on.
    fn compile_rest(&mut self, func: u32, block: u32, f: &mir::Function) -> Result<(), JitError> {
        let sig = signature(self.call_conv, f);
        let direct = self
            .module()
            .declare_anonymous_function(&sig)
            .map_err(|e| JitError(format!("declaring `{}`: {e}", f.name)))?;
        let mut parts = Parts::default();
        let symbols = self.translate(func, f, direct, &mut parts)?;
        let work = Work::Rest {
            func,
            block,
            symbols,
        };
        self.start(work, parts)
    }

    /// Translates `f` (function `index` or a part of it), declared as
    /// `direct`, and makes its trampoline.
    fn translate(
        &mut self,
        index: u32,
        f: &mir::Function,
        direct: FuncId,
        parts: &mut Parts,
    ) -> Result<Symbols, JitError> {
        if std::env::var_os("TSL_MIR_DUMP").is_some() {
            eprintln!("; MIR {}\n{f:#?}", f.name);
        }
        let module = self.module.as_mut().expect("module");
        let fctx = &mut FunctionBuilderContext::new();
        let mut func = Function::new();
        func.signature = signature(self.call_conv, f);
        let (callable, helpers) = (&self.callable, &self.helpers);
        translate::function(module, &mut func, fctx, index, f, callable, helpers);

        let mut sig = Signature::new(self.call_conv);
        sig.params.push(AbiParam::new(types::I64));
        sig.params.push(AbiParam::new(types::I64));
        sig.returns.push(AbiParam::new(types::I64));
        let trampoline = module
            .declare_anonymous_function(&sig)
            .map_err(|e| JitError(format!("declaring a trampoline: {e}")))?;
        let mut enter = Function::new();
        enter.signature = sig;
        translate::stubs::trampoline(module, &mut enter, fctx, f, direct);

        let body = |id, func, name| Body { id, func, name };
        self.add(body(direct, func, f.name.to_string()), parts)?;
        let name = format!("the trampoline of {}", f.name);
        self.add(body(trampoline, enter, name), parts)?;
        Ok(Symbols { direct, trampoline })
    }

    /// Puts what the worker has made in place.
    fn take_made(&mut self) {
        while let Some(made) = self.worker.as_ref().and_then(Worker::made) {
            let work = self.waiting.pop_front().expect("work for each answer");
            // (What was made after something failed may call it.)
            let made = if self.broken {
                Err(JitError("compilation has stopped".into()))
            } else {
                made
            };
            let request = work.request();
            let result = made.and_then(|codes| {
                let infos = codes.into_iter().map(|c| self.define(c));
                let infos = infos.collect::<Result<_, _>>()?;
                self.finish(work, infos)
            });
            if result.is_err() {
                self.fail(request);
            }
        }
    }

    /// Stops compilation: what `request` asked for stays interpreted.
    fn fail(&mut self, request: Option<(u32, Option<u32>)>) {
        self.broken = true;
        self.done.extend(request.map(|(func, block)| Finished {
            func,
            block,
            codes: Vec::new(),
        }));
    }
}

impl Work {
    /// The function and block that were asked for.
    fn request(&self) -> Option<(u32, Option<u32>)> {
        match self {
            Work::Stubs => None,
            Work::Functions { func, .. } => Some((*func, None)),
            Work::Rest { func, block, .. } => Some((*func, Some(*block))),
        }
    }
}

impl Compiler for Jit {
    fn compile(&mut self, func: u32) {
        if self.broken || self.compile_batch(&[func]).is_err() {
            self.fail(Some((func, None)));
        }
    }

    fn compile_from(&mut self, func: u32, block: u32, live: &[u32]) {
        let stays = Finished {
            func,
            block: Some(block),
            codes: Vec::new(),
        };
        if self.broken || !self.may_compile(func) {
            return self.done.push(stays);
        }
        let live: Vec<mir::Var> = live.iter().map(|v| mir::Var(*v)).collect();
        let f = mir::osr::enter_at(&self.function(func), block, &live);
        if insts(&f).count() > LARGE_REST {
            return self.done.push(stays);
        }
        if self.compile_rest(func, block, &f).is_err() {
            self.fail(Some((func, Some(block))));
        }
    }

    fn finished(&mut self) -> Vec<Finished> {
        self.take_made();
        self.finish_code();
        std::mem::take(&mut self.done)
    }
}

impl Drop for Jit {
    fn drop(&mut self) {
        if let Some(m) = self.module.take() {
            // SAFETY: the code is only reachable through the `NativeCode`
            // that owns this compiler, which is being dropped.
            unsafe { m.free_memory() };
        }
    }
}
/// The name of `f` and where it is declared.
fn place_name(f: &mir::Function, places: &mir::Places) -> String {
    let Some((file, line, _)) = places.find(f.source) else {
        return f.name.clone();
    };
    let file = file.rsplit(['/', '\\']).next().unwrap_or(file);
    format!("{} {file}:{line}", f.name)
}

/// With `TSL_PERF_MAP` set, names the code at `at` for profilers (samply,
/// `perf`): a line of `/tmp/perf-<process id>.map`.
fn perf_map(at: *const u8, len: usize, name: &str) {
    use std::{io::Write, sync::OnceLock};
    static MAP: OnceLock<Option<std::fs::File>> = OnceLock::new();
    let map = MAP.get_or_init(|| {
        std::env::var_os("TSL_PERF_MAP")?;
        let path = format!("/tmp/perf-{}.map", std::process::id());
        std::fs::File::create(path).ok()
    });
    if let Some(mut map) = map.as_ref() {
        // (One write a line: several threads may have machines.)
        let name = name.replace('\n', " ");
        let _ = map.write_all(format!("{:x} {len:x} ts:{name}\n", at as usize).as_bytes());
    }
}
