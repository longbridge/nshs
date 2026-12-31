Closes #[issue number]

## Description

Describe in English the changes made in this pull request and the problem it solves.
Please keep **1 PR to solve 1 problem**, and keep **small improvements small** to make the PR easier to review and to merge.

## Public API

List every public item this pull request adds, changes or removes, with its signature and one line on what it is for and why existing API does not do: the Rust API of `ts-lite` and `tsl-native`, the native module ABI, the `.tslc` format, `tsl` commands and options, standard library exports, language extensions. If none, remove this section.

## Breaking Changes

Describe any breaking changes, and what NSH has to change when it moves to this version. If none, remove this section.

```diff
- Old code snippet
+ New code snippet
```

## Performance

For changes to the compiler, the interpreter, the JIT, the runtime or the garbage collector: medians from before and after, and the machine. If none, remove this section.

## How to Test

Please describe the tests that you ran to verify your changes. Provide instructions so we can reproduce.

## Checklist

- [ ] I have read the [CONTRIBUTING](../CONTRIBUTING.md) document and followed the guidelines.
- [ ] Reviewed the changes in this PR and confirmed AI generated code (if any) is accurate.
- [ ] Passed `cargo test --workspace`, `cargo +nightly fmt --all` and clippy.
- [ ] Added a test that fails without this change (if it changes behavior).
- [ ] Updated `docs/ts-differences.md` (if it adds or removes a difference from TypeScript).
