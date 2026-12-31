// Values of type any given to URL and URLSearchParams convert to text, or are the collection they are; those given to the
// functions of Node.js throw.
import { URL, URLSearchParams } from "url";
import { Buffer } from "buffer";

const o: any = JSON.parse(
  '{"n":3,"on":true,"s":"x","z":null,"m":{"a":1,"b":"t"},"ps":[["a","1"],["b","2"]],"pn":[["a",1],[2,false]]}',
);

const p = new URLSearchParams("a=1&3=4");
console.log(p.get(o.n), p.has(o.n), p.getAll(o.n), p.has("a", o.n));
p.append(o.n, o.on);
p.set("k", o.z);
p.delete("a", o.missing);
console.log(p.toString());

const f = (x: any) => new URLSearchParams(x).toString();
console.log(f("a=1"), f({ q: 1, r: null }), f([["z", true]]), f(5), f(undefined) === "", f(new URLSearchParams("u=1")));
console.log(f(o.ps), f(o.pn), f(o.m), f(new Map<string, any>([["m", 1]])));
console.log(new URL(o.s, "http://a/b").href, new URL(o.n, new URL("http://q/r") as any).href);

const q = { a: o.n, b: "k" };
const r: Record<string, any> = { a: o.on };
const pairs: any[] = o.pn;
const map = new Map<string, any>([["a", 1], ["b", null]]);
console.log(f(q), String(new URLSearchParams(q)), String(new URLSearchParams(r)), String(new URLSearchParams(pairs)));
console.log(String(new URLSearchParams([["a", o.n], ["b", o.on ? o.s : "no"]])), String(new URLSearchParams(Object.entries(o.m))));
console.log(pairs, q, r, String(new URLSearchParams(map as any)));

const u = new URL("http://a/b");
u.port = o.n;
u.pathname = o.on;
u.hash = o.z;
console.log(u.href);

const params: any = p;
console.log(Object.fromEntries(params), Object.fromEntries(p), [...params], new Map(params));

try {
  console.log(Buffer.byteLength(o.n));
} catch (e) {
  console.log((e as Error).name);
}
