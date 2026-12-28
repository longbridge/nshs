// Mixins of other modules, re-exported and renamed.
import Store, { T, Evented } from "./modules/mixins_index";
import { Timed } from "./modules/mixins_lib";
class App extends Evented(T(Store)) { add(s: string) { this.items.push(s); this.fire(); return this; } }
const a = new App(); a.on(() => console.log("changed", a.items.length)); console.log(a.add("x").show(), a instanceof Store);
const Q = Timed(App); console.log(new Q().add("y").show());
const v: InstanceType<typeof Q> = new Q(); console.log(v.items);
