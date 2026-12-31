---
name: Bug report
about: A program that is rejected, gives a wrong result or crashes
title: ""
labels: bug
assignees:
---

## Description

Use English with a clear and concise description of the bug. Please check first that it is not a [known difference from TypeScript](https://github.com/longbridge/nshs/blob/main/docs/ts-differences.md).

## Environment

- nshs: [the commit]
- Platform: [e.g., macOS 26 on Apple M4, Windows 11 x64, iOS simulator]
- How it runs: [e.g., `nsh run --nshs`, embedded in an app]
- Does it also happen without the JIT (`VmConfig::jit`)? [yes / no / not tried]

## Steps to Reproduce

The smallest program that shows the problem:

```ts

```

## Expected

What you expected to happen. If it differs, what `tsc --strict` and Node.js do.

## Actual

What happened, with the full diagnostics or stack trace.
