// What code that has values as `any` gives them: elements, dictionary values, properties, and the
// arguments of methods and callbacks, here objects of `JSON.parse`.
interface Item { id: number; name: string; extra?: { deep: number } }
const fresh = (n: number): any => JSON.parse(`{"id":${n},"name":"n${n}","extra":{"deep":${n * 2}}}`);
const sum = (xs: Item[]) => xs.reduce((n, x) => n + x.id + x.name.length + (x.extra?.deep ?? 0), 0);
const mk = (): Item[] => [{ id: 1, name: "a" }, { id: 2, name: "b" }];
const cases: Record<string, () => unknown> = {
  push: () => {
    const a = mk();
    (a as any).push(fresh(3));
    return sum(a);
  },
  spread: () => {
    const a = mk();
    (a as any).push(...[fresh(3), fresh(4)]);
    return sum(a);
  },
  unshift: () => {
    const a = mk();
    (a as any).unshift(fresh(3));
    return sum(a);
  },
  splice: () => {
    const a = mk();
    (a as any).splice(1, 1, fresh(3));
    return sum(a);
  },
  fill: () => {
    const a = mk();
    (a as any).fill(fresh(3));
    return sum(a);
  },
  index: () => {
    const a = mk();
    (a as any)[0] = fresh(3);
    return sum(a);
  },
  computed: () => {
    const a = mk();
    const k: any = "1";
    (a as any)[k] = fresh(3);
    return sum(a);
  },
  cast: () => {
    const a = mk();
    const b = a as any as any[];
    b[1] = fresh(5);
    return sum(a);
  },
  castpush: () => {
    const a = mk();
    const b = a as unknown as unknown[];
    b.push(fresh(5));
    return sum(a);
  },
  narrow: () => {
    const a = mk();
    const b: unknown = a;
    if (Array.isArray(b)) b.push(fresh(6));
    return sum(a);
  },
  generic: () => {
    const a = mk();
    const add = <T,>(xs: T[], x: T) => { xs.push(x); };
    add<any>(a as any, fresh(7));
    return sum(a);
  },
  nested: () => {
    const o = { list: mk() };
    const p: any = o;
    p.list.push(fresh(8));
    return sum(o.list);
  },
  dict: () => {
    const d: Record<string, Item> = { a: { id: 1, name: "a" } };
    (d as any).b = fresh(3);
    return sum(Object.values(d));
  },
  dictkey: () => {
    const d: Record<string, Item> = { a: { id: 1, name: "a" } };
    const k = "z" + 1;
    (d as any)[k] = fresh(3);
    return sum(Object.values(d)) + d.z1.id;
  },
  dictcast: () => {
    const d: Record<string, Item> = { a: { id: 1, name: "a" } };
    const e = d as any as Record<string, any>;
    e["q"] = fresh(3);
    return d.q.id + d.q.name.length;
  },
  assign: () => {
    const d: Record<string, Item> = { a: { id: 1, name: "a" } };
    Object.assign(d, { b: fresh(4) });
    return d.b.id + d.b.name.length;
  },
  assignany: () => {
    const d: Record<string, Item> = { a: { id: 1, name: "a" } };
    Object.assign(d as any, JSON.parse("{\"b\":{\"id\":4,\"name\":\"xx\"}}"));
    return d.b.id + d.b.name.length;
  },
  upcast: () => {
    const a = mk();
    const b: any[] = a;
    b.push(fresh(5));
    return sum(a);
  },
  apply: () => {
    const a = mk();
    Array.prototype.push.apply(a, [fresh(3)]);
    return sum(a);
  },
  concat: () => {
    const a = mk();
    const b: Item[] = (a as any).concat([fresh(3)]);
    return sum(b);
  },
  map: () => {
    const m = new Map<string, Item>();
    (m as any).set("a", fresh(5));
    return m.get("a")!.id;
  },
  cls: () => {
    class Bag { list: Item[] = []; add(x: Item) { this.list.push(x); } } const b = new Bag();
    (b as any).add(fresh(3));
    return sum(b.list);
  },
  clsgen: () => {
    class Bag<T> { list: T[] = []; add(x: T) { this.list.push(x); } } const b = new Bag<Item>();
    (b as any).add(fresh(3));
    return sum(b.list);
  },
  clsfield: () => {
    class Bag { one: Item = { id: 1, name: "a" }; } const b = new Bag();
    (b as any).one = fresh(3);
    return b.one.id;
  },
  clscb: () => {
    class Bag { each(f: (x: Item) => number): number { return f({ id: 4, name: "q" }); } } const b = new Bag();
    return (b as any).each((x: any) => x.id);
  },
  clskey: () => {
    class Bag { each(f: (x: Item) => number): number { return f({ id: 4, name: "q" }); } } const b = new Bag();
    const k = ["each"][0];
    return (b as any)[k]((x: any) => x.id);
  },
  clsfkey: () => {
    class Bag { each = (f: (x: Item) => number): number => f({ id: 4, name: "q" }); } const b = new Bag();
    const k = ["each"][0];
    const g = (b as any)[k];
    return g((x: any) => x.id);
  },
  clsvals: () => {
    class Bag { each = (f: (x: Item) => number): number => f({ id: 4, name: "q" }); } const b = new Bag();
    let r = 0;
    for (const g of Object.values(b as object)) r += (g as any)((x: any) => x.id);
    return r;
  },
  setadd: () => {
    const s = new Set<Item>();
    (s as any).add(fresh(5));
    return [...s][0].id;
  },
  mapget: () => {
    const m = new Map<string, Item>();
    m.set("a", { id: 3, name: "x" });
    return (m as any).get("a").id;
  },
  mapeach: () => {
    const m = new Map<string, Item>();
    m.set("a", { id: 3, name: "x" });
    let r = 0;
    (m as any).forEach((v: any, k: any) => { r += v.id + k.length; });
    return r;
  },
  fnarg: () => {
    const f = (x: Item) => x.id;
    return (f as any)(fresh(4));
  },
  cbarg: () => {
    const f = (g: (x: Item) => number) => g({ id: 8, name: "z" });
    return (f as any)((x: any) => x.id + x.name.length);
  },
  cbrev: () => {
    const f = (g: (x: Item) => Item) => g({ id: 8, name: "z" }).id;
    return (f as any)((x: any) => fresh(6));
  },
  cbobj: () => {
    const o = { f: (g: (x: Item) => Item) => g({ id: 8, name: "z" }).id };
    const p: any = o;
    return p.f((x: any) => fresh(6));
  },
  cbvar: () => {
    type F = (g: (x: Item) => Item) => number;
    const f: F = (g) => g({ id: 8, name: "z" }).id;
    const list: F[] = [f];
    const a: any = list;
    return a[0]((x: any) => fresh(6));
  },
  cbwider: () => {
    type F = (g: (x: Item) => Item) => number; type G = (g: (x: Item) => Item) => unknown;
    const f: F = (g) => g({ id: 8, name: "z" }).id;
    const h: G = f;
    const a: any = h;
    return a((x: any) => fresh(6));
  },
  cbmap: () => {
    const m = new Map<string, (g: (x: Item) => Item) => number>();
    m.set("k", (g) => g({ id: 8, name: "z" }).id);
    const a: any = m;
    return a.get("k")((x: any) => fresh(6));
  },
  cbret: () => {
    const mk2 = () => (g: (x: Item) => Item) => g({ id: 8, name: "z" }).id;
    const a: any = mk2;
    return a()((x: any) => fresh(6));
  },
  call: () => {
    class Bag { each(f: (x: Item) => number): number { return f({ id: 4, name: "q" }); } } const b = new Bag();
    const g: any = b.each;
    return g.call(b, (x: any) => x.id);
  },
  method: () => {
    class Bag { each(f: (x: Item) => number): number { return f({ id: 4, name: "q" }); } } const b = new Bag();
    const g: any = b.each.bind(b);
    return g((x: any) => x.id);
  },
  super: () => {
    class A { run(f: (x: Item) => Item) { return f({ id: 1, name: "q" }).id; } } class B extends A { run(f: (x: Item) => Item) { return super.run(f) + 1; } } const o: any = new B();
    return o.run((x: any) => fresh(5));
  },
  emit: () => {
    class E { on(n: string, f: (...a: any[]) => void) { this.h[n] = f; return this; } h: Record<string, (...a: any[]) => void> = {}; emit(n: string, ...a: any[]) { this.h[n](...a); } } let r = 0;
    const e = new E();
    e.on("x", (i: Item) => { r += i.id; });
    e.emit("x", fresh(5));
    return r;
  },
};
for (const k of Object.keys(cases)) console.log(k, cases[k]());
