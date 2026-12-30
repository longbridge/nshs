# nshs

**The JavaScript runtime made for [Native Shell (NSH)](https://nsh.dev), with TypeScript as its language.**

nshs runs TypeScript directly. There is no step that turns it into JavaScript first, and no Node.js or `tsc` to
install: it checks the types of a program, compiles it, and runs it as native code or in an interpreter.

JavaScript engines find out the types of values while a program runs. nshs already knows them from the source. It
uses them to lay out objects and choose what to call before the program starts, so app code computes faster and holds
less memory, with the TypeScript you already write.

```ts
import { readFile } from "fs/promises";

interface App {
  name: string;
  platforms: string[];
}

// Checked against `App` as it is parsed.
const app = JSON.parse<App>(await readFile("app.json", "utf8"));

for (const platform of app.platforms) {
  console.log(`${app.name} on ${platform}`);
}
```

## Features

- **TypeScript is the language.** Classes, generics, unions and narrowing, closures, generators, `async` / `await`,
  modules and the usual type-level tools (`keyof`, mapped and conditional types, `Partial`, `Pick`, …). Code written
  for `tsc --strict` is what nshs is made for.
- **Types are checked before the program runs.** The checker is built in. Errors point at the source and say what to
  write instead.
- **Types mean something at run time.** `JSON.parse<T>` checks data against `T` and names the place that does not
  match. A value of type `any` is checked where it enters typed code.
- **Fast with or without a JIT.** Programs run as native code where the platform allows it and in the interpreter
  where it does not, such as on iOS.
- **Quick to start.** A program can be compiled ahead of time and shipped in that form, with native code in it.
- **Short garbage collection pauses.** Memory is collected in small steps while the program goes on.
- **Tells you what is slow.** `any` and properties added at run time work, and the checker points out each place
  where they cost performance.
- **Extended in Rust.** Functions, classes and async operations written in Rust become typed TypeScript modules.
- **The web too.** The same source can be output as JavaScript for the browser.

## In NSH

NSH apps are written in TSX. nshs takes the place of QuickJS as the engine that runs them, with the same components,
signals, styles and hot updates that keep the app's state. App code stays as it is, unless it uses something listed
under [What it does not do](#what-it-does-not-do).

| Platform | How app code runs |
|---|---|
| macOS, Windows, Linux, the terminal | Native code (JIT) |
| Android | Native code (JIT) |
| iOS | Interpreter |
| Web | Type-checked by nshs, then JavaScript in the browser's engine |

> [!NOTE]
> The integration is under development on NSH's `tsl-integration` branch and is not in an NSH release yet. There,
> `nsh run`, `nsh dev`, `nsh test` and `nsh package` use nshs with `--vm tsl`. It has been tested on macOS, Linux, an
> iOS simulator and an Android emulator; apps on Windows have not been tested yet.

## Performance

Above 1× nshs is better, below it worse. Averages are geometric means.

### Compared with QuickJS

The same NSH scripts and apps on both engines:

| | QuickJS | nshs | |
|---|---:|---:|---:|
| Methods and fields of objects | 27.3 ms | 0.55 ms | 50× |
| `await` | 5.08 ms | 0.37 ms | 14× |
| `fib(30)` | 50.2 ms | 5.95 ms | 8.4× |
| Array `map` / `filter` / `reduce` / `sort` | 24.6 ms | 5.05 ms | 4.9× |
| `Map` with string keys | 10.7 ms | 3.29 ms | 3.3× |
| `JSON.stringify` and `parse` | 3.75 ms | 1.94 ms | 1.9× |
| **Average of 19 scripts** | | | **4.2×** |
| Memory with 200,000 objects held | 86 MB | 43 MB | 2.0× |
| Size of the host program | 63 MB | 81 MB | 0.8× |

Launch times and most list updates are about equal. Apple M4, 2026-12-30;
[all results](docs/nsh-integration.md#performance-against-quickjs-macos).

### Compared with Go

The same algorithms in TypeScript and in Go:

| | Go | nshs (JIT) | |
|---|---:|---:|---:|
| `async` / `await` | 17.6 ms | 5.93 ms | 3.0× |
| Allocating trees | 904 ms | 410 ms | 2.2× |
| JSON parsing | 28.7 ms | 13.2 ms | 2.2× |
| Interface and closure calls | 39.9 ms | 40.3 ms | 1.0× |
| `Map` | 7.47 ms | 13.6 ms | 0.55× |
| `fib` | 32.4 ms | 59.8 ms | 0.54× |
| Sieve over a `Uint8Array` | 75.9 ms | 163 ms | 0.47× |
| **Average of 15 benchmarks** | | | **1.1×** |
| Memory of an empty program | 4.2 MB | 24.6 MB | 0.17× |
| **Average memory of 6 programs** | | | **0.51×** |

Without the JIT, as on iOS, nshs takes 4.7 times as long as Go on average. Apple M3, Go 1.26, 2026-12-30;
[all results](docs/benchmarks.md#compared-with-go).

## Standard library

The built-ins of ECMAScript (`Map`, `Promise`, `RegExp`, `Date`, `BigInt`, typed arrays, …), `console` and timers are
always there. Modules follow the names of Node.js:

| | Modules |
|---|---|
| Files and system | `fs`, `fs/promises`, `path`, `os`, `process`, `child_process` |
| Network | `fetch`, `http`, `https`, `http2`, `net`, `tls`, `dgram`, `dns` |
| Data | `buffer`, `stream`, `string_decoder`, `zlib`, `crypto` |
| Utilities | `events`, `util`, `url`, `querystring`, `assert`, `readline`, `timers`, `perf_hooks` |

The app that embeds nshs decides which of them a program gets. NSH apps use
[NSH's own modules](https://nsh.dev/modules/standard-modules).

## Command line

The `tsl` command runs and checks programs without NSH:

| Command | What it does |
|---|---|
| `tsl run app.ts` | Runs a program |
| `tsl check app.ts` | Reports type errors, and what costs performance |
| `tsl build app.ts` | Compiles a program to a `.tslc` file, which `tsl run` runs |
| `tsl build --target js app.ts` | Outputs JavaScript |
| `tsl doc src` | Makes a documentation site from the source |

## In a Rust app

nshs is also a Rust library, `ts-lite`. A Rust module becomes a TypeScript module, with its types:

```rust
use ts_lite::{ts_module, Vm};

#[ts_module(name = "host:text")]
mod text {
    #[ts_fn]
    pub fn shout(s: &str) -> String {
        s.to_uppercase() + "!"
    }
}

fn main() -> ts_lite::Result<()> {
    let mut vm = Vm::new();
    vm.register_module(text::module())?;
    vm.load(
        "main.ts",
        r#"
        import { shout } from "host:text";
        export function greet(name: string): string {
          return shout(`hello, ${name}`);
        }
        "#,
    )?;
    let greet = vm.get_func::<(String,), String>("greet")?;
    println!("{}", greet.call(&mut vm, ("nsh".to_string(),))?); // HELLO, NSH!
    Ok(())
}
```

## What it does not do

nshs is made for typed app code, not for every JavaScript program:

- It runs TypeScript only. A package that ships only JavaScript cannot be used; its TypeScript sources are needed.
- `eval`, `new Function`, `Proxy`, `Reflect`, decorators and changing prototypes at run time are not supported.
- It is not compatible with Node.js, though its modules have familiar names.
- Some behavior differs from TypeScript run by a JavaScript engine. For example, classes are compatible by name, not
  by shape. [All differences](docs/ts-differences.md) (in Chinese).

## Contributing

Bug reports and pull requests are welcome: see [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Licensed under either the [MIT License](LICENSE-MIT) or the [Apache License, Version 2.0](LICENSE-APACHE), at your
option.
