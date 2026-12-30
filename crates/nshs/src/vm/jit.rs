//! Native code: whether the platform allows it, and making it.

use crate::{
    runtime::native::NativeCode,
    vm::{CompiledModule, Error, ExecMode, OnCompiled, Result, Vm, VmConfig},
};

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
        *PROBE.get_or_init(crate::mem::can_run_code)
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
        .map(|f| f as crate::jit::Select<'_>);
    crate::jit::compile(
        module.mir.as_ref()?,
        &crate::interp::helper_table(),
        &crate::jit::Config {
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
) -> Result<Option<crate::mir::table::Bytes>> {
    let Some(mir) = &module.mir else {
        return Ok(None);
    };
    let failed = |e: &dyn std::fmt::Display| Error::Binary(format!("making native code: {e}"));
    let config = crate::jit::ReadyConfig {
        limits,
        max_bytes,
        order,
        places: &module.bytecode.places,
    };
    let code = crate::jit::make_ready(mir, config).map_err(|e| failed(&e))?;
    let mut bytes = Vec::new();
    crate::mir::codec::encode(&code, &mut bytes).map_err(|e| failed(&e))?;
    Ok(Some(bytes.into()))
}

#[cfg(not(feature = "jit"))]
fn native_bytes(
    _: &CompiledModule,
    _: bool,
    _: usize,
    _: &dyn Fn(&str) -> u32,
) -> Result<Option<crate::mir::table::Bytes>> {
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
