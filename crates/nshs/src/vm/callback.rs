//! TypeScript values held and called by Rust: function values ([`TsFunc`])
//! and [`Root`] handles that keep objects alive across calls (design doc
//! 6.3, 6.4).

use crate::{
    interp::SharedPins,
    runtime::{Heap, Raw, UNDEFINED},
    vm::{Args, HostCx, HostError, HostRef, Result, Ret, TsValue, Type, Vm},
};

/// A TypeScript function value of type `(A...) => R`, received by a host
/// function. It can be called during that call ([`TsFunc::call`]); to keep
/// it for later, wrap it in a [`Root`].
///
/// ```
/// use nshs::{HostCx, HostError, HostModule, TsFunc, Vm};
///
/// let mut vm = Vm::new();
/// vm.register_module(HostModule::new("host:iter").func(
///     "sumBy",
///     |cx: &mut HostCx, xs: Vec<i32>, f: TsFunc<(i32,), i32>| -> Result<i32, HostError> {
///         let mut total = 0;
///         for x in xs {
///             total += f.call(cx, (x,))?;
///         }
///         Ok(total)
///     },
/// ))
/// .unwrap();
/// vm.load(
///     "iter.ts",
///     r#"
/// import { sumBy } from "host:iter";
/// export function run(): number { return sumBy([1, 2, 3], (x: number): number => x * 10); }
/// "#,
/// )
/// .unwrap();
/// let run = vm.get_func::<(), i32>("run").unwrap();
/// assert_eq!(run.call(&mut vm, ()).unwrap(), 60);
/// ```
pub struct TsFunc<A, R> {
    raw: Raw,
    _t: std::marker::PhantomData<Signature<A, R>>,
}

/// Marks the signature of a [`TsFunc`] (not `Send`: the value belongs to
/// its VM's thread).
type Signature<A, R> = (*const A, fn() -> R);

impl<A, R> Clone for TsFunc<A, R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<A, R> Copy for TsFunc<A, R> {}

impl<A: Args, R: Ret> TsFunc<A, R> {
    /// Calls the function from inside the host function that received it
    /// (or from a [`Root`]'s value while the VM runs the host function).
    /// An error thrown by the function is returned.
    pub fn call(&self, cx: &mut HostCx<'_>, args: A) -> std::result::Result<R, HostError> {
        let raws = args.to_raws(cx.heap());
        match cx.call(self.raw, &raws) {
            Ok(r) => Ok(R::from_raw(Some(r))),
            Err(e) => Err(HostError(e)),
        }
    }
}

impl<A: Args, R: Ret> TsValue for TsFunc<A, R> {
    fn ts_type() -> Type {
        Type::func(A::types(), R::ts_type())
    }

    fn to_raw(self, _: &mut Heap) -> Raw {
        self.raw
    }

    fn from_raw(raw: Raw) -> Self {
        Self {
            raw,
            _t: std::marker::PhantomData,
        }
    }
}

/// Values that refer to a VM object and can be kept with a [`Root`].
pub trait GcRef: TsValue {
    fn raw(&self) -> Raw;
}

impl<A: Args, R: Ret> GcRef for TsFunc<A, R> {
    fn raw(&self) -> Raw {
        self.raw
    }
}

impl<T: 'static> GcRef for HostRef<T> {
    fn raw(&self) -> Raw {
        self.raw_value()
    }
}

/// Keeps a VM object alive until dropped, so that Rust can hold it across
/// calls (for example a callback registered by TypeScript code).
pub struct Root<T: GcRef> {
    pins: SharedPins,
    slot: u32,
    _t: std::marker::PhantomData<*const T>,
}

impl<T: GcRef> Root<T> {
    /// Pins `value` during a host call.
    pub fn new(cx: &mut HostCx<'_>, value: &T) -> Self {
        let pins = cx.pins();
        let slot = pins.lock().expect("pins").pin(value.raw());
        Self {
            pins,
            slot,
            _t: std::marker::PhantomData,
        }
    }

    /// The pinned value (valid while the root exists).
    pub fn get(&self) -> T {
        T::from_raw(self.pins.lock().expect("pins").get(self.slot))
    }
}

impl<T: GcRef> Drop for Root<T> {
    fn drop(&mut self) {
        if let Ok(mut pins) = self.pins.lock() {
            pins.unpin(self.slot);
        }
    }
}

/// Keeps a VM object alive as long as another one, its owner, lives, or
/// until dropped: a [`Root`] that does not keep the owner. For what Rust
/// holds on behalf of an object of the program (the callback in a view's
/// property), which may itself refer to the owner: with a `Root`, that cycle
/// would never be collected.
pub struct RootOf<T: GcRef> {
    /// The pinned entry of the value under the owner, as in a `WeakMap`.
    entry: Root<Entry>,
    _t: std::marker::PhantomData<*const T>,
}

/// An ephemeron of the heap.
struct Entry(Raw);

impl TsValue for Entry {
    fn ts_type() -> Type {
        unreachable!("an ephemeron is no value of a program")
    }

    fn to_raw(self, _: &mut Heap) -> Raw {
        self.0
    }

    fn from_raw(raw: Raw) -> Self {
        Self(raw)
    }
}

impl GcRef for Entry {
    fn raw(&self) -> Raw {
        self.0
    }
}

impl<T: GcRef> RootOf<T> {
    /// Keeps `value` for `owner`, during a host call. Fails when `owner` is
    /// no object.
    pub fn new<O: GcRef>(
        cx: &mut HostCx<'_>,
        owner: &O,
        value: &T,
    ) -> std::result::Result<Self, HostError> {
        // SAFETY: both are live values of the VM, as every `GcRef` is.
        let entry = unsafe { cx.heap().alloc_ephemeron(owner.raw(), value.raw()) }
            .map_err(|e| HostError::type_error(e.message))?;
        Ok(Self {
            entry: Root::new(cx, &Entry(entry)),
            _t: std::marker::PhantomData,
        })
    }

    /// The value; `None` once the owner was collected.
    pub fn get(&self) -> Option<T> {
        let entry = self.entry.get().0;
        // SAFETY: the entry is pinned, so it is live.
        unsafe {
            (Heap::ephemeron_key(entry) != UNDEFINED)
                .then(|| T::from_raw(Heap::ephemeron_val(entry)))
        }
    }
}

impl<A: Args, R: Ret> Root<TsFunc<A, R>> {
    /// Calls the function from outside the VM (not from a host function;
    /// use [`TsFunc::call`] there).
    pub fn call(&self, vm: &mut Vm, args: A) -> Result<R> {
        let closure = self.get().raw;
        let machine = vm.machine_mut()?;
        let raws = args.to_raws(machine.heap());
        let r = machine.call_closure(closure, &raws)?;
        Ok(R::from_raw(r))
    }
}
