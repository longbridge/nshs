// A class's fields in the types of its own methods, `Partial` of it and `Object.assign`.

// Partial outside.
{
  class P { x = 1; y = "q"; z?: number; m() { return this.x; } } function mk(o: Partial<P>) { return Object.assign(new P(), o); } const p = mk({ x: 3 }); console.log(p, p.m());
}

// Partial typed fields ctor.
{
  class P { x: number = 1; y: string = "q"; constructor(o?: Partial<P>) { Object.assign(this, o); } } console.log(new P({ y: "w" }), new P());
}

// Partial inferred fields ctor.
{
  class P { x = 1; y = "q"; constructor(o?: Partial<P>) { Object.assign(this, o); } } console.log(new P({ y: "w" }), new P());
}

// Partial method.
{
  class P { x: number = 1; y: string = "q"; update(o: Partial<P>): this { Object.assign(this, o); return this; } with(o: Partial<Omit<P, "x">>): P { const n = new P(); return Object.assign(n, this, o); } } console.log(new P().update({ x: 5 }), new P().with({ y: "k" }));
}

// Pick keyof method.
{
  class P { x: number = 1; y: string = "q"; get<K extends keyof P>(k: K): P[K] { return this[k]; } set(k: "x" | "y", v: any) { (this as any)[k] = v; } pick(k: keyof P) { return this[k]; } } const p = new P(); p.set("x", 4); console.log(p.get("x"), p.get("y").length, p.pick("y"));
}

// Assign any.
{
  class P { x = 1; y = "q"; } const p = Object.assign(new P(), JSON.parse('{"x":4,"z":1}')); console.log(p, p.x, p instanceof P); const q = Object.assign({}, p, JSON.parse('{"w":[1]}')); console.log(q, q.w[0]);
}

// Interface methods from json.
{
  interface S { id: number; run?(): void } const s = JSON.parse('{"id":1}') as S; s.run?.(); console.log(s.run === undefined, s);
}

// No z.
{
  class P { x = 1; m() { return this.x; } } function mk(o: Partial<P>) { return Object.assign(new P(), o); } const p = mk({ x: 3 }); console.log(p, p.m());
}

// No m.
{
  class P { x = 1; z?: number; } function mk(o: Partial<P>) { return Object.assign(new P(), o); } const p = mk({ x: 3 }); console.log(p);
}

// Partial x.
{
  class P { x = 1; } function mk(o: Partial<P>) { return Object.assign(new P(), o); } const p = mk({ x: 3 }); console.log(p);
}

// Typed method.
{
  class P { x = 1; m(): number { return this.x; } } function mk(o: Partial<P>) { return Object.assign(new P(), o); } const p = mk({ x: 3 }); console.log(p, p.m());
}

// Error ext.
{
  const e = new Error("x") as Error & { code?: string }; e.code = "E"; console.log(e.code, Object.assign(new Error("m"), { status: 404 }).status);
}
