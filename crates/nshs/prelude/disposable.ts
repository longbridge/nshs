// `DisposableStack`, `AsyncDisposableStack` and `SuppressedError`, for the
// programs that mention them (`uses_disposable`).

/** An error thrown while another (`suppressed`) was being handled. */
class SuppressedError extends Error {
  constructor(readonly error: any, readonly suppressed: any, message?: string) {
    super(message);
    this.name = "SuppressedError";
  }
}

/** Calls `actions` from the last to the first; throws what they threw. */
function __disposeAll(actions: (() => void)[]): void {
  let failed: Error | undefined;
  for (const action of actions.toReversed()) {
    try {
      action();
    } catch (e) {
      failed = failed === undefined ? e : new SuppressedError(e, failed);
    }
  }
  if (failed !== undefined) {
    throw failed;
  }
}

/** Resources disposed of together, the last first. */
class DisposableStack implements Disposable {
  private actions: (() => void)[] | undefined = [];

  /** Whether the resources are disposed of (or moved). */
  get disposed(): boolean {
    return this.actions === undefined;
  }

  /** Disposes of the resources. */
  dispose(): void {
    const actions = this.actions;
    this.actions = undefined;
    if (actions !== undefined) {
      __disposeAll(actions);
    }
  }

  /** Adds `value`, which its `[Symbol.dispose]()` disposes of. */
  use<T extends Disposable | null | undefined>(value: T): T {
    const own = this.open();
    if (value !== null && value !== undefined) {
      own.push(() => value[Symbol.dispose]());
    }
    return value;
  }

  /** Adds `value`, which `onDispose` disposes of. */
  adopt<T>(value: T, onDispose: (value: T) => void): T {
    this.open().push(() => onDispose(value));
    return value;
  }

  /** Calls `onDispose` when the resources are disposed of. */
  defer(onDispose: () => void): void {
    this.open().push(onDispose);
  }

  /** The resources in a new stack; this one is disposed of. */
  move(): DisposableStack {
    const out = new DisposableStack();
    out.actions = this.open();
    this.actions = undefined;
    return out;
  }

  [Symbol.dispose](): void {
    this.dispose();
  }

  get [Symbol.toStringTag](): string {
    return "DisposableStack";
  }

  private open(): (() => void)[] {
    const actions = this.actions;
    if (actions === undefined) {
      throw new ReferenceError("Cannot add values to a disposed stack!");
    }
    return actions;
  }
}

/** Resources disposed of together, the last first, each awaited. */
class AsyncDisposableStack implements AsyncDisposable {
  private actions: (() => Promise<void>)[] | undefined = [];

  /** Whether the resources are disposed of (or moved). */
  get disposed(): boolean {
    return this.actions === undefined;
  }

  /** Disposes of the resources. */
  async disposeAsync(): Promise<void> {
    const actions = this.actions;
    this.actions = undefined;
    let failed: Error | undefined;
    for (const action of (actions ?? []).toReversed()) {
      try {
        await action();
      } catch (e) {
        failed = failed === undefined ? e : new SuppressedError(e, failed);
      }
    }
    if (failed !== undefined) {
      throw failed;
    }
  }

  /** Adds `value`, which its `[Symbol.asyncDispose]()`, or else its
   * `[Symbol.dispose]()`, disposes of. */
  use<T extends AsyncDisposable | Disposable | null | undefined>(value: T): T {
    const own = this.open();
    if (value !== null && value !== undefined) {
      own.push(async () => {
        if (Symbol.asyncDispose in value) await value[Symbol.asyncDispose]();
        else value[Symbol.dispose]();
      });
    }
    return value;
  }

  /** Adds `value`, which `onDisposeAsync` disposes of. */
  adopt<T>(value: T, onDisposeAsync: (value: T) => Promise<void> | void): T {
    this.open().push(async () => {
      await onDisposeAsync(value);
    });
    return value;
  }

  /** Calls `onDisposeAsync` when the resources are disposed of. */
  defer(onDisposeAsync: () => Promise<void> | void): void {
    this.open().push(async () => {
      await onDisposeAsync();
    });
  }

  /** The resources in a new stack; this one is disposed of. */
  move(): AsyncDisposableStack {
    const out = new AsyncDisposableStack();
    out.actions = this.open();
    this.actions = undefined;
    return out;
  }

  async [Symbol.asyncDispose](): Promise<void> {
    await this.disposeAsync();
  }

  get [Symbol.toStringTag](): string {
    return "AsyncDisposableStack";
  }

  private open(): (() => Promise<void>)[] {
    const actions = this.actions;
    if (actions === undefined) {
      throw new ReferenceError("Cannot add values to a disposed stack!");
    }
    return actions;
  }
}
