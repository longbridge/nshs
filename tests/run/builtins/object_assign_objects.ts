// Object.assign on objects: the target itself, with the properties it does
// not declare.
const e = Object.assign(new Error("m"), { code: "E1" });
console.log(e.code, e.message, e instanceof Error);
interface NodeErr extends Error {
  code?: string;
}
const mk = (c: string): NodeErr => Object.assign(new Error("m" + c), { code: c });
console.log(mk("x").code);
const t = { a: 1 };
const r = Object.assign(t, { b: "q" });
console.log(r.b.length, r.a, Object.is(r, t), JSON.stringify(t));
const s = { a: 1, b: 2 };
console.log(Object.assign(s, { a: 5 }), s.a);
class C {
  x = 1;
  m() {
    return this.x;
  }
}
const c = Object.assign(new C(), { x: 9, y: 3 });
console.log(c.m(), c.y, c);
const m = Object.assign({ on: false } as { on: boolean; n?: number }, { n: 3 });
console.log(m);
