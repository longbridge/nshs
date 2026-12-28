// Values of `any` and unions in applications.
export {};
class M {
  go(x: number) {
    return x + 1;
  }
  two() {
    return 2;
  }
}
const a: any = new M();
const n: string = ["go", "two"][0];
console.log(a["two"](), a[n](4));
const t: any = { f(x: number) {
  return x * 2;
} };
console.log(t[["f"][0]](4));
const m = new M();
console.log((m as any)[["two"][0]]());
{
  const o: any = {};
  o.b = 1;
  o.a = {
    z: 1,
    y: [2]
  };
  o["c"] = 2;
  const t = {
    x: 1,
    ...o,
    k: 3
  };
  console.log(JSON.stringify(t), JSON.stringify(o));
}
interface Ev {
  a: number;
  b: string;
}
class Em<T> {
  private m: { [K in keyof T]?: ((v: T[K]) => void)[] } = {};
  on<K extends keyof T>(k: K, f: (v: T[K]) => void) {
    (this.m[k] ??= []).push(f);
  }
  emit<K extends keyof T>(k: K, v: T[K]) {
    this.m[k]?.forEach((f) => f(v));
  }
}
const e = new Em<Ev>();
e.on("a", (v) => console.log(v + 1));
e.emit("a", 2);
e.on("b", (s) => console.log(s.length));
e.emit("b", "abc");
type Json = string | number | boolean | null | Json[] | {
  [k: string]: Json;
};
const j: Json = JSON.parse("{\"a\":[1,{\"b\":null}]}");
console.log(j);
function walk(v: Json): number {
  if (Array.isArray(v)) return v.reduce<number>((a, x) => a + walk(x), 1);
  if (v && typeof v === "object") return Object.values(v).reduce<number>((a, x) => a + walk(x), 1);
  return 1;
}
console.log(walk(j));
{
  type Act = {
    type: "inc";
    by: number;
  } | {
    type: "set";
    value: number;
  } | {
    type: "reset";
  };
  const red = (s: number, a: Act): number => {
    switch (a.type) {
      case "inc": return s + a.by;
      case "set": return a.value;
      default: {
        const _n: {
          type: "reset";
        } = a;
        return 0;
      }
    }
  };
  console.log([{
    type: "inc",
    by: 2
  } as const, {
    type: "set",
    value: 9
  } as const].reduce<number>((s, a) => red(s, a), 1));
  const m = new Map<string, Act[]>([["a", [{ type: "reset" }]]]);
  console.log(m);
}
{
  interface L {
    length: number;
    at(i: number): number | undefined;
  }
  function n(x: number[] | L): number {
    return x.length;
  }
  console.log(n([1, 2]), n({
    length: 5,
    at: () => 1
  }));
}
interface P<T> {
  items: T[];
  onPick: (t: T) => void;
}
function component<X>(c: (p: X) => string, p: X): string {
  return c(p);
}
function Seg<T>(p: P<T>): string {
  p.onPick(p.items[0]);
  return String(p.items.length);
}
console.log(component(Seg, {
  items: [1, 2],
  onPick: (t) => console.log(t + 1)
}));
{
  class N {
    constructor(public t: string) {}
  }
  type El = N | string | null | El[] | (() => El);
  interface Page {
    header?: El;
    draw?: (n: number) => void;
    onLayout?: () => El;
  }
  const p: any = {
    header: () => new N("h"),
    draw: (n: number) => console.log("d", n),
    onLayout: () => "x"
  };
  const q = p as Page;
  const h = q.header;
  console.log(typeof h, typeof q.onLayout, typeof h === "function" ? (h() as N).t : "?");
  q.draw?.(2);
  const m: Page = Object.defineProperty({} as any, "header", {
    get: () => ["a", null],
    enumerable: true
  });
  console.log(Array.isArray(m.header));
}
