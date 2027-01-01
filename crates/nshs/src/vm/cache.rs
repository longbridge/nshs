//! Compiled modules kept on disk between runs ([`Vm::load_cached`]).

use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU32, Ordering},
        Arc, Mutex,
    },
};

use crate::{
    mir::table::Bytes,
    vm::{CompiledModule, Input, Inputs, LoadTimings, Result, Vm},
};

const MAGIC: &[u8; 8] = b"NSHSCAC3";

/// A 128-bit hash of what a cached module depends on.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Hash(u128);

impl Hash {
    fn new() -> Self {
        Self(0x6c62_272e_07bb_0142_62b8_2175_6295_c58d)
    }

    /// Adds `bytes`, their length first (so that parts do not run together).
    fn add(&mut self, bytes: &[u8]) {
        self.feed(&(bytes.len() as u64).to_le_bytes());
        self.feed(bytes);
    }

    fn feed(&mut self, bytes: &[u8]) {
        // (By words, and of long texts four at a time: a compiled module has
        // tens of megabytes, and a processor multiplies several at once.)
        let (blocks, rest) = bytes.as_chunks::<32>();
        if !blocks.is_empty() {
            let mut lanes = [0, 1, 2, 3].map(|i| Self(self.0 ^ i));
            for b in blocks {
                for (lane, w) in lanes.iter_mut().zip(b.as_chunks::<8>().0) {
                    lane.mix(u64::from_le_bytes(*w));
                }
            }
            for lane in lanes {
                self.mix(lane.0 as u64);
                self.mix((lane.0 >> 64) as u64);
            }
        }
        let (words, rest) = rest.as_chunks::<8>();
        for w in words {
            self.mix(u64::from_le_bytes(*w));
        }
        for &b in rest {
            self.mix(b.into());
        }
    }

    fn mix(&mut self, x: u64) {
        self.0 = (self.0 ^ u128::from(x)).wrapping_mul(0x0100_0000_0000_0000_0000_013b);
        self.0 ^= self.0 >> 64;
    }

    fn of(bytes: &[u8]) -> Self {
        let mut h = Self::new();
        h.add(bytes);
        h
    }
}

/// The running program, by its file: another build compiles differently.
fn program() -> Vec<u8> {
    let Ok(path) = std::env::current_exe() else {
        return Vec::new();
    };
    let mut out = path.to_string_lossy().into_owned().into_bytes();
    if let Ok(meta) = std::fs::metadata(&path) {
        out.extend(meta.len().to_le_bytes());
        if let Some(t) = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        {
            out.extend(t.as_nanos().to_le_bytes());
        }
    }
    out
}

/// The parts of a cache file, read from the front.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn number(&mut self) -> Option<usize> {
        let b = self.take(4)?;
        Some(u32::from_le_bytes(b.try_into().ok()?) as usize)
    }
    fn text(&mut self) -> Option<&'a str> {
        let n = self.number()?;
        std::str::from_utf8(self.take(n)?).ok()
    }
    fn hash(&mut self) -> Option<Hash> {
        Some(Hash(u128::from_le_bytes(self.take(16)?.try_into().ok()?)))
    }
}

fn put_text(out: &mut Vec<u8>, text: &str) {
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(text.as_bytes());
}

impl Vm {
    /// Like [`Vm::load`], through [`Vm::compile_cached`]. Returns whether
    /// the module came from the cache.
    pub fn load_cached(
        &mut self,
        name: &str,
        source: &str,
        dir: &Path,
        options: &str,
    ) -> Result<bool> {
        let start = std::time::Instant::now();
        let (module, cached) = self.compile_cached(name, source, dir, options)?;
        let took = start.elapsed();
        let timings = if cached {
            LoadTimings {
                decode: took,
                ..LoadTimings::default()
            }
        } else {
            LoadTimings {
                compile: took,
                ..LoadTimings::default()
            }
        };
        self.load_compiled_inner(module, timings, &[])
            .map(|()| cached)
    }

    /// Like [`Vm::compile`], keeping the compiled module in directory
    /// `dir`: the next time the same module is taken from there, as long as
    /// nothing it was compiled from changed (`source`, the files it
    /// imports, the modules and host functions registered, and the program
    /// itself, whose nshs may be another). Returns whether it was.
    ///
    /// `options` tells apart what nshs cannot see into: the settings of
    /// the project's transforms, for one. The files in `dir` are trusted as
    /// those given to [`Vm::load_bytes`] are. A cache that cannot be read
    /// or written is no error: the module is compiled.
    ///
    /// The compiler's warnings ([`Vm::warnings`]) are not kept.
    pub fn compile_cached(
        &mut self,
        name: &str,
        source: &str,
        dir: &Path,
        options: &str,
    ) -> Result<(CompiledModule, bool)> {
        let key = self.cache_key(name, source, options);
        let file = {
            let mut h = Hash::new();
            h.add(name.as_bytes());
            h.add(options.as_bytes());
            dir.join(format!("{:032x}.nshscache", h.0))
        };
        if let Some(module) = self.kept_module(&file, key) {
            return Ok((module, true));
        }
        let inputs = Arc::new(Mutex::new(Vec::new()));
        let given = std::mem::replace(&mut self.project.inputs, Inputs(Some(inputs.clone())));
        let compiled = self.compile(name, source);
        self.project.inputs = given;
        let mut module = compiled?;
        let inputs = std::mem::take(&mut *inputs.lock().expect("the inputs"));
        // (The embedder's own list.)
        if let Some(list) = &self.project.inputs.0 {
            list.lock().expect("the inputs").extend(inputs.clone());
        }
        // (Best effort: see above.)
        if write(&file, key, inputs, &module).is_ok() {
            // (The one in the file takes less memory.)
            if let Some(kept) = self.kept_module(&file, key) {
                let warnings = std::mem::take(&mut module.warnings);
                module = CompiledModule { warnings, ..kept };
            }
        }
        Ok((module, false))
    }

    /// What a cached module depends on besides the files read.
    fn cache_key(&self, name: &str, source: &str, options: &str) -> Hash {
        let mut h = Hash::new();
        h.add(&program());
        for part in [name, source, options] {
            h.add(part.as_bytes());
        }
        for (_, f) in self.sources.iter() {
            h.add(f.name.as_bytes());
            h.add(f.text.as_bytes());
        }
        let p = &self.project;
        let settings = (
            &p.paths,
            &p.global_files,
            &p.web_modules,
            &p.jsx_import_source,
            p.skip_lib_check,
        );
        h.add(format!("{settings:?}").as_bytes());
        h.add(&crate::vm::binary::host_sig_hash(&self.host_sigs).to_le_bytes());
        // (Which modules may import them is not in the hash above.)
        for sig in &self.host_sigs {
            h.add(format!("{:?}", sig.allowed_importers).as_bytes());
        }
        h
    }

    /// The module in cache file `bytes`, if it is the one `key` names and
    /// the files it was compiled from are as they were.
    fn kept_module(&self, file: &Path, key: Hash) -> Option<CompiledModule> {
        // SAFETY: nothing changes a file of the cache that is in place
        // ([`write`] puts another there); the directory is trusted.
        let bytes = unsafe { map_file(file) }.ok()?;
        self.cached_module(&bytes, key)
    }

    fn cached_module(&self, bytes: &Bytes, key: Hash) -> Option<CompiledModule> {
        let mut r = Reader(bytes);
        if r.take(8)? != MAGIC || r.hash()? != key {
            return None;
        }
        for _ in 0..r.number()? {
            if Path::new(r.text()?).is_file() {
                return None;
            }
        }
        for _ in 0..r.number()? {
            let path = r.text()?;
            let was = r.hash()?;
            let given = self.project.file_modules.0.as_ref().and_then(|f| f(path));
            let text = match given {
                Some(text) => text,
                None => std::fs::read_to_string(path).ok()?,
            };
            if Hash::of(text.as_bytes()) != was {
                return None;
            }
        }
        // (Whole: a file cut short does not decode as another module.)
        let hash = r.hash()?;
        r.take(padding(bytes.len() - r.0.len()))?;
        (Hash::of(r.0) == hash).then_some(())?;
        let module = bytes.slice(bytes.len() - r.0.len()..bytes.len());
        self.decode(&module).ok()
    }
}

/// The bytes of `file`, which are not in memory of the process's own: the
/// system reads those that are used, and can drop them again.
///
/// # Safety
///
/// Nothing may write to the file or shorten it as long as the bytes are used
/// (another can take its place).
pub unsafe fn map_file(file: &Path) -> std::io::Result<Bytes> {
    #[cfg(not(target_family = "wasm"))]
    {
        let file = std::fs::File::open(file)?;
        if file.metadata()?.len() == 0 {
            return Ok(Bytes::from(Vec::new()));
        }
        // SAFETY: guaranteed by the caller.
        let bytes = unsafe { memmap2::Mmap::map(&file) }?;
        // SAFETY: a mapping stays where it is.
        Ok(unsafe { Bytes::of(bytes) })
    }
    #[cfg(target_family = "wasm")]
    std::fs::read(file).map(Bytes::from)
}

/// The bytes left free before the module that `at` bytes come before: it is
/// aligned in the file.
fn padding(at: usize) -> usize {
    at.wrapping_neg() % 16
}

fn write(
    file: &PathBuf,
    key: Hash,
    inputs: Vec<Input>,
    module: &CompiledModule,
) -> std::io::Result<()> {
    let mut missing: Vec<String> = Vec::new();
    let mut read = Vec::new();
    for input in inputs {
        match input {
            Input::Missing(path) => missing.push(path),
            Input::Read(path, text) => read.push((path, Hash::of(text.as_bytes()))),
        }
    }
    missing.sort();
    missing.dedup();
    let mut out = MAGIC.to_vec();
    out.extend(key.0.to_le_bytes());
    out.extend((missing.len() as u32).to_le_bytes());
    for path in &missing {
        put_text(&mut out, path);
    }
    out.extend((read.len() as u32).to_le_bytes());
    for (path, hash) in &read {
        put_text(&mut out, path);
        out.extend(hash.0.to_le_bytes());
    }
    let bytes = module.to_bytes().map_err(std::io::Error::other)?;
    out.extend(Hash::of(&bytes).0.to_le_bytes());
    out.resize(out.len() + padding(out.len()), 0);
    out.extend(bytes);
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // Written whole, then put in place: another process or thread may read
    // it, or write it too.
    static WRITES: AtomicU32 = AtomicU32::new(0);
    let n = WRITES.fetch_add(1, Ordering::Relaxed);
    let temp = file.with_extension(format!("{}-{n}.tmp", std::process::id()));
    std::fs::write(&temp, out)?;
    std::fs::rename(&temp, file).inspect_err(|_| {
        let _ = std::fs::remove_file(&temp);
    })
}
