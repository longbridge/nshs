//! Values of type `any` that host functions make, look into and call: what
//! [`crate::interp::ValueRef`] reads in place, and what may run TypeScript
//! (getters, functions).
//!
//! New values are not rooted. The collector runs only at safepoints of
//! TypeScript code, so they stay alive until the host function returns or
//! calls into TypeScript ([`HostCx::any_call`], a getter): what must outlive
//! such a call is pinned first ([`HostCx::pins`]).

use crate::{
    interp::{enter::Unwind, errors::make_error, native, reflect, HostCx},
    runtime::{
        array_get, array_prim, array_set, str_ref, ElemLayout, ErrorKind, Raw, RuntimeError,
        ValueKind, PRIM_F64, PRIM_REF,
    },
};

/// The tag of a boxed `boolean`.
const PRIM_BOOL: u8 = crate::mir::PrimKind::Bool.tag();

impl HostCx<'_> {
    /// The number `n` as an `any` value.
    pub fn any_number(&mut self, n: f64) -> Raw {
        self.heap().alloc_prim(PRIM_F64, n.to_bits())
    }

    /// The boolean `b` as an `any` value.
    pub fn any_bool(&mut self, b: bool) -> Raw {
        self.heap().alloc_prim(PRIM_BOOL, b as Raw)
    }

    /// A new `any[]` of `items` (`any` values).
    pub fn any_array(&mut self, items: &[Raw]) -> Raw {
        let array = self
            .heap()
            .alloc_array(ElemLayout::REFS, items.len() as u32);
        for (i, v) in items.iter().enumerate() {
            // SAFETY: `array` was just allocated with this length.
            unsafe { array_set(array, i as i64, *v) };
        }
        array
    }

    /// A new object with properties `keys` and their `values` (`any`
    /// values).
    pub fn any_object(&mut self, keys: &[&str], values: &[Raw]) -> Raw {
        self.heap().alloc_dyn(keys, values)
    }

    /// Element `i` of an array, a tuple or a typed array (an `any` value; 0
    /// past its end).
    pub fn any_item(&mut self, array: Raw, i: usize) -> Raw {
        let heap = self.heap();
        // SAFETY: a live value of the call.
        unsafe {
            if heap.kind_of(array) != ValueKind::Array {
                return self.any_field(array, &i.to_string()).unwrap_or(0);
            }
            match (array_get(array, i as i64), array_prim(array)) {
                (None, _) => 0,
                (Some(v), PRIM_REF) => v,
                (Some(v), tag) => heap.alloc_prim(tag, v),
            }
        }
    }

    /// `Object.keys(obj)`.
    pub fn any_keys(&mut self, obj: Raw) -> Vec<String> {
        let env = self.env();
        // SAFETY: a live value of the call.
        unsafe {
            let class = match env.heap.kind_of(obj) {
                ValueKind::Object(t) => env.vm.prog.class_of_type(t, env.vm.first_class),
                _ => None,
            };
            let mut keys = reflect::own_keys(env.heap, &env.vm.prog, class, obj, false);
            keys.retain(|k| !crate::diagnostics::names::is_symbol(k));
            keys
        }
    }

    /// Whether `f` is a function (or a class).
    pub fn any_is_function(&mut self, f: Raw) -> bool {
        self.value(f).is_function()
    }

    /// Property `name` of `obj` when reading it runs no TypeScript: a data
    /// property.
    pub fn any_field(&mut self, obj: Raw, name: &str) -> Option<Raw> {
        let env = self.env();
        // SAFETY: a live value of the call.
        unsafe {
            if !matches!(env.heap.kind_of(obj), ValueKind::Object(_)) {
                return None;
            }
            let (prog, first_class) = (&env.vm.prog, env.vm.first_class);
            let found = crate::interp::dynamic::dyn_get_field(
                env.heap,
                prog,
                first_class,
                obj,
                name,
                u32::MAX,
            );
            if found.is_some() || !name.starts_with(|c: char| c.is_ascii_digit()) {
                return found;
            }
            let class = prog.class_of_type(crate::runtime::type_id_of(obj), first_class)?;
            let (view, i) = crate::interp::dynamic::view_element(prog, class, obj, name)?;
            view.get(env.heap, i)
        }
    }

    /// `obj[name]` as JavaScript reads it: a getter runs. The error is the
    /// value thrown.
    pub fn any_get(&mut self, obj: Raw, name: &str) -> Result<Raw, Raw> {
        let ctx = self.enter();
        // SAFETY: a live value of the call; the context of the running VM.
        let v = unsafe { native::dynamic::dyn_get_ic(ctx, obj, name, u32::MAX) };
        self.leave(v)
    }

    /// `obj[name] = value`: a setter runs. The error is the value thrown.
    pub fn any_set(&mut self, obj: Raw, name: &str, value: Raw) -> Result<(), Raw> {
        let ctx = self.enter();
        // SAFETY: live values of the call; the context of the running VM.
        let v = unsafe { native::dynamic::dyn_assign_named(ctx, obj, name, value) };
        self.leave(v).map(|_| ())
    }

    /// `f(...args)` of an `any` function: its result as `any`, `args`
    /// converted to its parameters' types. The error is the value thrown.
    pub fn any_call(&mut self, f: Raw, args: &[Raw]) -> Result<Raw, Raw> {
        let mut all = Vec::with_capacity(args.len() + 1);
        all.push(f);
        all.extend_from_slice(args);
        let ctx = self.enter();
        // SAFETY: live values of the call; the context of the running VM.
        let v = unsafe { native::dynamic::dyn_call(ctx, None, &all) };
        self.leave(v)
    }

    /// The error a host function returns to throw `v`: an error object as
    /// it is, of anything else an `Error` with its text.
    pub fn any_throw(&mut self, v: Raw) -> RuntimeError {
        let env = self.env();
        let prog = &env.vm.prog;
        // SAFETY: a live value of the call.
        let class = match unsafe { env.heap.kind_of(v) } {
            ValueKind::Object(t) => t
                .checked_sub(env.vm.first_class)
                .filter(|&c| (c as usize) < prog.classes.len()),
            _ => None,
        };
        let error = prog.errors.as_ref().map(|e| e.error);
        let mut ancestors = std::iter::successors(class, |&c| prog.classes[c as usize].parent);
        if error.is_some_and(|e| ancestors.any(|c| c == e)) {
            return RuntimeError::new(ErrorKind::Thrown(v), "an error object");
        }
        // SAFETY: as above.
        let text = match unsafe { env.heap.kind_of(v) } {
            // SAFETY: a live string.
            ValueKind::Str => unsafe { str_ref(v).into_owned() },
            _ => "a value that is not an error".to_owned(),
        };
        RuntimeError::new(ErrorKind::Error, text)
    }

    /// The error object for `err`.
    pub fn any_error(&mut self, err: &RuntimeError) -> Raw {
        let env = self.env();
        match &env.vm.prog.errors {
            Some(info) => make_error(env.heap, &env.vm.prog, env.vm.first_class, info, err),
            // (A program without error classes throws no objects.)
            None => env.heap.alloc_str(&err.message),
        }
    }

    /// Gives `v`, or what a call left pending.
    fn leave(&mut self, v: Raw) -> Result<Raw, Raw> {
        match self.take_pending() {
            None => Ok(v),
            Some(Unwind::Thrown(e)) => Err(e),
            Some(Unwind::Error(e)) => Err(self.any_error(&e)),
        }
    }
}
