# Benchmarks

nshs compared with Go and QuickJS.

| Compared with | Date | Machine | nshs |
|---|---|---|---|
| [Go](#compared-with-go) | 2026-12-30 | Apple M3 | `74cd1e2` (the same runtime code as `cad3c1b`) |
| [QuickJS](#compared-with-quickjs) | 2026-12-28 | Apple M4 | `ebb3d3e` |

The two were measured on different machines, with different programs and methods: do not compare numbers across them.

A ratio is the other's time or memory divided by nshs's: above 1× nshs is faster or smaller, below 1× slower or
larger. Averages are geometric means.

## Compared with Go

The same algorithms written in TypeScript and in Go; the sources are in [`benchmarks/`](../benchmarks). With the JIT,
nshs is about as fast as Go, 1.08× on average: 7 of 15 benchmarks are faster, 2 within 5% and 6 slower. The
interpreter, used on iOS, takes 4.7 times as long as Go on average.

### Speed

| Benchmark | What it does | Go | nshs JIT | JIT ratio | nshs interpreter | Node.js |
|---|---|---:|---:|---:|---:|---:|
| async_pipeline | An `async` / `await` pipeline | 17.6 ms | 5.93 ms | 2.97× | 10.3 ms | 8.15 ms |
| binary_trees | Allocates many small objects (GC) | 904 ms | 410 ms | 2.20× | 3183 ms | 423 ms |
| dispatch | Interface method and closure calls | 39.9 ms | 40.3 ms | 0.99× | 509 ms | 35.5 ms |
| escape_sra | Temporary objects that do not escape | 4.06 ms | 4.60 ms | 0.88× | 44.2 ms | 18.9 ms |
| fib | Recursion | 32.4 ms | 59.8 ms | 0.54× | 420 ms | 79.3 ms |
| hashmap | `Map` reads and writes | 7.47 ms | 13.6 ms | 0.55× | 45.4 ms | 17.5 ms |
| json_parse | JSON parsing | 28.7 ms | 13.2 ms | 2.17× | 13.2 ms | 15.8 ms |
| mandelbrot | Floating-point loops | 108 ms | 130 ms | 0.83× | 814 ms | 120 ms |
| methods | Class method calls | 37.6 ms | 35.0 ms | 1.07× | 120 ms | 36.9 ms |
| nbody | Floating point and object fields | 58.8 ms | 42.2 ms | 1.39× | 743 ms | 56.4 ms |
| quicksort | Sorts an array | 11.5 ms | 20.2 ms | 0.57× | 87.2 ms | 21.2 ms |
| regexp | Regular expressions | 13.3 ms | 6.04 ms | 2.20× | 10.4 ms | 9.73 ms |
| sieve | `Uint8Array` reads and writes | 75.9 ms | 163 ms | 0.47× | 1755 ms | 88.5 ms |
| spectral_norm | Floating-point arrays and small functions | 42.3 ms | 41.8 ms | 1.01× | 760 ms | 58.2 ms |
| strings | Number formatting and concatenation | 50.6 ms | 46.3 ms | 1.09× | 71.4 ms | 38.5 ms |
| **Average** | | | | **1.08×** | | |

- Async code, JSON, regular expressions and small allocations are faster. `sieve`, `fib`, `hashmap` and `quicksort` are
  slower: they take 1.8 to 2.1 times as long as in Go.
- `sieve` is not written quite the same way: TypeScript allocates a `Uint8Array` at once, Go grows a slice with
  `append`.

### Memory

Peak resident memory (RSS) of the process:

| Program | What it does | Go | nshs JIT | JIT ratio | nshs interpreter | Node.js |
|---|---|---:|---:|---:|---:|---:|
| startup | An empty program | 4.23 MB | 24.6 MB | 0.17× | 24.5 MB | 44.9 MB |
| arrays | About 40 MB of typed arrays | 43.3 MB | 77.7 MB | 0.56× | 75.5 MB | 88.6 MB |
| objects | 500,000 live objects | 25.5 MB | 59.6 MB | 0.43× | 57.8 MB | 120 MB |
| gc_churn | Keeps allocating short-lived objects | 10.8 MB | 35.6 MB | 0.30× | 33.5 MB | 63.8 MB |
| hashmap | `Map` | 18.8 MB | 47.1 MB | 0.40× | 44.4 MB | 106 MB |
| async_pending | Many pending async tasks | 151 MB | 41.2 MB | 3.67× | 38.0 MB | 96.3 MB |
| **Average** | | | | **0.51×** | | |

- Go needs less memory except with many pending async tasks. An empty program differs by about 20 MB, the runtime's own
  cost, which weighs most in small programs.
- In `objects`, Go's integer fields are `int32`. TypeScript has only `number`, so each object is larger.

### Method

- Apple M3, macOS 27.2, Go 1.26.0, Node.js v24.18.0, a release build of nshs.
- Speed is timed inside the program, without process start and compilation: the best of 7 runs. A second round of the JIT
  and Go gave the same average. Memory is the median of 5 runs.
- The benchmarks ran one after another, and every runtime printed the same output. Other apps were open on the machine.

```sh
python3 benchmarks/run.py --runs 7 --targets jit,interp,node,go
python3 benchmarks/run_mem.py --runs 5 --targets jit,interp,node,go
```

Earlier results on Windows (Go 1.23) are in section 5.3 of [design.md](design.md) (in Chinese).

## Compared with QuickJS

NSH on nshs against NSH on QuickJS.

> [!NOTE]
> These are the results of `ebb3d3e`, but for the scripts, which are those of `fa0ab86`. `cad3c1b` added native code to
> packages and improved starting, dynamic reads and memory. Its results are in
> [nsh-integration.md](nsh-integration.md#performance-against-quickjs-macos), and the README uses those.

Scripts are clearly faster, and memory is smaller with much data. Launch and app memory are about equal. Scrolling,
animations and swapping two rows are slower, by less than 0.3 ms each time.

| | Average | Of |
|---|---:|---|
| Scripts | 4.5× | 19 scripts |
| Launch to first frame | 1.03× | 4 apps |
| UI updates | 1.3× | 6 operations |
| Frames | 0.88× | 8 scenes, p50 and p95 together |
| App memory | 1.02× | 4 apps |
| Memory with much data | 1.6× | 4 stages |

### Scripts

The median of 9 runs of the same program on both, then the median of 5 rounds. Both printed the same output.

| | QuickJS | nshs | Ratio |
|---|---:|---:|---:|
| Methods and fields of objects | 27.4 ms | 0.57 ms | 48.1× |
| `await` | 5.22 ms | 0.34 ms | 15.4× |
| Allocating trees | 13.7 ms | 0.96 ms | 14.3× |
| Loops over a matrix | 63.8 ms | 6.17 ms | 10.3× |
| `fib(30)` | 53.3 ms | 6.38 ms | 8.35× |
| Generators | 3.33 ms | 0.60 ms | 5.55× |
| Array `map` / `filter` / `sort` | 25.1 ms | 5.18 ms | 4.84× |
| Closures | 16.1 ms | 3.75 ms | 4.30× |
| String concatenation | 10.7 ms | 2.69 ms | 3.96× |
| `Map` with string keys | 10.9 ms | 3.19 ms | 3.43× |
| `JSON.stringify` and `parse` | 3.81 ms | 1.13 ms | 3.37× |
| Immutable updates (spread) | 6.83 ms | 2.13 ms | 3.21× |
| Splitting and joining text | 10.4 ms | 3.38 ms | 3.09× |
| Grouping | 8.34 ms | 2.97 ms | 2.81× |
| Errors thrown and caught | 1.21 ms | 0.51 ms | 2.37× |
| Sorting objects | 8.35 ms | 3.62 ms | 2.31× |
| 1,000 computeds of one signal | 16.3 ms | 8.11 ms | 2.01× |
| Regular expressions | 4.06 ms | 3.00 ms | 1.35× |
| A chain of 200 computeds | 10.3 ms | 8.36 ms | 1.24× |

### Launch to first frame

Loading a package built beforehand, the median of 7 rounds. Single runs vary a lot: within 10% counts as equal.

| | QuickJS | nshs | Ratio |
|---|---:|---:|---:|
| counter | 67.1 ms | 67.3 ms | 1.00× |
| tasks | 67.8 ms | 68.9 ms | 0.98× |
| hopper | 74.7 ms | 71.5 ms | 1.05× |
| gallery | 111.9 ms | 102.5 ms | 1.09× |

### UI updates

The engine's whole time for one operation, each measured 50 times. Most of the 1.3× average comes from removing all rows,
where some of the cleanup is left to the garbage collector. The other 5 average 0.96×.

| | QuickJS | nshs | Ratio |
|---|---:|---:|---:|
| Create 1,000 rows | 26.4 ms | 27.8 ms | 0.95× |
| Append 100 rows | 2.93 ms | 3.22 ms | 0.91× |
| Change every row | 6.56 ms | 6.33 ms | 1.04× |
| Select a row | 1.70 ms | 1.29 ms | 1.32× |
| Swap two rows | 0.47 ms | 0.69 ms | 0.68× |
| Remove all rows | 3.73 ms | 0.65 ms | 5.77× |

### Frames

The engine's time per frame, the median of 4 rounds: 15 starts a round for the animations, 240 frames for the others. p95
is the time that the slowest 5% of the frames exceed; its differences come mostly from garbage collection. Where nshs
is slower, a frame takes less than 0.2 ms more. A frame at 60 Hz has 16.7 ms.

| | QuickJS | nshs | Ratio |
|---|---:|---:|---:|
| Canvas redrawn, p50 | 0.16 ms | 0.12 ms | 1.32× |
| Canvas redrawn, p95 | 0.20 ms | 0.33 ms | 0.60× |
| Scrolled `<Each>` list, p50 | 0.14 ms | 0.19 ms | 0.72× |
| Scrolled `<Each>` list, p95 | 0.24 ms | 0.41 ms | 0.58× |
| Board of changing numbers, p50 | 0.67 ms | 0.68 ms | 0.99× |
| Board of changing numbers, p95 | 0.95 ms | 0.96 ms | 0.99× |
| Search as typed, p50 | 1.60 ms | 1.55 ms | 1.04× |
| Search as typed, p95 | 1.88 ms | 1.99 ms | 0.94× |
| Streamed Markdown, p50 | 0.15 ms | 0.17 ms | 0.89× |
| Streamed Markdown, p95 | 0.33 ms | 0.37 ms | 0.87× |
| List of 100,000 rows, scrolled, p50 | 0.14 ms | 0.15 ms | 0.90× |
| List of 100,000 rows, scrolled, p95 | 0.25 ms | 0.29 ms | 0.89× |
| List of 100,000 rows, jumping, p50 | 2.38 ms | 2.42 ms | 0.98× |
| List of 100,000 rows, jumping, p95 | 3.90 ms | 3.94 ms | 0.99× |
| Starting 200 animations, p50 | 0.17 ms | 0.20 ms | 0.83× |
| Starting 200 animations, p95 | 0.21 ms | 0.27 ms | 0.80× |

### App memory

A released package, left idle after its start: the median of 7 rounds of the footprint, the memory macOS counts for the
app.

| | QuickJS | nshs | Ratio |
|---|---:|---:|---:|
| counter | 16.3 MB | 16.0 MB | 1.02× |
| tasks | 17.2 MB | 17.0 MB | 1.01× |
| hopper | 54.0 MB | 54.2 MB | 1.00× |
| gallery | 95.8 MB | 90.2 MB | 1.06× |

### Memory with much data

One app going through four stages, the median of 3 rounds, footprint.

| | QuickJS | nshs | Ratio |
|---|---:|---:|---:|
| 200,000 objects held | 88 MB | 45 MB | 1.96× |
| Then released | 37 MB | 17 MB | 2.18× |
| 3,000 rows shown | 109 MB | 95 MB | 1.15× |
| Then removed | 68 MB | 47 MB | 1.45× |

### Costs

Where nshs takes more:

| | QuickJS | nshs | Ratio |
|---|---:|---:|---:|
| Size of the released program | 57.3 MB | 76.5 MB | 0.75× |
| Resident memory after adding and removing 60,000 rows | 334 MB | 533 MB | 0.63× |

### Method

- 2026-12-28, Apple M4, macOS 15. Release builds (LTO) of both, without a window, measured in turns.
- nsh `72f0e2d04`, nshs `ebb3d3e`. QuickJS loads precompiled bytecode, nshs a precompiled package.
- The scripts: 2027-01-01, nsh `1b56cf5f0`, nshs `fa0ab86`, one program with both engines, nshs from sources.
- App memory is measured with released packages, the rest with the development host.
- For UI updates and frames, a small process kept one core busy so that the CPU's frequency stayed steady.
