// A module's namespace object has what the module exports, and nothing else.
import * as all from "./modules/namespace_keys.ts";
import { a, b, p, q, shown } from "./modules/namespace_keys.ts";
console.log(Object.keys(all).filter((k) => k !== "E" && k !== "N").sort().join(","));
console.log(a, b, p, q, shown(), all.outer, all.shown === shown);
