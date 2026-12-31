//! Functions as values: their names and lengths.

use std::borrow::Cow;

use crate::{
    bytecode::{Class, Program},
    diagnostics::names::{function_name, CALL_MEMBER},
    interp::dynamic::dyn_get_field,
    mir::{ClassKind, ClosureInfo, FnKind},
    runtime::{aux_of, Heap, MethodOf, Raw, ValueKind},
};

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
) -> Option<Cow<'p, ClosureInfo>> {
    // SAFETY: guaranteed by the caller; a closure's word names its function.
    unsafe {
        let raw = heap.function_of(raw);
        let ValueKind::Object(t) = heap.kind_of(raw) else {
            return None;
        };
        if heap.is_closure_type(t) {
            let info = &prog.dyn_sigs[aux_of(raw) as usize].closure;
            return Some(match heap.method_of(raw) {
                Some((_, Ok(own))) => return function_info(heap, prog, first_class, own),
                Some((name, Err(MethodOf::Class { func, .. }))) if info.name.is_empty() => {
                    let mut info = info.clone();
                    info.name = function_name(&name).into_owned();
                    // (Without its receiver.)
                    let params = prog.dyn_sigs[func as usize].params.len() as u32;
                    info.length = params.saturating_sub(1);
                    Cow::Owned(info)
                }
                _ => {
                    let name = function_name(&info.name);
                    if name == info.name {
                        return Some(Cow::Borrowed(info));
                    }
                    let name = name.into_owned();
                    Cow::Owned(ClosureInfo {
                        name,
                        ..info.clone()
                    })
                }
            });
        }
        prog.class_of_type(t, first_class)?;
        let call = dyn_get_field(heap, prog, first_class, raw, CALL_MEMBER, u32::MAX)?;
        function_info(heap, prog, first_class, call)
    }
}

/// The name of a class held as a value.
pub(crate) fn class_value_name(class: &Class) -> Option<&str> {
    let qualified = class.name.strip_prefix("#class:")?;
    (class.kind == ClassKind::ClassValue).then(|| match qualified.starts_with("#class") {
        true => "",
        false => qualified.rsplit('.').next().unwrap_or(qualified),
    })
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
