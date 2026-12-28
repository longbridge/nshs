// The properties an object has: absent optional ones are not listed, added
// and deleted ones move, integer keys come first.
interface Opt {
  a?: number;
  b?: string;
  c?: number;
}
function list(o: Opt): string {
  const seen: string[] = [];
  for (const k in o) seen.push(k);
  return [
    Object.keys(o).join(),
    seen.sort().join(),
    JSON.stringify(o),
    "a" in o,
    Object.hasOwn(o, "b"),
  ].join(" ");
}
const x: Opt = { c: 3, a: 1 };
console.log(list(x));
x.b = "B";
console.log(list(x), x);
delete x.c;
x.c = 5;
console.log(list(x), x);
console.log(list({}), list({ b: undefined }), {} as Opt);
const req = { a: 1, b: 2 };
const y = { ...req, a: 3 };
console.log(y, { ...{ c: 1 }, ...x });
const m: any = { z: 1, 2: "two", 1: "one" };
m.k = 0;
m[0] = "zero";
console.log(m, Object.keys(m), JSON.stringify(m));
const parsed = JSON.parse('{"c":1,"a":2}') as Opt;
console.log(list(parsed), parsed);
export {};
{
  class P {
    name?: string = "p";
    n = 1;
  }
  const p = new P();
  delete p.name;
  console.log(p, p.name, Object.keys(p));
  const u: P | { name?: string; k: number } = Math.random() < 2 ? { name: "q", k: 1 } : p;
  console.log(delete u.name, u, "name" in u);
  u.name = "again";
  console.log(u.name.length, u);
}
