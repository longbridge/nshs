import type { Never } from "./type_only_never";
import "./type_only_dep";
console.log("always");
export const first = 1;
export interface Always { a: number; never?: Never }
