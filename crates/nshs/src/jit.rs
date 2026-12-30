//! Native code: whether the platform allows it, and making it.

use nshs_runtime::native::NativeCode;

use crate::{CompiledModule, Error, ExecMode, OnCompiled, Result, Vm, VmConfig};

/// Returns whether native JIT compilation is compiled in and permitted by the
/// host operating system at runtime (W^X executable page probe, design doc
/// 5.4).
pub fn jit_available() -> bool {
    #[cfg(not(feature = "jit"))]
    {
        false
    }
    #[cfg(feature = "jit")]
    {
        static PROBE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *PROBE.get_or_init(probe_executable_memory)
    }
}

#[cfg(feature = "jit")]
fn probe_executable_memory() -> bool {
    #[cfg(any(target_os = "ios", target_arch = "wasm32"))]
    {
        false
    }
    #[cfg(all(windows, not(any(target_os = "ios", target_arch = "wasm32"))))]
    {
        const MEM_COMMIT: u32 = 0x1000;
        const MEM_RESERVE: u32 = 0x2000;
        const MEM_RELEASE: u32 = 0x8000;
        const PAGE_READWRITE: u32 = 0x04;
        const PAGE_EXECUTE_READ: u32 = 0x20;
        extern "system" {
            fn VirtualAlloc(addr: *mut u8, size: usize, alloc_type: u32, protect: u32) -> *mut u8;
            fn VirtualProtect(addr: *mut u8, size: usize, new_protect: u32, old: *mut u32) -> i32;
            fn VirtualFree(addr: *mut u8, size: usize, free_type: u32) -> i32;
        }
        // SAFETY: allocates a private page, toggles RW -> RX (W^X), and
        // immediately frees it.
        unsafe {
            let p = VirtualAlloc(
                std::ptr::null_mut(),
                4096,
                MEM_COMMIT | MEM_RESERVE,
                PAGE_READWRITE,
            );
            if p.is_null() {
                return false;
            }
            let mut old = 0u32;
            let ok = VirtualProtect(p, 4096, PAGE_EXECUTE_READ, &mut old) != 0;
            let _ = VirtualFree(p, 0, MEM_RELEASE);
            ok
        }
    }
    #[cfg(all(unix, not(any(target_os = "ios", target_arch = "wasm32"))))]
    {
        const PROT_READ: i32 = 1;
        const PROT_WRITE: i32 = 2;
        const PROT_EXEC: i32 = 4;
        const MAP_PRIVATE: i32 = 2;
        #[cfg(any(
            target_vendor = "apple",
            target_os = "freebsd",
            target_os = "openbsd",
            target_os = "netbsd",
            target_os = "dragonfly"
        ))]
        const MAP_ANON: i32 = 0x1000;
        #[cfg(not(any(
            target_vendor = "apple",
            target_os = "freebsd",
            target_os = "openbsd",
            target_os = "netbsd",
            target_os = "dragonfly"
        )))]
        const MAP_ANON: i32 = 0x20;
        extern "C" {
            fn getpagesize() -> i32;
            fn mmap(
                addr: *mut u8,
                len: usize,
                prot: i32,
                flags: i32,
                fd: i32,
                offset: isize,
            ) -> *mut u8;
            fn mprotect(addr: *mut u8, len: usize, prot: i32) -> i32;
            fn munmap(addr: *mut u8, len: usize) -> i32;
        }
        // SAFETY: allocates one OS page of private anonymous memory, toggles
        // RW -> RX (matching Cranelift's JIT allocation), and unmaps it.
        unsafe {
            let ps = getpagesize();
            let page_size = if ps > 0 && (ps as usize).is_power_of_two() {
                ps as usize
            } else {
                4096
            };
            let p = mmap(
                std::ptr::null_mut(),
                page_size,
                PROT_READ | PROT_WRITE,
                MAP_PRIVATE | MAP_ANON,
                -1,
                0,
            );
            if p == usize::MAX as *mut u8 {
                return false;
            }
            let ok = mprotect(p, page_size, PROT_READ | PROT_EXEC) == 0;
            let _ = munmap(p, page_size);
            ok
        }
    }
}

/// Compiles native code; falls back to interpreting everything when the
/// JIT is unavailable on this platform or fails.
#[cfg(feature = "jit")]
fn compile_native(
    module: &CompiledModule,
    config: &VmConfig,
    made: &Option<OnCompiled>,
) -> Option<NativeCode> {
    let select = config
        .jit_select
        .as_ref()
        .map(|f| f as nshs_jit::Select<'_>);
    nshs_jit::compile(
        module.mir.as_ref()?,
        &nshs_interp::helper_table(),
        &nshs_jit::Config {
            select,
            lazy: config.jit_lazy,
            limits: config.limits(),
            inline_alloc: !config.gc_stress,
            tier_calls: config.jit_tier_calls,
            loop_rounds: config.jit_loop_rounds,
            background: config.jit_background && config.jit_lazy && config.jit_tier_calls > 0,
            hold: config.jit_hold,
            made: made.clone(),
            places: &module.bytecode.places,
            ready: module.native.clone(),
            ready_calls: config.jit_ready_calls,
        },
    )
    .ok()
}

/// The code of [`Vm::make_native`], encoded.
#[cfg(feature = "jit")]
fn native_bytes(
    module: &CompiledModule,
    limits: bool,
    max_bytes: usize,
    order: &dyn Fn(&str) -> u32,
) -> Result<Option<nshs_mir::table::Bytes>> {
    let Some(mir) = &module.mir else {
        return Ok(None);
    };
    let failed = |e: &dyn std::fmt::Display| Error::Binary(format!("making native code: {e}"));
    let config = nshs_jit::ReadyConfig {
        limits,
        max_bytes,
        order,
        places: &module.bytecode.places,
    };
    let code = nshs_jit::make_ready(mir, config).map_err(|e| failed(&e))?;
    let mut bytes = Vec::new();
    nshs_mir::codec::encode(&code, &mut bytes).map_err(|e| failed(&e))?;
    Ok(Some(bytes.into()))
}

#[cfg(not(feature = "jit"))]
fn native_bytes(
    _: &CompiledModule,
    _: bool,
    _: usize,
    _: &dyn Fn(&str) -> u32,
) -> Result<Option<nshs_mir::table::Bytes>> {
    Ok(None)
}

#[cfg(not(feature = "jit"))]
fn compile_native(_: &CompiledModule, _: &VmConfig, _: &Option<OnCompiled>) -> Option<NativeCode> {
    None
}

impl Vm {
    /// Makes native code of the functions of `module` for machines like this
    /// one, which [`CompiledModule::to_bytes`] then writes too: loaded by the
    /// same build of nshs, with a [`VmConfig`] that has the same limits as
    /// this VM's, it takes no time to compile. `max_bytes`: about how much at
    /// most. When that is not enough for all, `order` says of a file whether
    /// its functions come first (the least), and of those that are alike in it
    /// small ones come before large ones.
    ///
    /// Where there is no JIT, it stays without.
    pub fn make_native(
        &self,
        module: &mut CompiledModule,
        max_bytes: usize,
        order: &dyn Fn(&str) -> u32,
    ) -> Result<()> {
        module.native = native_bytes(module, self.config.limits(), max_bytes, order)?;
        Ok(())
    }

    /// The native code of `module`, when this VM is to run it.
    pub(crate) fn native_code(&self, module: &CompiledModule) -> Result<Option<NativeCode>> {
        let required = self.config.exec_mode == ExecMode::Jit;
        if required && !jit_available() {
            return Err(Error::State(
                "ExecMode::Jit requested, but JIT compilation is unavailable on this platform or build"
                    .into(),
            ));
        }
        let wanted = match self.config.exec_mode {
            ExecMode::Interpreter => false,
            ExecMode::Auto => self.config.jit && jit_available(),
            ExecMode::Jit => true,
        };
        let code =
            (wanted.then(|| compile_native(module, &self.config, &self.on_compiled))).flatten();
        if required && code.is_none() {
            return Err(Error::State(
                "ExecMode::Jit requested, but module has no MIR or native compilation failed"
                    .into(),
            ));
        }
        Ok(code)
    }
}
