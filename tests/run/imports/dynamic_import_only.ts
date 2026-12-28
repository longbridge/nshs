// A module only `import()` names runs when that does, and once.
function lazy(load: () => Promise<() => number>): () => Promise<number> {
  return () => load().then((f) => f());
}
const demo = lazy(() => import("./modules/dyn_only").then((m) => m.demo));
console.log("main");
demo().then((n) => console.log(n));
import("./modules/dyn_only").then((m) => console.log(m.demo()));
