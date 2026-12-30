# Working on nshs

nshs is the TypeScript runtime for [NSH](https://github.com/longbridge/nsh): a type checker, compiler, interpreter,
JIT, garbage collector and standard library in Rust. The library crate is `ts-lite`, the command is `tsl`, and the
other crates start with `tsl-`. In the documents the project is "nshs"; `ts-lite` is only the crate.

Read [CONTRIBUTING.md](CONTRIBUTING.md) first, above all its scope, before you implement or review a change.

## Where things are

A program goes through the crates in this order:

| Crate | What it does |
|---|---|
| `tsl-syntax` | Parsing (with oxc), the AST, syntax transforms |
| `tsl-types`, `tsl-hir` | Type checking, the typed tree |
| `tsl-mir` | The intermediate representation and its optimizations |
| `tsl-bytecode`, `tsl-interp` | Bytecode and the interpreter |
| `tsl-jit` | Native code (Cranelift) |
| `tsl-js` | JavaScript output |
| `tsl-runtime`, `tsl-gc`, `tsl-mem`, `tsl-regex` | Values, the heap, regular expressions |
| `tsl-driver` | Puts the phases together; the built-ins, in TypeScript, are in its `prelude/` |
| `ts-lite` | The embedding API and the pure TypeScript modules |
| `tsl-native`, `tsl-abi`, `tsl-macros` | Modules written in Rust |
| `tsl-std-*` | Standard library modules on Rust |
| `tsl-cli`, `tsl-doc` | The `tsl` command, for developing and testing nshs (not released on its own); documentation output |
| `nsh-jsx` | NSH's JSX compiler as a syntax transform |

| Document | What |
|---|---|
| [design.md](docs/design.md) | How nshs works and why. Later sections of chapter 11 replace earlier decisions |
| [ts-differences.md](docs/ts-differences.md) | Every difference from TypeScript |
| [nsh-integration.md](docs/nsh-integration.md) | How NSH runs on nshs, its status and measurements |
| [benchmarks.md](docs/benchmarks.md) | Speed and memory compared with Go and QuickJS |
| [platforms.md](docs/platforms.md) | Packages, platforms and the web |
| [js-compat.md](docs/js-compat.md) | A withdrawn plan, kept as history. Do not follow it |

These are long: search for the section you need instead of reading them whole.

## Constraints

- Programs that `tsc --strict` accepts, written as NSH apps are, behave as in Node.js. Other differences are allowed
  only when they are listed in `ts-differences.md`.
- Static types are true at run time. Check a value where it enters typed code, not where it is used.
- Do not special-case standard library functions by name in the compiler.
- The interpreter and the JIT give the same results. A new operation is implemented and tested in both.
- No global state: several VMs run in one process.
- A value the garbage collector must see is rooted across anything that can allocate. Test such code with
  `gc_stress`.
- Dependencies go in `[workspace.dependencies]` when more than one crate uses them.
- All descriptive text is in English: documents, comments, diagnostics, commit messages, issues and pull requests.
  Other languages appear only as data, such as Unicode strings in tests. `design.md`, `ts-differences.md`,
  `platforms.md` and `js-compat.md` are still in Chinese until they are translated: write what you add in English.

## Verification

```sh
cargo test --workspace
cargo +nightly fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p ts-lite --no-default-features   # without the JIT, as on iOS
```

- Add a case to `tests/run`, `tests/check` or `tests/compat` for each change in behavior
  ([which one](CONTRIBUTING.md#tests)). Review what `TSL_BLESS=1` writes; never bless a result you cannot explain.
- Changes to hot paths need numbers from before and after ([Performance](CONTRIBUTING.md#performance)).
- Report what you could not check, such as another platform.

Commit subjects are `<area>: <What the change does>`, without `fix:` or `feat:`
([rules](CONTRIBUTING.md#commits-and-pull-requests)).
