//! Errors as objects of the program.

use std::cell::RefCell;

use crate::{
    bytecode::Program,
    diagnostics::map::HashMap,
    runtime::{
        array_len, num, read_ref_field, str_len, str_ref, string::push_all_units, write_ref_field,
        ErrorKind, Heap, Raw, RuntimeError, StrBuilder, ValueKind,
    },
};

/// Creates a TypeScript error object for a runtime error.
pub(crate) fn make_error(
    heap: &mut Heap,
    prog: &Program,
    first_class: u32,
    info: &crate::bytecode::ErrorInfo,
    err: &RuntimeError,
) -> Raw {
    let class = match err.kind {
        ErrorKind::Thrown(object) => return object,
        ErrorKind::RangeError => info.range_error,
        ErrorKind::TypeError => info.type_error,
        ErrorKind::SyntaxError => info.syntax_error,
        _ => info.error,
    };
    // Subclasses of `Error` keep its fields at the same offsets.
    let obj = crate::interp::machine::alloc_new(heap, prog, first_class, class);
    let name = heap.alloc_str(&err.name);
    let message = heap.alloc_str(&err.message);
    let empty = heap.alloc_str("");
    // SAFETY: the object has the `Error` fields at these offsets.
    unsafe {
        write_ref_field(obj, info.name_offset as u16, name);
        write_ref_field(obj, info.message_offset as u16, message);
        write_ref_field(obj, info.stack_offset as u16, empty);
    }
    obj
}

/// The `stack` of an error whose constructor asks for one by throwing it
/// (`prelude/errors.ts`).
const WANTED: &str = "\n";

/// Whether the `stack` of an error object is set (by its constructor, or when
/// one the runtime made is thrown).
pub(crate) fn has_stack(info: &crate::bytecode::ErrorInfo, exc: Raw) -> bool {
    // SAFETY: thrown values are live error objects.
    unsafe {
        let stack = read_ref_field(exc, info.stack_offset as u16);
        stack != 0 && str_len(stack) != 0 && str_ref(stack) != WANTED
    }
}

/// A call stack, innermost first: functions and where they are in them (a
/// place in code inlined there stands for several frames).
pub(crate) type Trace = Vec<(u32, crate::bytecode::SourceLoc)>;

/// How many places [`TraceTexts`] remembers.
const TRACES: usize = 1024;

/// The lines that `stack` has for the places errors were made at: mostly
/// they are made at the same few, again and again.
#[derive(Default)]
pub(crate) struct TraceTexts(RefCell<HashMap<(u32, u32), Box<str>>>);

impl TraceTexts {
    /// The lines for the calls of `trace`.
    pub fn text(&self, prog: &crate::bytecode::Program, trace: &Trace) -> String {
        let mut known = self.0.borrow_mut();
        if known.len() > TRACES {
            known.clear();
        }
        let mut out = String::with_capacity(trace.len() * 64);
        for &(func, loc) in trace {
            let lines = known.entry((func, loc.bits())).or_insert_with(|| {
                let mut lines = String::new();
                prog.write_trace(func, loc, &mut lines);
                lines.into()
            });
            out.push_str(lines);
        }
        out
    }
}

/// Sets `stack` of an error object to "Name: message" and the call stack
/// (`frames`: [`TraceTexts::text`]), unless it is already set. For one being
/// made, the name is that of the built-in class it is of, and the calls are
/// those outside its constructors, as in V8.
pub(crate) fn fill_stack(
    heap: &mut Heap,
    prog: &Program,
    first_class: u32,
    exc: Raw,
    frames: &str,
) {
    let info = prog.errors.as_ref().expect("error classes");
    if has_stack(info, exc) {
        return;
    }
    // SAFETY: thrown values are live error objects.
    unsafe {
        let field = |offset: u32| read_ref_field(exc, offset as u16);
        let mut text = StrBuilder::with_capacity(frames.len() + 64);
        let mut frames = frames;
        let stack = field(info.stack_offset);
        if stack != 0 && str_ref(stack) == WANTED {
            let class = match heap.kind_of(exc) {
                ValueKind::Object(t) => prog.class_of_type(t, first_class),
                _ => None,
            };
            let parent = |c: &&crate::bytecode::Class| Some(&prog.classes[c.parent? as usize]);
            let classes: Vec<_> = std::iter::successors(class, parent).collect();
            let of = classes.iter().find(|c| BUILT_IN.contains(&&*c.name));
            text.push_str(of.map_or("Error", |c| &*c.name));
            let made = |line: &str| {
                let function = line.strip_prefix("    at ")?.split(" (").next()?;
                let class = function.strip_suffix(".constructor")?;
                classes.iter().any(|c| *c.name == *class).then_some(())
            };
            while let Some(rest) = frames.strip_prefix('\n') {
                let line = rest.split('\n').next().unwrap_or(rest);
                if made(line).is_none() {
                    break;
                }
                frames = &rest[line.len()..];
            }
        } else {
            push_all_units(field(info.name_offset), &mut text);
        }
        let message = field(info.message_offset);
        if str_len(message) != 0 {
            text.push_str(": ");
            push_all_units(message, &mut text);
        }
        text.push_str(frames);
        let s = heap.alloc_built(&text);
        heap.write_barrier(exc, s);
        write_ref_field(exc, info.stack_offset as u16, s);
    }
}

/// The error classes of the language.
const BUILT_IN: [&str; 8] = [
    "Error",
    "TypeError",
    "RangeError",
    "SyntaxError",
    "ReferenceError",
    "EvalError",
    "URIError",
    "AggregateError",
];

/// Converts an uncaught error object to a [`RuntimeError`].
pub(crate) fn error_of_object(info: &crate::bytecode::ErrorInfo, exc: Raw) -> RuntimeError {
    // SAFETY: thrown values are live error objects.
    let (name, message, stack) = unsafe {
        (
            str_ref(read_ref_field(exc, info.name_offset as u16)).to_string(),
            str_ref(read_ref_field(exc, info.message_offset as u16)).to_string(),
            str_ref(read_ref_field(exc, info.stack_offset as u16)).to_string(),
        )
    };
    let kind = match name.as_str() {
        "RangeError" => ErrorKind::RangeError,
        "TypeError" => ErrorKind::TypeError,
        "InternalError" => ErrorKind::InternalError,
        _ => ErrorKind::Error,
    };
    RuntimeError {
        kind,
        name,
        message,
        stack: stack
            .lines()
            .filter_map(|l| l.strip_prefix("    at "))
            .map(str::to_string)
            .collect(),
    }
}

/// The function saying what value `exc` is, if that is a thrown value that is
/// no error (`__Thrown` of `prelude/errors.ts`).
pub(crate) fn describer(heap: &Heap, prog: &Program, first_class: u32, exc: Raw) -> Option<u32> {
    // SAFETY: thrown values are live error objects.
    let ValueKind::Object(t) = (unsafe { heap.kind_of(exc) }) else {
        return None;
    };
    let class = prog.class_of_type(t, first_class)?;
    (class.error.as_deref()).filter(|name| *name == "__Thrown")?;
    prog.method_of_type(t, first_class, "describe")
}

pub(crate) fn no_itable() -> RuntimeError {
    RuntimeError::new(
        ErrorKind::InternalError,
        "object does not implement the interface",
    )
}

/// The error of an array or field instruction at `pc` whose object is
/// `undefined` / `null` `v` (a null check fused into it, see `obj!`);
/// `regs` are the frame's registers.
#[cold]
#[inline(never)]
pub(crate) fn fused_null_error(
    prog: &Program,
    func: u32,
    pc: u32,
    v: Raw,
    regs: &[Raw],
) -> RuntimeError {
    let sites = &prog.infos[func as usize].null_sites;
    let i = sites.partition_point(|s| s.0 < pc);
    let (_, what, aux) = sites.get(i).copied().unwrap_or((pc, 0, 0));
    let index = if what >> 2 == crate::runtime::null_use::KEY_NAME {
        0
    } else {
        regs[aux as usize]
    };
    null_use_error(prog, v, what, aux, index)
}

/// The error of a read or call of `undefined` / `null` value `v`
/// (`crate::bytecode::Op::CheckNonNull`; `index` is the value of register
/// `aux` for the index keys).
#[cold]
#[inline(never)]
pub(crate) fn null_use_error(
    prog: &Program,
    v: Raw,
    what: u8,
    aux: u32,
    index: Raw,
) -> RuntimeError {
    use crate::runtime::null_use as null_key;
    let key = match what >> 2 {
        null_key::KEY_NAME => Some(prog.strings[aux as usize].to_owned()),
        null_key::KEY_INDEX_I32 => Some((index as i32).to_string()),
        null_key::KEY_INDEX_F64 => Some(num::f64_to_string(f64::from_bits(index))),
        _ => None,
    };
    RuntimeError::null_use(v, what & 3, key.as_deref())
}

#[cold]
pub(crate) fn array_index_error(arr: Raw, index: i64) -> RuntimeError {
    // SAFETY: reference registers hold live arrays.
    let len = unsafe { array_len(arr) };
    RuntimeError::range(format!(
        "index {index} is out of range for an array of length {len}"
    ))
}
