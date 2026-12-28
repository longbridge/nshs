// Object.create(null) as a dictionary of the type expected.
const m: Record<string, number> = Object.create(null); m.a = 1; console.log(m.a, "a" in m, Object.keys(m).join());
const d = Object.create(null) as { [k: string]: string[] }; (d["x"] ??= []).push("q"); console.log(d.x.length);
interface O { a?: number } const o: O = Object.create(null); o.a = 3; console.log(o.a);
const z = Object.create(null); z.k = 5; console.log(z.k);
class Cache { private m: Record<string, number> = Object.create(null); add(k: string) { this.m[k] = (this.m[k] ?? 0) + 1; return this.m[k]; } } const c = new Cache(); c.add("x"); console.log(c.add("x"));
function mk(): Record<string, string> { return Object.create(null); } const q = mk(); q.z = "Z"; console.log(q.z, "toString" in q);
