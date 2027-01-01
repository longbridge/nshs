# nsh integration

How nsh runs on nshs, what differs from nsh on QuickJS, and what is left.
Remove an entry when it no longer holds.

## Where things are

- nshs side: `main`, the one crate `nshs` (with its macros, `nshs-macros`).
- nsh side: branch `nshs-integration` (worktree `.worktree/tsl-integration`):
  - `crates/nsh-nshs`: the runtime. TypeScript in `runtime/`, Rust in `src/`;
    `src/lib.rs` compiles the app with nshs and `NshJsx` and turns what the
    runtime asks for into `nsh_core::Op`s. `src/jsx` is nsh's JSX compiler as
    an nshs syntax transform.
  - `crates/nsh-intl`: ICU4X's `Intl`, shared by both VMs.
  - `crates/nsh-engine`: features `js-core` (QuickJS) and `nshs`; with both,
    `Script` is an enum and a bundle says which VM runs it. The commands and
    the development hosts always have both; a packaged app has the runner of
    its engine alone.
  - nsh takes nshs from crates.io, or from a commit of `main` while what it
    needs is not published (`nshs` in the root `Cargo.toml`).
- Tests:
  - `cargo test -p nsh-nshs`: the runtime alone, and nsh's examples.
  - `NSH_TEST_VM=nshs cargo test -p nsh-engine --features nshs --test engine`:
    nsh's own engine tests on nshs (without the variable, on QuickJS).
  - `cargo test -p nsh-engine --no-default-features --features nshs --test nshs`:
    an engine with nshs only.
  - `nsh test --nshs` in `examples/gallery`: the gallery's tests.

## Status (2027-01-01)

| Checked | Result |
| --- | --- |
| nsh's engine tests | 703 of 704 on QuickJS, 689 on nshs (below) |
| The gallery's tests (`nsh test --nshs`) | 688 of 688, as on QuickJS |
| nsh's compatibility scripts | the 18 apps |
| `examples/*` | all start; `extra`'s tests (Rust crates of its own) pass |
| Counter's test on macOS, GPUI, the terminal, an iOS simulator, an Android emulator | pass |
| Hot updates on macOS, iOS and Android | 0.4 s for counter, 6 s for the gallery |

The engine tests that fail came with nsh's `main` on 2026-12-31:

- One fails on both: it expects the calendar of another month than January.
- The apps of 9 are not correct TypeScript, which nshs reports: an attribute
  given twice, variables and parameters without a type, a property only one
  member of a union has.
- 5 are for what nsh's runtime for nshs does not have yet:
  `setSupportedOrientations` (nsh #8825), ending the presses inside a
  responder (#9006), measuring a row whose render function throws (#9135, 2
  tests) and releasing the keys of `captureKeys` (#9332). One of
  `nsh-testing`'s 145 waits for #8972.

Some of the `shader` tests fail when 6 run at a time, and pass alone: nshs
compiles each app first.

The commands take `--nshs`, for what they do on QuickJS:

| Command | nshs |
| --- | --- |
| `nsh run`, `nsh dev` | every target, with hot updates that keep the app's state, extensions (`--extension`), and apps with Rust crates of their own |
| `nsh test` | the test files and the apps they open are on nshs; every target, `--trace`, `--coverage`, `--attach` |
| `nsh package` | macOS, Windows, Linux, iOS, Android, the terminal; the compiled program in place of the bytecode |
| `nsh publish` | extensions and updates of an app sent over the air |
| `--target web` | type-checked by nshs, then JavaScript for the browser's engine |

What differs is nshs's language: [ts-differences.md](ts-differences.md).

Linux (Ubuntu, arm64, in a VM): the engine's 643 tests and the gallery's 597
pass on nshs.

The browser: the gallery's package is the same with and without `--nshs`,
byte for byte (what runs there is the browser's engine). Of its 597 tests
486 pass in Chromium with `--target web`; the other 111 fail on QuickJS as
well: steps nsh does not have in a browser (`audio()`, `dragAndHold`,
`clock.pause`, `platform`), and a few that fail now and then on either VM.

Not checked: Windows beyond its types (`cargo check`). On iOS there is no
JIT: nshs interprets.

What an import names is found as nsh's bundler finds it (`src/resolve.rs`):
`"resolve"` of `nsh.json` (`alias`, `conditions`), the TSX that `nsh.lock`
exports, `paths` of `tsconfig.json`, `node_modules`.

Not supported: a package that ships only JavaScript, and `.js` / `.jsx`
modules of an app. nshs compiles TypeScript, so what an app imports must have
its `.ts` / `.tsx` sources.

## Compile time (the gallery)

The gallery (`examples/gallery`, ~240 files with the runtime) once took
780 s from start to its first frame on a debug build. Now, on an Apple M4:

| | Debug build of nsh | Release |
| --- | --- | --- |
| First start: compile | 4.0 s | 3.7 s |
| Later starts: read the compiled module | 0.09 s | 0.07 s |
| Top level | 0.09 s | 0.09 s |

**This is no longer so** (2026-12-31): the gallery with the runtime has 9,907
items (5,723 then), and the first compile takes 7.7 s with a debug build of nsh
(2027-01-01; a release was last measured before the type checker copied less,
with 8.2 s). It took 37 s with a debug build before tuples were all
arrays (which ended the second check) and instances of generic classes no code
uses as one another were used by the names of their members (`types/views.rs`),
21 s before the analyses kept their sets in one piece and passes ran on several
threads.

`malloc` and `free` took nearly 30% of the time before the two changes below:
with macOS's nano zone (`MallocNanoZone=1`) it was a fifth less, so a faster
global allocator in nsh would help. The passes over the MIR use their tables
again for one function after another (`par::map_mut_with`, `mir/small.rs`),
which took 9% off the processor time (14.8 s to 13.4 s) but 3% off the wait
(9.5 s to 9.2 s, medians of four): they run on several threads. What the start
waits for is mostly the type checker, which runs on one thread: about half of
it. It no longer copies what it only looks at (names, the parameters of
function types, the members of interfaces resolved before, chains without
`globalThis`), which took 10% off the wait (9.2 s to 8.2 s) and 12% off the
instructions. What it still allocates is spread thinly: no function has 1% of
the time.

The tables of the interfaces' methods (`types/iface/itable.rs`) were made twice
in full, as making them may find more interfaces to use. Now the second time
keeps those of the classes that match an interface, unless it was opened since
(`NSHS_VERIFY_ITABLES` makes them again and compares). Whether an interface is
used as another is only tried for those with the members it requires, and the
structure of a type is found with one read for the first 131,072 types. Together
this took 6% off the wait (8.2 s to 7.7 s) and off the instructions. What is
left of it is mostly matching the classes with the interfaces.

The tables themselves (`bytecode/dispatch.rs`) took a quarter of the compiled
module: 338,554 of them, for which an index had 1.44 million slots. Their
contents are only 41,034 different ones, now each kept once. And 485 classes
match the same 382 interfaces, whose numbers were spread over nearly all 3,332,
so that each class took almost that many slots of its own: an interface now has
a place in the index apart from its number, next to those the same classes
match. That leaves 0.41 million slots, found in about a quarter of the time. The
compiled module went from 103.5 MB to 84.1 MB, the peak of memory while compiling
from 980 MB to 940 MB, and the instructions down by 2% (the wait by 1%, 7.7 s to
7.6 s). Native code knows the place when it is made; the interpreter reads it
at each access through an interface, 2% of a loop that does nothing else.

(nshs is optimized in both.) `da0d8ce` took 163.6 s and `76303d1` 7.0 s
on a debug build. (3.3 s and 3.0 s before the value-flow analysis, see
"Performance against QuickJS", which takes 0.5 s.) A change to a source
compiles everything again.

**The compiled module is kept** (`Vm::load_cached`, `nshs/src/cache.rs`)
in the app's cache directory, one file an app: taken as long as the sources,
the files a changed import would now find, the registered modules and host
functions and the program itself are the same. A file that does not read is
compiled again.

What made 7 s into 3.3 s:

- **A class is matched with an interface from its rarest member**: of what
  the interface requires, the member the fewest classes have gives the
  candidates (3.3 million trials for 13,000 matches before;
  `NSHS_VERIFY_ITABLES` checks that no other class matches).
- **Statement lists of the AST are shared**, not copied, and module names
  are linked again only after one was declared.
- **Cast targets by type** and the classes that extend one: indexes.
- **Passes over a function without loops** make one round, and the loop
  passes skip it; liveness keeps what a block reads and writes instead of
  going through its instructions each round; the register allocator's
  interference is one block of bits.
- **Bytecode is decoded on several threads**, and unreachable functions,
  constants and names are dropped or packed before it is written.

What made 163.6 s into 7 s:

- **nshs and Cranelift are optimized in nsh's debug builds**
  (`[profile.dev.package.*]` in nsh's `Cargo.toml`, as QuickJS is): most of
  it, 163.6 s to 28 s alone. A new nshs crate needs its entry there.
- **One check instead of two**: a program of more than 2,000 items
  (`LARGE_MODULE`; the gallery has 5,723) is checked again for literal
  layouts only when constants do not convert without them, and the
  gallery's all do since properties of a value or a function (`Live<T>`)
  are read through adapters (`value_or_fn`).
- **Matching classes with interfaces** looks only at the members a class
  has, compares each pair of field types once (`field_fits`) and formats no
  messages: 0.8 s.
- **Itables are packed rows** (an offset by class and interface, then the
  methods), not classes × interfaces × the most methods, which took
  gigabytes.
- **Passes on several threads** (`mir::par`): the MIR passes that change
  one function, inlining and register allocation. What they compile does
  not depend on the threads (`threads_do_not_change_the_program`).
- **Types are looked at without copying them** (`Ty::kind_ref`), and the
  compiler's maps hash with rustc-hash (`diagnostics::map`).

The earlier fixes, to algorithms:

- **Only the chosen check is finished**: `check` ran up to three passes
  (literal layouts, below) and finished each one (interfaces, itables).
- **Indexes instead of scans**: an interface by its type, the classes with
  a field of a name, cast targets, constants, the members of interfaces
  shared (`Rc`) and not copied.
- **Lambdas checked once more in a context** keep a clean speculative
  result (warnings carried over), and trial results are reused when the
  retry has the same signature. Speculation nested through JSX's component
  thunks had multiplied the copies.
- **Interfaces opened by one another**: pairs whose required properties
  are missing are not tried (`NSHS_VERIFY_KINDS` tries them all).
- **Itables of interfaces of optional members** (the props of a
  component): a class is matched on the methods it must have and those
  it has a member for, by a set of its member names
  (`NSHS_VERIFY_ITABLES` checks against the full match); the getter of an
  omitted optional method is one shared thunk returning `undefined`, not
  one per class (it was 118,000 one-instruction functions).
- **Inlining** keeps the known values of a function across rounds
  (`NSHS_VERIFY_KNOWN` recomputes them).
- **Register allocation** no longer adds every pair live at each block's
  entry (implied by the definitions' edges, except at the function's).
- **Functions nothing calls are stripped** after lowering
  (`strip_unreachable_functions`: from the start, the exports, the
  adapters, the methods of classes with objects).
- **Spreading a `Record` that may be `null` / `undefined`** is supported:
  its lack made the check with literal layouts fail and a third pass run.

Tools: `NSHS_TIMINGS=1` prints each phase's time with its parts, the
slowest functions, the functions by name and by place, and the errors
that make `check` run again; `NSHS_TRACE_SPAN=<file>:<start>` prints how a
closure came to be checked; `NSHS_WHO_REFS=<file>:<line>` what refers to
the functions declared there. One example's start, without a window:
`NSHS_TIMINGS=1 RUST_LOG=nsh_nshs=info NSH_EXAMPLE=gallery/App.tsx cargo test
-p nsh-nshs --test examples one -- --ignored --nocapture` (`RUST_LOG=info`
has Cranelift log hundreds of thousands of lines). On macOS samply profiles
it.

Debt:

- **A changed source compiles everything**: 3 s for the gallery at each
  save. What is left has no single slow part (check 2 s of 3.3); the next
  step is to keep the check of unchanged modules.
- **A later start still takes 0.23 s in the engine** (QuickJS: 0.04):
  besides reading and top level, hashing the sources and making the UI
  sets' modules. The published app could carry the compiled module.
- **Generics are monomorphized**, each instance checked and compiled again
  (`Segmented<T>` 61 times for 61 unions of string literals; `Promise`'s
  methods 2,637 functions). Sharing instances of the same representation
  (Go's GC shapes, a dictionary for what depends on `T`) would need the
  checker to check a body with its type parameters, as tsc does; not
  done for now.
- **Literal layouts check a program twice**: an object literal constant
  used as an interface it lacks optional fields of is created in that
  interface's layout, decided by a second whole check (a third when the
  second adds errors, a fourth without layouts). A large program skips it
  when it can: its constants then have such properties read by name, which
  is slower at run time, and one constant that does not convert brings the
  second check back (3 s for the gallery).
- **A lambda checked in context keeps warnings**: before, warnings made it
  fall back to the plain context.
- The JSX transform gives the lambdas it makes the span of their
  element, so per-span statistics count different lambdas together.
- The backend has 1.6 million MIR instructions to go through, most of them
  in lambdas of the JSX output (27,600). Lowering and code generation are
  on one thread, sharing their strings and constants.
- `itable_index` and the rows' offsets are classes × interfaces (~37 MB
  each for the gallery).

### Absent optional properties (nshs `da0d8ce`, `76303d1`)

Objects lacking an interface's optional properties (or holding them in a narrower representation:
`number` for `number | null | undefined`, literals, nested objects that
convert, literal arrays) convert to it directly. Their itables mark such
fields `ABSENT_FIELD` (size 0 in bytecode), so reads and writes go by name
through the dynamic area. Absent optional accessor properties get shared
by-name getter / setter thunks. Interfaces of optional properties only
match classes sharing a member name, or empty classes (TS weak types).
Tests: `tests/run/types/absent_optional_*.ts`; probes in
`E:/tmp-build/probe/`.

A property of one function type or values (`boolean | (() => boolean)`,
`Live<T>`) that an object holds in another type (`() => boolean`) is read
by name and adapted, like the function properties of open interfaces
(`read_by_adapter`, `hir::Iface::field_adapters`;
`tests/run/types/value_or_function_by_name.ts`).

- The whole test suite passes on `76303d1` (macOS), fmt and clippy are
  clean, and `NSHS_VERIFY_ITABLES` finds no difference on the gallery.
- Debt: props interfaces share common names (`style`, `accessibility*`, …),
  so nearly every class still matches each of them: 68,782 itables with 2.6
  million entries. Matching only the classes whose objects are converted to
  the interface (recorded at the conversion) would be precise.
- Debt: a function read through an adapter is a new closure at each read, so
  `o.selected === o.selected` is `false` (node: `true`) for an `o` read by
  name.
- Debt: writing through an interface a value the class field cannot hold
  throws a `TypeError` (node writes it). Examples: `"big"` into a
  `"small"` field, a `Motion` into a field of type `{ duration: number }`.
- Debt: a by-name getter whose type has object types that were not
  registered before itables are built returns `undefined`
  (`cast_ifaces_known`).
- The literal-layout machinery (`note_literal_layout`, passes 2–4) stays
  for small programs, where the layouts make reads faster, and for
  constants that do not convert otherwise.

## Performance against QuickJS (macOS)

Measured 2026-12-30 on an Apple M4: release `nsh-macos-host` (LTO), once with
`js` and once with `nshs`, in turns, `--headless`, while everything else on the
machine used less than 2.2 of its 10 cores. Both load what was built
beforehand, as a released app does: QuickJS bytecode (`nsh build --release`),
nshs a package with native code (`--bundle x.nshc`). Medians. Every script
workload printed the same results on both.

The aim: UI work no slower than on QuickJS (most of it is the core's, the same
on both), computation, scenes with much script and memory clearly ahead.

Launch, from the start of the engine to the first frame (20 pairs; the
difference is the median of the pairs' and its 95% interval):

| | QuickJS | nshs | Difference |
| --- | --- | --- | --- |
| Counter | 6.97 ms | 6.95 ms | -0.04 (-0.21 to +0.06) |
| Tasks | 7.07 ms | 6.97 ms | 0.00 (-0.17 to +0.32) |
| Hopper | 10.38 ms | 10.15 ms | -0.25 (-0.52 to -0.03) |
| Gallery | 45.4 ms | 43.2 ms | -2.6 (-3.2 to -2.0) |

(The trace's `eval` is not comparable: nshs's has the making of the VM in
it, QuickJS's has not.)

Memory: the footprint, what the process has written to, and the resident
memory, which has the pages it only read too (of the package, mapped from its
file):

| | QuickJS | nshs |
| --- | --- | --- |
| Memory app, started | 13 / 66 MB | 13 / 68 MB |
| 200,000 objects held | 86 / 140 MB | 43 / 99 MB |
| then released | 19 / 92 MB | 15 / 71 MB |
| 3,000 rows shown | 115 / 210 MB | 85 / 166 MB |
| then removed | 81 / 194 MB | 54 / 153 MB |
| 1,000 rows replaced 60 times | 319 / 693 MB | 251 / 666 MB |
| Host binary | 63 MB | 81 MB |

The footprint of an app over its first 40 seconds (it changes all the time, so
one reading says little):

| | QuickJS | nshs |
| --- | --- | --- |
| Counter, mean | 13.3 MB | 13.6 MB |
| Hopper, mean | 52 MB | 52 MB |
| Gallery, mean / highest | 79.8 / 90.6 MB | 72.7 / 84.7 MB |
| Gallery after 1, 2, 3, 5, 8 s | 60, 65, 67, 70, 74 MB | 63, 71, 63, 72, 76 MB |

What starting took is given back after 2 seconds at the latest
(`IDLE_GC_LONGEST_STARTING` in nsh-engine). Resident memory stays higher in
apps that hold little: 2 MB in counter, in the gallery 11 MB of its package.

nshs from sources, in development (measured 2026-12-28, launch of the
process included): from its cache counter 86 ms, tasks 82 ms, hopper 96 ms,
gallery 147 ms; the first start, which compiles, 341, 429, 580 and 4,766 ms.

Engine time of one update of a list (`<Each>`, a row is a view with two
texts). These vary a lot from run to run; the lowest and highest are given:

| | QuickJS | nshs |
| --- | --- | --- |
| Create 1,000 rows | 45.7 ms (40-56) | 49.2 ms (40-58) |
| Change a text in every row | 9.4 ms (7.4-10.2) | 9.0 ms (6.9-9.8) |
| Select a row (every row reads the signal) | 8.4 ms (4.6-12) | 6.9 ms (3.2-9.1) |
| Swap two rows | 2.7 ms (1.1-3.5) | 2.5 ms (0.9-4.6) |
| Append 100 rows | 10.9 ms (6.8-17) | 11.6 ms (7.6-16) |
| Remove all rows | 19.8 ms (14-28) | 2.8 ms (1.2-4.3) |

(Removed nodes are let go of when the garbage collector finds them, so some of
the work of a removal is part of the next creation.)

Script and whole engine turn per frame, 240 frames each (animations: 15
starts):

| | QuickJS script p50 | nshs | QuickJS turn p50 / p95 | nshs |
| --- | --- | --- | --- | --- |
| Canvas redrawn | 0.17 ms | 0.07 ms | 0.18 / 0.22 ms | 0.08 / 0.12 ms |
| Scrolled `<Each>` | 0.01 ms | 0.01 ms | 0.14 / 0.25 ms | 0.12 / 0.23 ms |
| Board of changing numbers | 0.10 ms | 0.06 ms | 0.64 / 0.92 ms | 0.61 / 0.89 ms |
| Search as typed | 1.34 ms | 0.80 ms | 1.67 / 1.96 ms | 1.15 / 1.40 ms |
| Streamed Markdown | 0.01 ms | 0.01 ms | 0.15 / 0.34 ms | 0.15 / 0.38 ms |
| `<List>` of 100,000, scrolled | 0.00 ms | 0.00 ms | 0.14 / 0.35 ms | 0.14 / 0.26 ms |
| `<List>` of 100,000, jumping | 0.00 ms | 0.00 ms | 2.33 / 4.39 ms | 2.39 / 4.33 ms |
| Starting 200 animations | 0.11 ms | 0.09 ms | 0.15 / 0.18 ms | 0.12 / 0.16 ms |

Script alone, the first call and the median of the calls (measured 2027-01-01,
with nshs `fa0ab86` from sources: there the first calls run before their native
code is made, which a package has; from one, `RegExp.exec`, for example, took
4.14 ms and errors 0.90 ms at first on 2026-12-30):

| | QuickJS first | nshs | QuickJS median | nshs |
| --- | --- | --- | --- | --- |
| `fib(30)` | 87.0 ms | 12.9 ms | 53.3 ms | 6.38 ms |
| Methods and fields of objects | 28.1 ms | 1.38 ms | 27.4 ms | 0.57 ms |
| Loops over a matrix | 64.3 ms | 7.53 ms | 63.8 ms | 6.17 ms |
| Array `map` / `filter` / `reduce` / `sort` | 25.5 ms | 11.6 ms | 25.1 ms | 5.18 ms |
| Allocating trees | 14.6 ms | 1.40 ms | 13.7 ms | 0.96 ms |
| Closures | 16.9 ms | 4.16 ms | 16.1 ms | 3.75 ms |
| `Map` with string keys | 11.7 ms | 7.21 ms | 10.9 ms | 3.19 ms |
| String concatenation | 11.4 ms | 3.13 ms | 10.7 ms | 2.69 ms |
| Splitting and joining text | 11.1 ms | 4.42 ms | 10.4 ms | 3.38 ms |
| Sorting objects | 11.9 ms | 10.2 ms | 8.35 ms | 3.62 ms |
| Grouping | 10.3 ms | 5.44 ms | 8.34 ms | 2.97 ms |
| Immutable updates (spread) | 18.2 ms | 7.79 ms | 6.83 ms | 2.13 ms |
| `JSON.stringify` and `parse` | 4.49 ms | 1.40 ms | 3.81 ms | 1.13 ms |
| `RegExp.exec` | 4.50 ms | 4.73 ms | 4.06 ms | 3.00 ms |
| Generators | 3.69 ms | 1.95 ms | 3.33 ms | 0.60 ms |
| `await` | 6.06 ms | 2.44 ms | 5.22 ms | 0.34 ms |
| Errors thrown and caught | 1.28 ms | 2.40 ms | 1.21 ms | 0.51 ms |
| 1,000 computeds of one signal, 200 writes | 25.5 ms | 23.9 ms | 16.3 ms | 8.11 ms |
| A chain of 200 computeds, 1,000 writes | 10.7 ms | 9.38 ms | 10.3 ms | 8.36 ms |

What changed besides the compile time:

- **The signal graph** (`reactive.ts`): links that know their place in both
  lists, so an update takes time in proportion to what it runs,
  and that stay from one run to the next where it reads the same.
- **Props, styles and canvas recordings are read from the runtime's own
  objects** (`HostCx::value`, `src/value.rs`), not from JSON.
- **The environment is several signals** (`runtime/nsh.ts`): the performance
  monitor's numbers, the window's size or the input modality no longer run
  everything that reads `colorScheme()` or `token()` (12 ms a second on the
  gallery with `--fps`).
- **Loops go on in native code** while they run (OSR, `nshs/src/mir/osr.rs`),
  so a long loop of a function called once is not interpreted to its end.

- **What can be decided at compile time is** (nshs, `docs/design.md` 3.4,
  M4.2): a whole-program analysis of which values reach where
  (`nshs/src/mir/flow.rs`) turns 50,169 operations of the gallery into field
  accesses, direct calls, constants and copies. Calls of interface methods
  left: 3,587 (8,425 before it); fields read through open interfaces: 2,907
  (23,755). The others are inline table reads and caches, and a function that
  went through `any` comes back as itself, without an adapter. `computed` is
  generic (`computedOrResource<T>`), so a memo's accessor has its readers'
  type. Code no value gets to is cut (about 2,200 of the operations that were
  left): functions nothing calls, what follows a check only `null` can reach,
  the side of a type test nothing passes. Where the place is known but the
  value's type is not, the place is read directly and the value checked.

What stays dynamic in the gallery, by the reason `NSHS_DYNAMIC=1` gives
(`dynamic: flow:`, before unreachable code and copies made by inlining are
counted):

| | Interface methods | Interface fields | Function values |
| --- | --- | --- | --- |
| Objects made by adding properties by name (`tokens()`: `defineProperty` in a loop) | 1,563 | 1,409 | |
| Values from the host or through `any` (event data, `props[name]` in `rustComponent`, merged props) | 1,669 | 2,007 | 630 |
| Several kinds of values (objects of different layouts, different functions) | 866 | 153 | 1,630 |
| Never runs (no value gets there) | 0 | 0 | 0 |
| One kind of value, looked up all the same | 0 | 0 | 0 |

Of the operations on `any`, 8 have one kind of value and depend on the value
itself: whether a string is one of a literal type's (4), `null` or
`undefined` (1), and a property by a key computed at run time (3).

The second row is not for want of precision: following calls of `any` too,
with no limit on the size of the sets, resolved 8 more operations and took
6.1 s. The analysis changed little of what is measured
above: its first gains (accesses laid out alike) are in the numbers already,
and what the hot paths did dynamically was cached.

- **Listing the properties of an object** skips the optional ones that its
  literal left out, a block of words at a time (`nshs/src/interp/own.rs`): a
  style has about 150.
- **Animation operations** are read from the runtime's objects too.

Debt: the first start from sources compiles (4.8 s for the gallery, most of it
type checking; a package needs none); a component's props (`setRustProp`) and
calls' arguments still cross as JSON.

Not measured: debug builds of the QuickJS host, other gallery pages, Windows,
mobile.

## Build and packaging

- **Git dependency.** `crates/nsh-nshs/Cargo.toml` names nshs by a commit of
  `main`. For a newer nshs: push it, then change the `rev` and run
  `cargo metadata` for `Cargo.lock`. To try unpushed changes, build nsh with a patch file, which
  is not committed (`cargo --config <file> …`, but `cargo clippy --config
  <file> …`: clippy drops one given before it). It changes `Cargo.lock`:
  restore it afterwards.

  ```toml
  [patch."https://github.com/longbridge/nshs"]
  nshs = { path = "/path/to/nshs/crates/nshs" }
  ```

- **From sources** (`nsh run`), the app is compiled on the engine's thread at
  its first start and the compiled program is kept in the user's cache.
- **Native code in packages.** A release has the machine code of its functions
  (`Vm::make_native`, up to 8 MB; `nsh_nshs::NATIVE_BYTES`), those of nsh's
  runtime and nshs's library first where there is no room for all. The app
  uses it once it has started: a function's code is put in place at its third
  call, with nothing to compile. A small app's package grows from 3.0 to
  6.5 MB, the gallery's from 71.6 to 82.6 MB. It is for the processor and the
  build of nshs that made it; elsewhere, and where it cannot be made (a
  warning says so), functions are compiled as in development.
- **A macOS package** holds the compiled program in place of QuickJS's
  bytecode (`nsh_nshs::Package`). Its runner needs the entitlement
  `com.apple.security.cs.allow-unsigned-executable-memory` for the JIT under
  the hardened runtime: macOS kills it without. The program is not
  compressed (83 MB for the gallery).

## Runtime: how it is made

- **The runtime is TypeScript**, where nsh-js's is Rust on QuickJS's API: the
  signal graph (`reactive.ts`), the renderer (`dom.ts`, `rt.ts`), lists
  (`list.ts`), windows, navigation, animations, `fetch`, streams, canvas. Rust
  serves what the core has: its registries' modules (`fs`, `process`,
  `Storage`, …), UI sets, `Intl`, key parsing.
- **Values cross as they are** (`HostCx::value`, `src/value.rs`,
  `src/bridge.rs`): Rust reads the props, styles, arguments and canvas
  recordings in the VM's own objects. Event payloads, touches and animation
  operations cross as JSON.
- **What Rust holds goes with the object it is held for**: a TypeScript
  object has a `HeldValue`, whose drop at a collection releases a view, a
  class instance, a function or a node of the animation graph.
- **Types**: `runtime/types.ts` and `runtime/decl/*.d.ts` are copies of the
  declarations nsh-js generates. To do: generate them where both can.

## Runtime: what differs from nsh-js

- **A removed view stays in the core until the next collection** (QuickJS
  frees it at once, by its reference count).
- **`computed` takes a function for an async one by its first result**: there
  is no `util.types.isAsyncFunction`.
- **The console names an error's class** (`RangeError: …`), where nsh-js's
  writes `Error: …` for every one.

## What the port met in nshs

What was missing has been added; [ts-differences.md](ts-differences.md) has
what differs. Left, in nsh's terms:

- **An `any` number passed where a function is expected** is a `TypeError`
  at the call, not where the function is called.
- **A property whose function has another signature than the interface's**
  (fewer parameters, a wider result) is adapted at every read through the
  interface: an allocation, not cached. A write that cannot be converted
  throws a `TypeError`, where JavaScript stores it.

## JSX transform (`crates/nsh-nshs/src/jsx`)

- **`import.meta.url`**: `ExprKind::ImportMeta` is in the AST and the transform
  rewrites it as the original compiler does; `NshJsx::app_root` is the
  directory the paths are relative to.
- **Scope tracking is our own.** The transform re-derives local bindings
  (`Vec<HashMap<String, bool>>`) instead of using the binder. It can disagree
  with the checker on shadowing corner cases. Fix: run the transform on a
  bound AST, or expose binder results to transforms.

- **Generated getters keep the narrowing around them**: the transform
  lists the spans of its code in `Module::narrowing_fns`, and nshs
  carries the enclosing narrowed property paths (`p.icon`) into those
  closures, as tsc reads the source without them. Variables were already
  captured with their narrowed types.
- **`<If when={x}>{(v) => …}</If>` calls `condWith<T>`**, so `v` is typed
  `() => NonNullable<T>` from `when` (it was `any`).
- **Outermost JSX is typed `JSX.Element`** (`NshJsx::jsx_types`: `(… as
  JSX.Element)` and a type import of `nsh:types`), as tsc types JSX; the
  `<If>` function-child lowering is typed `any`. Typing it exposed an
  exponential check in nshs (a generic call's expected type lost its
  `null` / `undefined`, so a lambda returning a nullable `Element` failed
  its contextual check and was checked three times per nesting level);
  fixed in nshs.
- **`ref={(el) => …}` is wrapped as `(… satisfies Props["ref"])`** so the
  lambda's parameter is typed from the element's ref type; `ref={props.x}`
  (forwarded refs) lowers to an IIFE whose parameters are typed `any`.

## Runtime typing (`nsh:rt`)

- **Host attributes are checked with `satisfies`**: the JSX compiler wraps
  each attribute value of a host element as
  `(v satisfies Parameters<typeof View>[0]["name"])`, which types it as TSX
  would (contextual types for handlers, literal styles). Constant
  attributes packed into templates are not checked. Fix: check JSX in the
  checker (TSX's rules) before the transform.
- **Untyped renderer.** `rt.ts` takes and returns `any` for children, props
  and spread sources, so compiled JSX is checked only where it calls user
  code. Fix: precise generic signatures.

## Dynamic features

- **An array keeps the element type it was made with**: a `string` pushed
  through `any` to an array made as `number[]` is a `TypeError`.
- **Functions read by name from dynamic objects are wrapped**: an open
  interface's function-typed field read from an object whose class does not
  hold it (props merged by `merge`) goes through an adapter `(v: any) => T`
  made for the field's type: each call converts the arguments to `any` and
  checks the result. Slower than a direct call, and the function read is a
  new wrapper each time (`p.f === p.f` is false). A function made with
  exactly the field's type is read as itself.
- **Absent optional properties of unchecked types are allowed**: an object
  converted to a type it lacks optional properties of (`as const` page
  props spread into `NavPage`, whose `children?: JSX.Element` cannot be
  checked) reads them as `undefined`; a value of such a type put there
  dynamically throws when read.
- **Function parameters are opened when the function becomes `any`**: any
  interface in a parameter of a function converted to `any` is open (read
  by name), since a dynamic call may pass a `JSON.parse` object. Reads
  through those interfaces are slower everywhere. Fix: convert at the call
  (copy the dynamic object into the interface's layout) or open per
  function entry.
- **Closures passed through `any` are checked by calling convention**, not
  by type: a closure goes to a function-typed parameter of a method called
  by reflection when its parameters' and result's machine types match
  (`(s: string) => …` for `(x: number) => …` throws; `(o: A) => …` for
  `(o: B) => …` passes unchecked).
- **Promises reached through `unknown` / `any` are followed, not adopted**:
  every `Promise<T>` extends the prelude's `__AnyPromise`, whose
  `followSettled` passes the value on as `unknown`.
