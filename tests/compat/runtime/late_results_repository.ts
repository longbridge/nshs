// Generic methods and streams of an interface got from `unknown`.
interface Repo { find<T>(k: string, make: () => T): T; list(): Iterable<{ id: number }>; stream(): AsyncGenerator<{ id: number }>; }
class Mem { m = new Map<string, any>(); find<T>(k: string, make: () => T): T { if (!this.m.has(k)) this.m.set(k, make()); return this.m.get(k); }
  list() { return new Set([{ id: 1, extra: "e" }, { id: 2, extra: "f" }]).values(); }
  async *stream() { for (const x of this.list()) yield x; } }
async function f(u: unknown) { const r = u as Repo; console.log(r.find("a", () => 5) + 1, r.find("b", () => "s").length, r.find("a", () => 9));
  for (const x of r.list()) console.log(x.id); for await (const x of r.stream()) console.log(x.id, JSON.stringify(x)); }
f(new Mem());
