// A module imported for its types alone neither runs nor orders the others.
import type { Never } from "./modules/type_only_never";
import { type Always } from "./modules/type_only_always";
import { first } from "./modules/type_only_always";

const n: Never = { n: 1 };
const a: Always = { a: first };
console.log(n.n, a.a);
