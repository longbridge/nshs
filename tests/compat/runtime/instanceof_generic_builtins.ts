// instanceof of the built-in generic classes for values of object types.
export {};
interface Thing { a?: number }
async function f(x: Thing | Promise<Thing>) { if (x instanceof Promise) return (await x).a; return x.a; }
f({ a: 1 }).then(console.log); f(Promise.resolve({ a: 2 })).then(console.log);
function g(o: object) { return o instanceof Promise ? "promise" : o instanceof Map ? "map" + o.size : o instanceof Set ? "set" + o.size : o instanceof Date ? "date" : "other"; }
console.log(g(new Map([[1, 2]])), g(new Set([1])), g(Promise.resolve(1)), g({}), g([]), g(new Date()));
interface L { size: number } const l: L = new Map([["a", 1]]); console.log(l instanceof Map ? [...l.keys()] : "no", l instanceof Set);
const it: Iterable<number> = new Set([1, 2]); console.log(it instanceof Set ? it.has(1) : "no");
const o2: object = Promise.resolve(7); if (o2 instanceof Promise) o2.then((v) => console.log("v", v + 1));
type J = { [k: string]: J } | J[] | string | number | null; const j: J | Map<string, J> = new Map<string, J>([["q", 1]]); function sj(j: J | Map<string, J>): string { return j instanceof Map ? "M" + [...j].map(([k, v]) => k + sj(v)).join() : Array.isArray(j) ? "A" + j.map(sj).join() : JSON.stringify(j); } console.log(sj(j), sj([1, "a"]), sj({ a: 1 }));
