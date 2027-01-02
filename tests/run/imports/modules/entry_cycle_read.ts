import { next, type Count } from "../entry_cycle_exports";
import * as entry from "../entry_cycle_exports.js";

export function read(): Count {
  return next();
}
export function keys(): string {
  return Object.keys(entry).sort().join(",");
}
