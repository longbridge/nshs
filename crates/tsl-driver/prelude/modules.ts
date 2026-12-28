// Modules `import()` runs.

/** A module `import()` has run: whether it waits still, and how it ended. */
class __ModuleRun {
  waits: Promise<undefined> | undefined;
  error: Error | undefined;
}

/** The modules `import()` has run, by the functions that run them. */
const __moduleRuns = new Map<object, __ModuleRun>();

/**
 * Runs those of the modules `runs` not run yet, one after the other, from
 * the one at `from` on: a promise once one waits (a top-level `await`).
 */
function __runModules(
  runs: (() => Promise<undefined> | undefined)[],
  from: number,
): Promise<undefined> | undefined {
  for (let i = from; i < runs.length; i++) {
    let done = __moduleRuns.get(runs[i]);
    if (done === undefined) {
      const run = new __ModuleRun();
      __moduleRuns.set(runs[i], run);
      try {
        run.waits = runs[i]()?.then(
          () => {
            run.waits = undefined;
            return undefined;
          },
          (e) => {
            run.waits = undefined;
            run.error = e as Error;
            throw e;
          },
        );
      } catch (e) {
        run.error = e as Error;
      }
      done = run;
    }
    if (done.error !== undefined) {
      throw done.error;
    }
    if (done.waits !== undefined) {
      return done.waits.then(() => __runModules(runs, i + 1));
    }
  }
  return undefined;
}

/**
 * `import("m")`: the namespace object of the module once it and what it
 * imports have run.
 */
function __import<T>(runs: (() => Promise<undefined> | undefined)[], namespace: () => T): Promise<T> {
  return Promise.resolve(undefined)
    .then(() => __runModules(runs, 0))
    .then(() => namespace());
}
