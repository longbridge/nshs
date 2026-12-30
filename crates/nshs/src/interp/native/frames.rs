//! Frames of native code: their names, places and roots; catching and
//! throwing.

use super::{env, safepoint};
use crate::{
    bytecode::Program,
    interp::{
        enter::{outer_frames, Unwind},
        errors::{fill_stack, has_stack, make_error, Trace},
    },
    runtime::native::{pending, NativeCode, VmCtx},
};

/// The frames from the innermost native frame on the frame stack down to the
/// bottom of the call stack. When `top_loc != 0`,
/// it overrides the source location of the innermost walked native frame (used
/// by `nshs_catch` landing pads).
///
/// # Safety
///
/// As for [`env`].
unsafe fn chain_frames(ctx: *mut VmCtx, top_loc: u32, out: &mut Trace) {
    unsafe {
        let fbase = push_native_frames_with_loc(ctx, top_loc);
        let e = env(ctx);
        let prog: &Program = &e.vm.prog;
        outer_frames(prog, ctx, Some((*ctx).fstack_top), Some(&e.seg), out);
        (*ctx).fstack_top = fbase;
    }
}

/// Pushes the `(func, loc)` entries of the innermost native frames onto the
/// frame stack, outermost first: the frames of the native segment suspended in
/// the current helper call and of the native segments directly below it
/// (down to the interpreter or the host). Returns the old frame stack top,
/// to be restored afterwards.
///
/// # Safety
///
/// As for [`env`].
pub(crate) unsafe fn push_native_frames(ctx: *mut VmCtx) -> u32 {
    unsafe { push_native_frames_with_loc(ctx, 0) }
}

unsafe fn push_native_frames_with_loc(ctx: *mut VmCtx, top_loc: u32) -> u32 {
    unsafe {
        let c = &mut *ctx;
        let top = c.fstack_top;
        if let Some(native) = env(ctx).vm.native.as_ref() {
            let c = &*ctx;
            // (Innermost first, and turned round then.)
            let mut end = top;
            let mut exit = c.exit_fp;
            let mut k = c.segs_top as usize;
            let mut is_top = true;
            loop {
                native.walk_frames(exit, |frame| {
                    let loc = if is_top && top_loc != 0 {
                        top_loc
                    } else {
                        native.loc_at(&frame)
                    };
                    is_top = false;
                    if end < c.fstack_cap {
                        *c.fstack.add(end as usize) =
                            crate::runtime::native::pack_frame(frame.func, loc);
                        end += 1;
                    }
                });
                if k == 0 {
                    break;
                }
                k -= 1;
                exit = *c.segs.add(k);
                if exit == 0 {
                    break;
                }
            }
            let c = &mut *ctx;
            let new = (end - top) as usize;
            std::slice::from_raw_parts_mut(c.fstack.add(top as usize), new).reverse();
            c.fstack_top = end;
        }
        top
    }
}

/// The references held by suspended native frames: those of the native
/// segment suspended in the current helper call and of every native
/// segment on the segment stack.
///
/// # Safety
///
/// `ctx` must be the machine's context, with the native frames suspended
/// in calls (the runtime is running).
pub(crate) unsafe fn native_roots(ctx: *const VmCtx, native: Option<&NativeCode>) -> Vec<u64> {
    let mut roots = Vec::new();
    let Some(native) = native else { return roots };
    // SAFETY: guaranteed by the caller.
    unsafe {
        let c = &*ctx;
        let segs = std::slice::from_raw_parts(c.segs, c.segs_top as usize);
        for &exit in std::iter::once(&c.exit_fp).chain(segs) {
            native.walk_frames(exit, |frame| {
                native.frame_roots(&frame, |r| roots.push(r));
            });
        }
    }
    roots
}

pub(super) unsafe extern "C" fn catch(ctx: *mut VmCtx, loc: u32) -> u64 {
    unsafe {
        let e = env(ctx);
        let err = match e.take_pending(&mut *ctx).expect("a pending error") {
            Unwind::Thrown(exc) => {
                (*ctx).trace_len = 0;
                return exc;
            }
            Unwind::Error(err) => err,
        };
        let prog = &e.vm.prog;
        let info = prog.errors.as_ref().expect("error classes");
        let obj = make_error(e.heap, prog, e.vm.first_class, info, &err);
        // The frames that returned because of the error, then the rest of
        // the call stack.
        let trace = std::slice::from_raw_parts((*ctx).trace, (*ctx).trace_len as usize);
        let mut frames: Trace = (trace.iter())
            .map(|&entry| {
                let (f, loc) = crate::runtime::native::unpack_frame(entry);
                (f, crate::bytecode::SourceLoc::from_bits(loc))
            })
            .collect();
        chain_frames(ctx, loc, &mut frames);
        let text = e.vm.traces.text(prog, &frames);
        fill_stack(env(ctx).heap, prog, e.vm.first_class, obj, &text);
        (*ctx).trace_len = 0;
        safepoint(ctx, obj)
    }
}

pub(super) unsafe extern "C" fn throw(ctx: *mut VmCtx, obj: u64) {
    unsafe {
        let vm = env(ctx).vm;
        let info = vm.prog.errors.as_ref().expect("error classes");
        if !has_stack(info, obj) {
            let mut frames = Trace::new();
            chain_frames(ctx, 0, &mut frames);
            let text = vm.traces.text(&vm.prog, &frames);
            fill_stack(env(ctx).heap, &vm.prog, vm.first_class, obj, &text);
            safepoint(ctx, obj);
        }
        env(ctx).thrown = obj;
        let c = &mut *ctx;
        c.trace_len = 0;
        c.pending = pending::THROWN;
    }
}
