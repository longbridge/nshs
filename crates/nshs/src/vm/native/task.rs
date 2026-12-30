//! The futures of async extension functions: `std::task::Waker` as a
//! [`NshsWaker`] and [`NshsAsyncTask`] as a `Future`.

use std::{
    ffi::c_void,
    future::Future,
    pin::Pin,
    task::{Context, Poll, Waker},
};

use super::api::{abi_cx, take_error, AbiCx, HOST_API};
use crate::{
    abi::{
        NshsAsyncTask, NshsCx, NshsError, NshsRaw, NshsStr, NshsWaker, NSHS_ERROR, NSHS_OK,
        NSHS_POLL_READY,
    },
    runtime::Heap,
    vm::asyncs,
};

// ---------------------------------------------------------------------------
// Async task bridge (std::task::Waker -> NshsWaker, NshsAsyncTask -> Future)
// ---------------------------------------------------------------------------

unsafe extern "C" fn waker_clone(data: *mut c_void) -> NshsWaker {
    // SAFETY: `data` points to a valid `std::task::Waker` (borrowed or owned).
    let cloned = unsafe { (*(data as *const Waker)).clone() };
    NshsWaker {
        data: Box::into_raw(Box::new(cloned)) as *mut c_void,
        clone_fn: waker_clone,
        wake_fn: waker_wake_owned,
        wake_by_ref_fn: waker_wake_by_ref,
        drop_fn: waker_drop_owned,
    }
}

unsafe extern "C" fn waker_wake_owned(data: *mut c_void) {
    // SAFETY: `data` was allocated by `waker_clone`.
    let waker = unsafe { Box::from_raw(data as *mut Waker) };
    waker.wake();
}

unsafe extern "C" fn waker_wake_by_ref(data: *mut c_void) {
    // SAFETY: `data` points to a valid `Waker`.
    let waker = unsafe { &*(data as *const Waker) };
    waker.wake_by_ref();
}

unsafe extern "C" fn waker_drop_owned(data: *mut c_void) {
    // SAFETY: `data` was allocated by `waker_clone`.
    unsafe { drop(Box::from_raw(data as *mut Waker)) };
}

unsafe extern "C" fn waker_noop(_: *mut c_void) {}

struct AbiFuture(Option<NshsAsyncTask>);

impl Drop for AbiFuture {
    fn drop(&mut self) {
        if let Some(task) = self.0.take() {
            // SAFETY: task was not consumed by `finish`; drop its state now.
            unsafe { (task.drop_fn)(task.state) };
        }
    }
}

impl Future for AbiFuture {
    type Output = asyncs::Finish;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let Some(task) = self.0.as_ref() else {
            panic!("AbiFuture polled after completion");
        };
        let borrowed_waker = NshsWaker {
            data: cx.waker() as *const Waker as *mut c_void,
            clone_fn: waker_clone,
            wake_fn: waker_wake_by_ref,
            wake_by_ref_fn: waker_wake_by_ref,
            drop_fn: waker_noop,
        };
        // SAFETY: `task.state` is live and `borrowed_waker` is valid for this
        // call.
        let status = unsafe { (task.poll)(task.state, &borrowed_waker) };
        if status == NSHS_POLL_READY {
            let task = self.0.take().expect("task present");
            let finish: asyncs::Finish = Box::new(move |heap: &mut Heap| {
                let mut ret = 0;
                let mut error = NshsError {
                    kind: 0,
                    message: NshsStr::EMPTY,
                    free: None,
                };
                let mut abi_cx = AbiCx::Finish(heap);
                // SAFETY: `finish` consumes `task.state` once on the VM thread.
                let status = unsafe {
                    (task.finish)(
                        task.state,
                        &HOST_API,
                        &mut abi_cx as *mut AbiCx<'_, '_> as *mut NshsCx,
                        &mut ret,
                        &mut error,
                    )
                };
                if status == NSHS_OK {
                    Ok(ret)
                } else {
                    Err(unsafe { take_error(error) })
                }
            });
            Poll::Ready(finish)
        } else {
            Poll::Pending
        }
    }
}

pub(super) unsafe extern "C" fn api_start_async(
    cx: *mut NshsCx,
    task: NshsAsyncTask,
    fulfill: NshsRaw,
    reject: NshsRaw,
) -> i32 {
    let future = Box::pin(AbiFuture(Some(task)));
    // SAFETY: `cx` is a valid `AbiCx::Host`.
    match unsafe { asyncs::start_boxed(abi_cx(cx).host(), future, fulfill, reject) } {
        Ok(_) => NSHS_OK,
        Err(_) => NSHS_ERROR,
    }
}
