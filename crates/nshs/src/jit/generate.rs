//! Making machine code of functions in Cranelift's form: nearly all the time
//! that compiling takes, and what needs neither the program nor the module,
//! so that it can happen on a thread of its own ([`crate::jit::worker`]).

use std::sync::{Arc, Mutex, PoisonError};

use cranelift_codegen::{control::ControlPlane, ir, isa::TargetIsa, CompiledCode, Context};
use cranelift_module::{FuncId, ModuleReloc, ModuleRelocTarget};

use crate::{
    diagnostics::map::HashMap,
    jit::JitError,
    mir::MTy,
    runtime::native::{Arg, StackMap},
};

/// A function to make machine code of.
pub(crate) struct Body {
    pub id: FuncId,
    pub func: ir::Function,
    /// For messages.
    pub name: String,
    /// It is the first adapter of its kind.
    pub adapter: Option<Adapter>,
}

/// A function that does nothing but call another, its `callee`: the code of
/// all of a kind is the same but for whom it calls.
pub(crate) struct Adapter {
    pub kind: AdapterKind,
    pub callee: FuncId,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) enum AdapterKind {
    /// Of functions with these parameters and this result.
    Trampoline(Vec<MTy>, Option<MTy>),
    /// Of helpers with these.
    ExitStub(&'static [Arg], Option<Arg>),
}

/// What there is to make.
pub(crate) enum Job {
    Generate(Box<Body>),
    /// The adapter `id`, of a kind that one was generated of before.
    Copy(FuncId, Adapter),
}

/// The adapters generated so far, by kind, with whom they call.
#[derive(Clone, Default)]
pub(crate) struct Adapters(Arc<Mutex<HashMap<AdapterKind, (FuncId, Code)>>>);

impl Adapters {
    /// Makes the code of `job`.
    pub fn make(&self, isa: &dyn TargetIsa, job: Job) -> Result<Code, JitError> {
        let mut made = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match job {
            Job::Generate(mut body) => {
                let adapter = body.adapter.take();
                let code = generate(isa, *body)?;
                if let Some(Adapter { kind, callee }) = adapter {
                    made.insert(kind, (callee, code.clone()));
                }
                Ok(code)
            }
            Job::Copy(id, Adapter { kind, callee }) => {
                let (other, code) =
                    (made.get(&kind)).ok_or_else(|| JitError("an adapter is missing".into()))?;
                let mut code = Code { id, ..code.clone() };
                for reloc in &mut code.relocs {
                    if matches!(reloc.name, ModuleRelocTarget::User { namespace: 0, index }
                        if index == other.as_u32())
                    {
                        reloc.name = callee.into();
                    }
                }
                Ok(code)
            }
        }
    }
}

/// The machine code of a [`Body`], to be put in place by the module.
#[derive(Clone)]
pub(crate) struct Code {
    pub id: FuncId,
    pub align: u64,
    pub bytes: Vec<u8>,
    pub relocs: Vec<ModuleReloc>,
    pub info: CodeInfo,
}

/// What the runtime has to know of a function's code.
#[derive(Clone, Default)]
pub(crate) struct CodeInfo {
    pub len: usize,
    pub stack_maps: Vec<StackMap>,
    /// Sorted `(code offset, packed source location)`.
    pub src_locs: Vec<(u32, u32)>,
}

/// Makes the code of `body`.
pub(crate) fn generate(isa: &dyn TargetIsa, body: Body) -> Result<Code, JitError> {
    let Body { id, func, name, .. } = body;
    if std::env::var_os("NSHS_JIT_DUMP").is_some() {
        eprintln!("; {name}\n{}", func.display());
    }
    let asm = std::env::var_os("NSHS_JIT_ASM").is_some();
    let mut ctx = Context::for_function(func);
    ctx.set_disasm(asm);
    let code = ctx
        .compile(isa, &mut ControlPlane::default())
        .map_err(|e| JitError(format!("compiling `{name}`: {:?}", e.inner)))?;
    if asm {
        eprintln!("; asm {name}\n{}", code.vcode.as_deref().unwrap_or(""));
    }
    let align = u64::from(code.buffer.min_alignment);
    let bytes = code.code_buffer().to_vec();
    let code = ctx.compiled_code().expect("just compiled");
    let relocs = (code.buffer.relocs().iter())
        .map(|r| ModuleReloc::from_mach_reloc(r, &ctx.func, id))
        .collect();
    let info = code_info(code, ctx.func.params.base_srcloc());
    Ok(Code {
        id,
        align,
        bytes,
        relocs,
        info,
    })
}

fn code_info(code: &CompiledCode, base: ir::SourceLoc) -> CodeInfo {
    let maps = code.buffer.user_stack_maps().iter();
    let stack_maps = maps.map(|(ret, span, map)| StackMap {
        ret: *ret,
        span: *span,
        offsets: map.entries().map(|(_, off)| off).collect(),
    });
    let mut src_locs: Vec<(u32, u32)> = Vec::new();
    for s in code.buffer.get_srclocs_sorted() {
        let bits = if s.loc.is_abs() {
            s.loc.as_abs().bits()
        } else {
            s.loc.relocate(base).bits()
        };
        if bits != 0 && bits != u32::MAX && src_locs.last().is_none_or(|&(_, p)| p != bits) {
            src_locs.push((s.start, bits));
        }
    }
    CodeInfo {
        len: code.code_info().total_size as usize,
        stack_maps: stack_maps.collect(),
        src_locs,
    }
}
