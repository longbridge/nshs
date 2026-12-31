// A namespace as a value is one object, whose variables are those of the namespace.
namespace N { export let c = 0; export const k = [1]; export function inc() { c++; } export namespace In { export let d = "d"; } export class K { v = 1; } export enum E { A, B } }
const n: any = N; N.inc(); console.log(n.c, N.c, n.k === N.k, n.In.d, new n.K().v, n.E.B, n.inc === N.inc); n.In.d = "e"; n.c += 5; console.log(N.In.d, N.c, n === N, n.In === N.In);
const typed: { c: number } = N; N.inc(); console.log(typed.c); typed.c = 1; console.log(N.c); const m = N; N.inc(); console.log(m.c, m === N, Object.keys(n));
const { c, k } = N; N.inc(); console.log(c, N.c, k); console.log(JSON.stringify(N)); for (const [key, v] of Object.entries(N)) console.log(key, typeof v);
