// Properties of an object that came as `any`, copied without looking into them.
export {};
interface Saved { n: number; inner: { q: string }; more: Record<string, { z: string }> }
const load = (s: string): any => JSON.parse(s);
class Box<T> { v: T; constructor(v: T) { this.v = v; } update(f: (v: T) => T): void { this.v = f(this.v); } }
const b = new Box<Saved>(load('{"n":1,"inner":{"q":"a"},"more":{"k":{"z":"b"}}}'));
b.update((s) => ({ ...s, n: 2 }));
function set<K extends "n" | "inner">(k: K, v: Saved[K]) { b.update((s) => ({ ...s, [k]: v })); }
set("n", 3);
console.log(JSON.stringify(b.v));
interface Stored { n: number; inner: { q: string; r: number }; by: Record<string, { q: string; r: number }> }
interface View { inner: { q: string }; by: Record<string, { q: string }> }
const stored = JSON.parse('{"n":1,"inner":{"q":"a","r":2},"by":{"k":{"q":"b","r":3}}}') as Stored;
const seen: unknown[] = [];
function keep(v: View): void { seen.push(v.inner); seen.push(v.by); }
keep(stored);
console.log(stored.n, JSON.stringify(seen));
