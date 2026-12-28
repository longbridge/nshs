// Object types with an index signature in generics, mapped types,
// interfaces, classes and destructuring.
interface Opt {
  name: string;
  run?(): number;
  [key: string]: unknown;
}
const p: Opt = {
  name: "n",
  run() {
    return 4;
  },
  deep: { a: 1 },
  list: [1, 2],
};
console.log(p.name, p.run?.(), p.deep, JSON.stringify(p.list), typeof p.zip);
const key = "x" + 1;
const q: { a: number; [k: string]: number } = { a: 1, [key]: 2, b: 3 };
console.log(q, q[key], q.b);
if (typeof p.deep === "object" && p.deep) console.log(Object.keys(p.deep));
type Loose = { id: number } & { [k: string]: any };
const l: Loose = { id: 1, tag: "t", f: (n: number) => n + 1 };
console.log(l.id + 1, l.tag.length, l.f(2));
interface Base {
  [k: string]: string | number;
  id: number;
}
interface Derived extends Base {
  title: string;
}
const d: Derived = { id: 1, title: "T", more: "m" };
const b: Base = d;
b.id += 1;
b.title = "U";
console.log(d.id, d.title, b.more, "more" in b, "none" in b, Object.values(b));
function keys<T extends object>(o: T): (keyof T)[] {
  return Object.keys(o) as (keyof T)[];
}
console.log(keys(d));
type V = Base[string];
const v: V = "s";
const w: Base["id"] = 3;
console.log(v, w);
type P = Partial<Base>;
const pp: P = { x: "only" };
console.log(pp, pp.id, pp.x);
let n: Base | undefined;
const g = (): Base | undefined => n;
console.log(g()?.foo, g()?.["id"]);
n = d;
console.log(g()?.more, g()?.["id"]);
const m = new Map<string, Base>([["k", d]]);
console.log(m.get("k")!.more, m.get("k")!["title"]);
const dict: Record<string, number> = { a: 1, z: 2 };
const fromDict: { a?: number; [k: string]: number | undefined } = dict;
console.log(fromDict.a, fromDict.z, fromDict["q"]);
fromDict.w = 9;
console.log(dict.w);
class Env {
  vars: { PATH?: string; [n: string]: string | undefined } = {};
  set(n: string, x: string) {
    this.vars[n] = x;
  }
}
const env = new Env();
env.set("PATH", "/bin");
env.set("HOME", "/h");
console.log(env.vars.PATH, env.vars.HOME, env.vars);
for (const [k, x] of Object.entries(env.vars)) console.log(k, x);
const { PATH = "none", USER = "nobody", ...others } = env.vars;
console.log(PATH, USER, others);
q.a++;
q[key] *= 5;
q.nn ??= 7;
q["b"] -= 1;
console.log(q, q.zz === undefined);
if (env.vars.HOME) console.log(env.vars.HOME.length);
const arr: Base[] = [{ id: 1, k: "v" }, { id: 2 }];
console.log(
  arr.map((x) => x.k ?? "-"),
  arr,
);
console.log(Object.assign(q, { zzz: 1 }).zzz);
