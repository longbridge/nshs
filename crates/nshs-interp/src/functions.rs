//! Functions as values: their names and lengths.

use nshs_bytecode::{Class, Program};
use nshs_diagnostics::names::CALL_MEMBER;
use nshs_mir::{ClassKind, ClosureInfo, FnKind};
use nshs_runtime::{aux_of, Heap, Raw, ValueKind};

use crate::dynamic::dyn_get_field;

/// What the function `raw` is: a closure, or the function of one with
/// properties. `None` for other values.
///
/// # Safety
///
/// `raw` must be 0 or a live object of `heap`.
pub(crate) unsafe fn function_info<'p>(
    heap: &mut Heap,
    prog: &'p Program,
    first_class: u32,
    raw: Raw,
) -> Option<&'p ClosureInfo> {
    // SAFETY: guaranteed by the caller; a closure's word names its function.
    unsafe {
        let raw = heap.function_of(raw);
        let ValueKind::Object(t) = heap.kind_of(raw) else {
            return None;
        };
        if heap.is_closure_type(t) {
            return Some(&prog.dyn_sigs[aux_of(raw) as usize].closure);
        }
        prog.class_of_type(t, first_class)?;
        let call = dyn_get_field(heap, prog, first_class, raw, CALL_MEMBER, u32::MAX)?;
        function_info(heap, prog, first_class, call)
    }
}

/// The name of a class held as a value.
pub(crate) fn class_value_name(class: &Class) -> Option<&str> {
    let qualified = class.name.strip_prefix("#class:")?;
    (class.kind == ClassKind::ClassValue).then(|| qualified.rsplit('.').next().unwrap_or(qualified))
}

/// How `console.log` shows a function.
pub(crate) fn shown(info: &ClosureInfo) -> String {
    let kind = match info.kind {
        FnKind::Function => "Function",
        FnKind::Async => "AsyncFunction",
        FnKind::Generator => "GeneratorFunction",
        FnKind::AsyncGenerator => "AsyncGeneratorFunction",
    };
    match info.name.as_str() {
        "" => format!("[{kind} (anonymous)]"),
        name => format!("[{kind}: {name}]"),
    }
}
