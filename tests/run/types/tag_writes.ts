// A property that tells the objects of a union apart takes no other value, also
// when it is written through a wider type: what is read after narrowing would be
// of another class.
interface K { kind: string }
class Circle { kind: "circle" = "circle"; radius = 7 }
class Square { kind: "square" = "square"; side = 9 }
class Base { kind: string = "b" } class Der extends Base { kind: "d" | "e" = "d"; q = 5 }
type S = Circle | Square | Der;
function f(s: S) { switch (s.kind) { case "circle": return s.radius; case "square": return s.side; default: return s.q; } }
function set(k: K, v: string) { k.kind = v; }
const t = (g: () => void) => { try { g(); console.log("ok"); } catch (e) { console.log((e as Error).name + ": " + (e as Error).message); } };
const c = new Circle(), d = new Der();
t(() => set(c, "square")); console.log(c.kind, f(c));
t(() => set(c, "circle")); t(() => set(d, "e")); t(() => set(d, "circle")); console.log(d.kind, f(d));
t(() => { (c as any).kind = "square"; }); t(() => { Object.assign(c, { kind: "square" }); });
t(() => { Object.defineProperty(c, "kind", { value: "square" }); });
console.log(f(c), f(new Square()));
const plain = new Base(); set(plain, "anything"); console.log(plain.kind);
type O = { kind: "x"; a: number } | { kind: "y"; b: number }; const o: O = { kind: "x", a: 1 } as O;
const g = (o: O) => o.kind === "x" ? o.a : o.b; t(() => set(o, "y")); console.log(o.kind, g(o));
