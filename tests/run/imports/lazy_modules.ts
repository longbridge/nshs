// `import()` runs a module, and those it alone imports, the first time:
// after the program's own statements, once, its error every time.
import { open } from "./modules/lazy_eager";
import { log } from "./modules/lazy_log";
import { shared } from "./modules/lazy_shared";
log("main " + shared);
const a = await open();
log("got " + a.value + " " + a.default + " " + a.up() + " " + new a.Thing().v + " " + a.Thing.made);
const again = await import("./modules/lazy_a");
log("again " + again.value + " " + again.up());
const [x, y] = await Promise.all([import("./modules/lazy_after"), import("./modules/lazy_waits")]);
log("both " + x.twice + " " + y.late);
for (let i = 0; i < 2; i++) {
  try { await import("./modules/lazy_bad"); } catch (e) { log("failed " + (e as Error).message); }
}
if (shared < 0) { await import("./modules/lazy_never"); }
const { double, only } = await import("./modules/lazy_functions");
log("functions " + double(4) + " " + (await only()).last());
log("end");
