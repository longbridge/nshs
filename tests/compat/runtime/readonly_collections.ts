// `Map`s and `Set`s as read-only ones of wider types.
const g = (m: ReadonlyMap<string, unknown>) => m.size; const h = (m: Map<string, unknown>) => m.size; const s = (m: ReadonlySet<unknown>) => m.size;
const m = new Map<string, number>([["a", 1]]);
console.log(h(m));
console.log(s(new Set<number>([1])));
console.log(g(m));
class An { n = 1; } class Dog extends An { b = 2; } interface HasN { n: number }
const vs = (x: ReadonlyMap<string, HasN>) => [...x.values()].map((v) => v.n).join();
console.log(vs(new Map([["d", new Dog()], ["e", new Dog()]])));
const each = (x: ReadonlyMap<string, unknown> | undefined) => { const o: unknown[] = []; x?.forEach((v, k) => o.push(k, v)); return o; };
console.log(each(m), each(undefined), each(new Map([["q", [1, 2]]])));
class MyMap extends Map<string, number> { twice(k: string) { return (this.get(k) ?? 0) * 2; } } const mm = new MyMap(); mm.set("z", 4); console.log(each(mm), mm.twice("z"));
const ks = (x: ReadonlySet<string | number>) => [...x.keys(), x.has("a"), x.has(1)]; console.log(ks(new Set(["a"])), ks(new Set([1, 2])));
class Store { readonly #m = new Map<string, Dog>(); get all(): ReadonlyMap<string, An> { return this.#m; } add(k: string) { this.#m.set(k, new Dog()); } } const st = new Store(); st.add("w"); console.log(st.all.size, [...st.all.keys()], st.all.get("w")?.n, st.all);
interface P { n: number }
const f = (x: ReadonlyMap<string, P>) => [...x].map(([k, v]) => k + v.n);
console.log(f(new Map([["a", { n: 1, z: 2 }]])));
// Keys of other types are not there.
const s2: Set<string | number> = new Set<string>(["a"]); console.log(s2.has("a"), s2.has(1), s2.delete(1));
const m2: Map<string | number, unknown> = new Map<string, number>([["a", 1]]); console.log(m2.has("a"), m2.has(1), m2.get(1), m2.delete(1));
