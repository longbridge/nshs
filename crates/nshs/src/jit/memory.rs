//! Memory for generated code. Functions are compiled a few at a time, when
//! they turn out to be used often; those made later go on where the ones
//! before end, instead of on pages of their own.

use std::{
    io,
    sync::{Arc, Mutex, MutexGuard},
};

use cranelift_jit::{BranchProtection, JITMemoryKind, JITMemoryProvider, SystemMemoryProvider};
use cranelift_module::{ModuleError, ModuleResult};
use region::Protection;

/// Bytes mapped at a time (they take memory when code is written there).
const BLOCK: usize = 1 << 20;

/// The code of a [`crate::jit::Jit`], which its module writes there.
#[derive(Clone, Default)]
pub(crate) struct CodeMemory(Arc<Mutex<Code>>);

/// Blocks, of which only the last is written to.
#[derive(Default)]
struct Code(Vec<Block>);

struct Block {
    memory: region::Allocation,
    /// How much of it has code.
    used: usize,
    /// Where its pages start that may be written to now (up to where it is
    /// used they are not executable then).
    open: Option<usize>,
}

// SAFETY: it owns its mapping, which no thread has a claim to.
unsafe impl Send for Block {}

impl CodeMemory {
    /// What a module allocates from (`other`: what is not code).
    pub fn provider(&self) -> Box<dyn JITMemoryProvider + Send> {
        Box::new(Provider {
            code: self.clone(),
            other: SystemMemoryProvider::new(),
        })
    }

    /// Room for `size` bytes of code, to be written before
    /// [`CodeMemory::finish`].
    pub fn reserve(&self, size: usize, align: usize) -> Option<*mut u8> {
        self.lock().allocate(size, align).ok()
    }

    fn lock(&self) -> MutexGuard<'_, Code> {
        self.0.lock().expect("the code memory")
    }

    /// Makes what was written executable, and with it the code before it on
    /// the same page: to be called after writing any, also when that failed.
    pub fn finish(&self) -> Result<(), region::Error> {
        self.lock().finish()
    }
}

impl Code {
    fn allocate(&mut self, size: usize, align: usize) -> io::Result<*mut u8> {
        let fits = |b: &Block| b.used.next_multiple_of(align) + size <= b.memory.len();
        if !self.0.last().is_some_and(fits) {
            let memory = region::alloc(size.max(BLOCK), Protection::READ_WRITE);
            self.0.push(Block {
                memory: memory.map_err(io::Error::other)?,
                used: 0,
                open: Some(0),
            });
        }
        let block = self.0.last_mut().expect("a block");
        block.allocate(size, align).map_err(io::Error::other)
    }

    fn finish(&mut self) -> Result<(), region::Error> {
        self.0.iter_mut().try_for_each(Block::finish)
    }
}

impl Block {
    fn allocate(&mut self, size: usize, align: usize) -> Result<*mut u8, region::Error> {
        let base = self.memory.as_mut_ptr::<u8>();
        if self.open.is_none() {
            // (Only the page where the code before ends was not left open.)
            let page = region::page::size();
            let start = self.used / page * page;
            if self.used > start {
                // SAFETY: a page of the block; nothing runs there before
                // `finish`.
                unsafe { region::protect(base.add(start), page, Protection::READ_WRITE)? };
            }
            self.open = Some(start);
        }
        let at = self.used.next_multiple_of(align);
        self.used = at + size;
        // SAFETY: within the block.
        Ok(unsafe { base.add(at) })
    }

    fn finish(&mut self) -> Result<(), region::Error> {
        let Some(start) = self.open.take() else {
            return Ok(());
        };
        let len = self.used.next_multiple_of(region::page::size()) - start;
        if len > 0 {
            // SAFETY: pages of the block with code, which nothing writes to
            // any more.
            unsafe {
                let at = self.memory.as_ptr::<u8>().add(start);
                crate::mem::code_written(at, len);
                region::protect(at, len, Protection::READ_EXECUTE)?;
            }
        }
        Ok(())
    }
}

struct Provider {
    code: CodeMemory,
    other: SystemMemoryProvider,
}

impl JITMemoryProvider for Provider {
    fn allocate(&mut self, size: usize, align: u64, kind: JITMemoryKind) -> io::Result<*mut u8> {
        match kind {
            JITMemoryKind::Executable => self.code.lock().allocate(size, align as usize),
            _ => self.other.allocate(size, align, kind),
        }
    }

    unsafe fn free_memory(&mut self) {
        *self.code.lock() = Code::default();
        // SAFETY: guaranteed by the caller.
        unsafe { self.other.free_memory() };
    }

    fn finalize(&mut self, branch_protection: BranchProtection) -> ModuleResult<()> {
        self.other.finalize(branch_protection)?;
        self.code.finish().map_err(|e| {
            ModuleError::Backend(anyhow::Error::new(e).context("making code executable"))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A function that returns `n`.
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    fn returning(n: u16) -> Vec<u8> {
        if cfg!(target_arch = "aarch64") {
            // movz w0, #n; ret
            let code = [0x5280_0000 | u32::from(n) << 5, 0xd65f_03c0];
            code.iter().flat_map(|c| c.to_le_bytes()).collect()
        } else {
            // mov eax, n; ret
            let mut code = vec![0xb8];
            code.extend(u32::from(n).to_le_bytes());
            code.push(0xc3);
            code
        }
    }

    #[test]
    #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
    #[allow(
        clippy::redundant_closure,
        reason = "the closure is needed before Rust 1.101: an `extern \"C\" fn` is not `FnOnce` on 1.100"
    )]
    fn code_written_over_other_code_runs() {
        let page = region::page::size();
        let mut memory = region::alloc(page, Protection::READ_WRITE).unwrap();
        let at = memory.as_mut_ptr::<u8>();
        for n in 0..2000 {
            let code = returning(n);
            // SAFETY: code in a page of its own, that no other thread runs
            // while it is written.
            let (here, there) = unsafe {
                region::protect(at, page, Protection::READ_WRITE).unwrap();
                at.copy_from_nonoverlapping(code.as_ptr(), code.len());
                crate::mem::code_written(at, code.len());
                region::protect(at, page, Protection::READ_EXECUTE).unwrap();
                let f: extern "C" fn() -> u32 = std::mem::transmute(at);
                (f(), std::thread::spawn(move || f()).join().unwrap())
            };
            assert_eq!((here, there), (u32::from(n), u32::from(n)));
        }
    }

    #[test]
    fn code_goes_on_where_the_code_before_ends() {
        let memory = CodeMemory::default();
        let mut provider = memory.provider();
        let mut allocate = |size| {
            let at = provider.allocate(size, 16, JITMemoryKind::Executable);
            let at = at.unwrap();
            // SAFETY: just allocated.
            unsafe { at.write_bytes(1, size) };
            at
        };
        let first = allocate(100);
        memory.finish().unwrap();
        let second = allocate(100);
        assert_eq!(second.addr() - first.addr(), 112);
        // Larger than a block, and one after it.
        let large = allocate(BLOCK + 5);
        let after = allocate(BLOCK / 2);
        memory.finish().unwrap();
        memory.finish().unwrap();
        for (at, len) in [(first, 100), (second, 100), (large, BLOCK + 5), (after, 9)] {
            let info = region::query(at).unwrap();
            assert_eq!(info.protection(), Protection::READ_EXECUTE);
            // SAFETY: as above.
            assert_eq!(unsafe { at.add(len - 1).read() }, 1);
        }
        // SAFETY: nothing uses the code.
        unsafe { provider.free_memory() };
    }
}
