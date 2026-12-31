// Optional function properties and methods of an interface are written as any
// property, whatever objects there are: fields, methods, neither.
interface P { v: number; f?: (n: string) => number; m?(n: string): number }
class A implements P { v = 1; f?: (n: string) => number; }
class M implements P { v = 2; m(n: string) { return n.length * 10 + this.v; } }
class N implements P { v = 3; }
const l: P[] = [new A(), new M(), new N(), { v: 4 }, { v: 5, f: (n) => 1 }, { v: 6, m(n) { return this.v; } }];
for (const p of l) p.f = (n) => n.length + p.v;
console.log(l.map((p) => p.f!("abc")).join(), JSON.stringify(l), l.map((p) => Object.keys(p).join("|")).join(" "));
l[2].m = (n) => 7; l[3].m = function (this: P, n: string) { return this.v * 100; }; console.log(l.map((p) => p.m?.("abc")).join());
l[2].f = undefined; delete l[3].f; console.log(l[2].f, "f" in l[2], "f" in l[3], l[3].f?.("x"));
const g: NonNullable<P["f"]> = (n) => 9; l[0].f = g; console.log(l[0].f === g, l[0].f("")); const a = l[0] as A; console.log(a.f === g);
interface Sock { onmessage?: (e: { data: string }) => void; onclose?: () => void; send(s: string): void }
function open(): Sock { const s: Sock = { send(x) { s.onmessage?.({ data: x + "!" }); s.onclose?.(); } }; return s; }
const s = open(); let got = ""; s.onmessage = (e) => { got += e.data; }; s.send("hi"); s.onclose = () => { got += "."; }; s.send("yo"); console.log(got);
s.onclose ??= () => {}; const { onclose } = s; onclose?.(); console.log(got);
interface Ro { readonly f?: () => number } const ro: Ro = { f: () => 1 }; console.log(ro.f!());
const copy = { ...s, extra: 1 }; copy.onmessage = undefined; console.log(typeof s.onmessage, Object.keys(copy).join());
