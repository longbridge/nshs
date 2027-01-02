// A cycle between dependencies still runs each dependency once, in order.
import "./modules/entry_cycle_a";
import "./modules/entry_cycle_b";

console.log("main");
