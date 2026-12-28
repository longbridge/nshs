// Symbols as keys.
export {};
const k = Symbol("kk");
const r: any = {};
r[k] = 3;
console.log(r[k]);
console.log(r);
console.log(Object.keys(r), k in r);
{
  const TAG = Symbol("tag");
  const REG = Symbol.for("app.x");
  const alias = TAG;
  class M {
    [TAG] = "m";
    [REG]() {
      return "reg";
    }
    n = 1;
  }
  const m = new M();
  const am: any = m;
  console.log(am[TAG], am[REG](), m[TAG], Object.hasOwn(m, TAG), TAG in m, REG in m);
  const d: Record<string | symbol, number> = { a: 1 };
  d[TAG] = 2;
  d[Symbol.for("app.x")] = 3;
  d[Symbol.iterator] = 4;
  console.log(d, d[alias], d[REG]);
  const keys: symbol[] = [];
  for (let i = 0; i < 3; i++) {
    const s = Symbol("k" + i);
    keys.push(s);
    d[s] = i * 10;
  }
  console.log(keys.map((k) => d[k]), Object.getOwnPropertySymbols(d).length, Object.getOwnPropertySymbols(d)[0] === TAG);
  for (const k in d) console.log(k);
  console.log(JSON.stringify(d), Object.keys(d), Object.values(d));
  const copy = { ...d };
  console.log(copy[keys[2]], Object.assign({} as Record<symbol, number>, d)[TAG]);
  delete d[keys[2]];
  console.log(keys[2] in d, d[keys[2]] ?? "gone");
  function f() {
    const loc = Symbol("loc");
    const o: any = {};
    o[loc] = 1;
    const o2 = {
      [loc]: 5,
      x: 1
    };
    return [
      o[loc],
      o2[loc],
      loc in o2,
      Object.keys(o2)
    ];
  }
  console.log(f(), f());
  const events: {
    [e: string]: string;
    [TAG]: string;
  } = {
    a: "x",
    [TAG]: "t"
  };
  console.log(events[TAG], events.a);
  console.log(TAG.description, TAG.toString(), String(REG));
  const w = new WeakMap<object, number>();
  w.set(m, 1);
  console.log(w.get(m));
  const k2: PropertyKey = TAG;
  console.log(am[k2], typeof k2);
  const e = Object.entries({
    [TAG]: 1,
    z: 2
  });
  console.log(e, { "@@x": 1 });
  function pick(o: any, k: any) {
    return o[k];
  }
  console.log(pick(m, TAG), pick([1, 2], 1), pick({ a: 3 }, "a"), pick(d, REG));
}
{
  const REG = Symbol.for("app.x");
  const T2 = Symbol("t2");
  class M {
    [REG]() {
      return "reg";
    }
    [T2]() {
      return "t2";
    }
  }
  const m = new M();
  console.log(m[REG](), m[T2]());
  const am: any = m;
  console.log(am[T2]());
  console.log(am[REG]());
}
{
  const s1 = Symbol("one");
  const s2: symbol = Symbol("two");
  const r: Record<symbol, number> = {};
  r[s1] = 1;
  r[s2] = 2;
  console.log(r[s1], r[s2], s2 in r, Object.getOwnPropertySymbols(r).length);
  const o: {
    [k: symbol]: string;
    a: number;
  } = { a: 1 };
  o[s2] = "q";
  console.log(o[s2], o.a, Object.keys(o));
  delete r[s1];
  console.log(r[s1]);
  const p: Record<PropertyKey, unknown> = { b: 2 };
  p[s1] = "s";
  p[3] = "n";
  console.log(p[s1], p[3], p.b);
}
{
  const a = Symbol("a");
  const r: Record<symbol, number> = {};
  r[a] = 1;
  r[a]++;
  console.log(r[a], r);
}
{
  const s: unique symbol = Symbol("s");
  const o = { [s]: 1 };
  console.log(o[s]);
}
