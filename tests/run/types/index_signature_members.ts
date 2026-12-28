// Index signatures next to other members: properties read, written, deleted
// and listed by name.
type Sel<R> = { input?: R; [key: string]: R | undefined };
const s: Sel<number> = { input: 1, other: 2 };
console.log(s.input, s.other, s["other"], s.missing, Object.keys(s), JSON.stringify(s));
interface S<T> {
  macos?: T;
  default?: T;
  [other: string]: T | undefined;
}
function pick<T>(x: S<T>, os: string): T | undefined {
  return x[os] ?? x.default;
}
console.log(
  pick({ macos: "m", default: "d" }, "macos"),
  pick({ macos: "m", default: "d" }, "linux"),
  pick({ default: 3, linux: 4 }, "linux"),
);
s.input = 5;
s.fresh = 6;
s["k" + 1] = 7;
const k: string = "input";
s[k] = 8;
console.log(JSON.stringify(s), s.input, s[k], Object.entries(s));
for (const key in s) console.log(key, s[key]);
delete s.other;
delete s[k];
console.log(JSON.stringify(s), "input" in s, "fresh" in s, s.input);
type RS = Record<string, number> & { size: number };
const rs: RS = Object.assign({ a: 1, b: 2 }, { size: 2 });
console.log(rs.size, rs.a, rs["b"], Object.keys(rs));
rs.size = 3;
rs.c = 4;
rs.c += 2;
rs["a"]++;
console.log(JSON.stringify(rs));
interface Style {
  color: string;
  width?: number;
  [k: string]: string | number | undefined;
}
const st: Style = { color: "red", margin: 3 };
const st2: Style = { ...st, width: 4, pad: "x" };
console.log(Object.entries(st2).sort(), st2.color.length, st2.pad, st2.width);
const { color, ...rest } = st2;
console.log(color, Object.keys(rest).sort(), rest.margin, rest.width);
const copy = { ...st };
copy.more = 1;
console.log(copy.margin, copy, st);
function total(x: { [k: string]: number }): number {
  let n = 0;
  for (const k in x) n += x[k];
  return n;
}
console.log(total(rs));
interface NumIdx {
  [i: number]: string;
  length: number;
}
const ni: NumIdx = ["a", "b"];
console.log(ni[1], ni.length);
class Holder {
  constructor(public opts: S<string>) {}
  get(k: string) {
    return this.opts[k];
  }
}
console.log(new Holder({ macos: "x", q: "y" }).get("q"));
const empty: Sel<string> = {};
empty.input = "i";
empty.z = "zz";
console.log(empty, Object.keys(empty).length);
const u: unknown = s;
const a: any = s;
console.log(JSON.stringify(u), a.fresh, a.k1);
const p: S<number> = JSON.parse('{"macos":1,"w":2}');
console.log(p.macos, p.w, p["w"], p.default);
