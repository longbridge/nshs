// Methods of prototypes as values: the same as those of the objects that have
// them, and what they were when read, also after the program replaced them.
{
  class Store {
    n = 1;
    save(x: number): string { return "old" + (x + this.n); }
    other() { return this.save(1); }
  }
  class Sub extends Store { save(x: number): string { return "sub" + super.save(x); } }
  const s = new Store(), sub = new Sub();
  const before = s.save, subBefore = sub.save;
  const bound = s.save.bind(s);
  const { save } = Store.prototype;
  Store.prototype.save = function (x) { return "new" + save.call(this, x); };
  console.log(before.call(s, 1), subBefore.call(sub, 2), bound(3), s.save(4), sub.save(5), s.other());
  console.log(s.save === before, s.save === Store.prototype.save, save === before, before.name, s.save.name);
  const b: Store = sub; const r = b.save; Sub.prototype.save = () => "s2"; console.log(r.call(b, 1), b.save(1), sub.other());
  s.save = (x) => "own" + x;
  console.log(s.save(1), s.other(), new Store().save(1), Object.keys(s));
  interface Saver { save(x: number): string }
  const i: Saver = new Store(); const f = i.save; console.log(f.call(i as Store, 9), i.save(9));
  const a: any = new Store(); const g = a.save; Store.prototype.save = () => "third"; console.log(g.call(a, 1), a.save(1));
}
{
  class S { save(x: number) { return x; } static make() { return new S(); } }
  class T extends S {}
  const { save } = S.prototype; const s = new S(), t = new T();
  console.log(save === s.save, S.prototype.save === s.save, t.save === s.save, T.prototype.save === S.prototype.save, S.prototype.save === S.prototype.save);
  const m = new Map<unknown, number>([[s.save, 1]]); console.log(m.get(S.prototype.save), m.get(t.save), save.name, save.length);
}
{
  class S { save(x: number) { return x; } }
  const { save } = S.prototype; const s = new S();
  S.prototype.save = function (x) { return save.call(this, x) * 2; };
  const now = S.prototype.save; console.log(save === s.save, now === s.save, s.save(2), S.prototype.save === now, now.name, save.name);
}
{
  console.log(Array.prototype.slice === Array.prototype.slice, Array.prototype.slice === Array.prototype.map as any);
  const s = Array.prototype.slice, t = Array.prototype.slice; console.log(s === t, s.name);
  class A { m() { return 1; } } class B extends A { m() { return 2; } }
  console.log(A.prototype.m === B.prototype.m, new B().m === B.prototype.m, new B().m === A.prototype.m, new A().m === A.prototype.m);
  function f() { return A.prototype.m; } function g() { return A.prototype.m; } console.log(f() === g(), new Set([f(), g(), new A().m]).size);
  console.log(Object.prototype.hasOwnProperty === Object.prototype.hasOwnProperty, Object.prototype.hasOwnProperty.call({ a: 1 }, "a"));
}
