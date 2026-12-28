const m: WeakMap<object, string> = new WeakMap<object, string>();
function App(): string { return "x"; }
class C { f(): void {} }
const c = new C();
m.set(App as object, "app");
m.set(c.f as object, "f");
const s = new WeakSet<object>(); s.add(App as object);
const r = new WeakRef<object>(App as object);
let keep: number[][] = [];
await new Promise<void>((ok) => setTimeout(ok, 1));
for (let i = 0; i < 20000; i++) { keep = [[i], [i + 1]]; }
await new Promise<void>((ok) => setTimeout(ok, 1));
console.log(m.get(App as object), m.get(c.f as object), s.has(App as object), r.deref() === App);
// Properties of a function, set through `any`, are the function's.
const p: any = App;
p.label = "named";
for (let i = 0; i < 20000; i++) { keep = [[i], [i + 1]]; }
await new Promise<void>((ok) => setTimeout(ok, 1));
const q: any = App;
console.log(q.label);
