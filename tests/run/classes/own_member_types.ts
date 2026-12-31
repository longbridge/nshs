// The types of a class's own members in its declaration: `B["opts"]` in `B`.
{
  class A {
    cb?: A["run"];
    run(n: number): string {
      return "r" + n;
    }
    next: A["count"] = 2;
    count = 1 as number;
    get v(): A["count"] {
      return this.count;
    }
    set(k: A["count"]): A["next"] {
      this.count = k;
      return this.next;
    }
    use(): string {
      return (this.cb ?? ((n) => "d" + n))(this.v);
    }
  }
  const a = new A();
  console.log(a.use());
  a.cb = (n) => "cb" + n;
  console.log(a.use(), a.set(5), a.v);
  class Emitter<E extends { type: string }> {
    private hs: Emitter<E>["handler"][] = [];
    handler: (e: E) => void = () => {};
    on(h: Emitter<E>["handler"]) {
      this.hs.push(h);
    }
    emit(e: E) {
      for (const h of this.hs) h(e);
    }
  }
  const e = new Emitter<{ type: string; n: number }>();
  e.on((x) => console.log(x.type, x.n));
  e.emit({ type: "t", n: 1 });
  class B {
    opts: { a: number; s?: string } = { a: 1 };
    with(o: B["opts"]): this {
      this.opts = o;
      return this;
    }
    static of(o: B["opts"]) {
      return new B().with(o);
    }
    a(): B["opts"]["a"] {
      return this.opts.a;
    }
  }
  console.log(B.of({ a: 3 }).a());
}
{
  class Cfg {
    a = 1;
    b?: string;
    prev?: Partial<Cfg>;
    with(o: Partial<Cfg>): Cfg {
      const c = new Cfg();
      c.a = o.a ?? this.a;
      c.b = o.b ?? this.b;
      c.prev = this;
      return c;
    }
    get<K extends keyof Cfg>(k: K): Cfg[K] {
      return (this as Cfg)[k];
    }
  }
  const c = new Cfg().with({ b: "x" });
  console.log(c.a, c.b, c.prev?.a, c.get("b"));
  class K {
    a = 1;
    b = "s";
    key: keyof K = "a";
    read(k: "a" | "b"): K["a" | "b"] {
      return this[k];
    }
  }
  const k = new K();
  k.key = "b";
  console.log(k.key, k.read("b"), k.read(k.key as "b"));
  class P {
    protected id: number = 1;
    run(x: P["name"]): P["name"] {
      return x + this.id;
    }
    name = "p";
  }
  class Q extends P {
    other: Q["name"] = "q";
    nick: P["name"] = "n";
    own: Q["other"][] = [this.other];
  }
  const q = new Q();
  console.log(q.run(q.other), q.nick, q.own);
  class M {
    x: N["y"] = 1;
    w: N["z"] = "w";
  }
  class N {
    y: number = 2;
    z: M["v"] = "z";
    m: M | null = null;
  }
  interface M {
    v: string;
  }
  console.log(new M().x, new N().z);
  class Ctor {
    constructor(
      public opts: { n: number },
      private cb: Ctor["opts"] = opts,
    ) {}
    sum(): Ctor["opts"]["n"] {
      return this.opts.n + this.cb.n;
    }
  }
  console.log(new Ctor({ n: 2 }).sum());
  class S {
    private static cache: Map<string, S["val"]> = new Map();
    val: { t: number } = { t: 4 };
    static put(k: string, v: S["val"]) {
      S.cache.set(k, v);
      return S.cache.get(k)?.t;
    }
  }
  console.log(S.put("a", { t: 9 }));
}
{
  class G<T> {
    v: T;
    constructor(v: T) {
      this.v = v;
    }
    async impl(n: T, ...r: number[]) {
      return [this.v, n, r.length];
    }
    abs?: G<T>["impl"];
    get m(): G<T>["impl"] {
      return this.abs ?? this.impl;
    }
    set m(f) {
      this.abs = f;
    }
  }
  const g = new G("a");
  console.log(await g.m("b", 1, 2));
  g.m = async (n) => [n];
  console.log(await g.m("c"));
  const h = g.m;
  console.log(await h("z"));
}
{
  class P {
    constructor(protected id = 1) {}
    run(x: P["name"]): P["name"] {
      return x + this.id;
    }
    name = "p";
    list = [1];
  }
  class Q extends P {
    other: Q["name"] = "q";
    nick: P["name"] = "n";
    own: Q["other"][] = [this.other];
    ns: Q["list"] = this.list.concat(2);
    at(i: number): Q["list"][number] {
      return this.ns[i];
    }
  }
  const q = new Q();
  console.log(q.run(q.other), q.nick, q.own, q.at(1));
  class Tree {
    kids: Tree["self"][] = [];
    self: Tree | null = null;
    walk(f: Tree["visit"]): void {
      f(this);
      for (const k of this.kids) k?.walk(f);
    }
    visit(t: Tree) {
      console.log(t.kids.length);
    }
  }
  const t = new Tree();
  t.kids.push(new Tree(), null);
  t.walk(t.visit);
  class Fn {
    static make(): Fn {
      return new Fn();
    }
    go = (n: number) => n + 1;
    wrap(f: Fn["go"]): Fn["go"] {
      return (n) => f(this.go(n));
    }
  }
  console.log(Fn.make().wrap((n) => n * 10)(1));
  type Keys = Exclude<keyof Fn, "wrap">;
  const ks: Keys = "go";
  console.log(ks);
}
