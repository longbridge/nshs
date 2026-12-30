// What TypeScript knows of a variable: from the value it was given, and from
// a condition kept in another.
{
type C = { a: number };
function make(a: number): C { return { a }; }
function f() {
  let fresh: C | null = make(1);
  const box = [make(0)];
  box.push(fresh);
  console.log(fresh.a);
  const later = () => { if (fresh) { console.log(fresh.a); } fresh = null; };
  later(); later();
}
f();
}
{
type A = { m: { id: number }; goOn: boolean };
function f(again?: A) {
  const old = again?.m;
  if (!old) console.log("none");
  else console.log(old.id, again.goOn);
  const id = old ? again.m.id : -1;
  console.log(id);
}
f(); f({ m: { id: 3 }, goOn: true });
}
{
type A = { m: { id: number }; goOn: boolean };
const run = (f: () => void) => f();
const each = (id: number, f: (m: string) => object) => f(String(id));
const reply = async (n: number, again?: A) => {
  const old = again?.m;
  run(() => {
    if (!old) console.log("none");
    else each(old.id, (m) => { const o = { m, ...(again.goOn ? {} : { model: n }) }; console.log(JSON.stringify(o)); return o; });
  });
  await null;
  console.log(old ? again.goOn : "no");
};
function sync(n: number, again?: A) {
  const old = again?.m;
  run(() => {
    if (!old) console.log("none");
    else each(old.id, (m) => { console.log(m, again.goOn); return {}; });
  });
}
sync(1); sync(1, { m: { id: 3 }, goOn: true });
reply(1).then(() => reply(2, { m: { id: 3 }, goOn: true })).then(() => reply(2, { m: { id: 3 }, goOn: false }));
}
{
type A = { x: number } | null;
const run = (f: () => void) => f();
function f(a: A, b: A) {
  const ok = a !== null;
  { const a: A = b; if (ok) console.log(a === null ? "null" : a.x); }
  run(() => { const a: A = b; if (ok) console.log(a === null ? "null" : a.x); });
  { const a: A = b; run(() => { if (ok) console.log(a === null ? "null" : a.x); }); }
  run(() => { if (ok) console.log(a.x); });
}
f({ x: 1 }, null);
f({ x: 1 }, { x: 2 });
}
