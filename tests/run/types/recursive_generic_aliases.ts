export {}; type A<T> = { b: B<T>[]; v: T }; type B<T> = { a?: A<T> }; const a: A<string> = { b: [{ a: { b: [], v: "in" } }], v: "o" }; console.log(a.b[0].a?.v);
type L<T> = { v: T; next: L<T> | null }; function len<T>(l: L<T> | null): number { return l ? 1 + len(l.next) : 0; } console.log(len({ v: 1, next: { v: 2, next: null } }));
type W<T> = { name: string } & { kids: W<T>[]; v: T }; const w: W<number> = { name: "w", kids: [{ name: "k", kids: [], v: 2 }], v: 1 }; console.log(w.kids[0].v);
type Ctx<S> = { state: S; set(f: (c: Ctx<S>) => S): Ctx<S> }; const mk = <S>(state: S): Ctx<S> => ({ state, set(f) { return mk(f(this)); } }); console.log(mk(1).set((c) => c.state + 1).state);
type Menu = { label: string; sub?: Menu[] }; const flat = (m: Menu): string[] => [m.label, ...(m.sub ?? []).flatMap(flat)]; console.log(flat({ label: "a", sub: [{ label: "b" }] }));
type Base2 = { id: number }; type N2 = Base2 & { kids: N2[] }; const n2: N2 = { id: 1, kids: [{ id: 2, kids: [] }] }; console.log(n2.kids[0].id);
type Tree2<T> = { v: T; kids?: Tree2<T>[] }; const walk2 = <T>(t: Tree2<T>, f: (v: T) => void): void => { f(t.v); t.kids?.forEach((k) => walk2(k, f)); }; walk2({ v: 1, kids: [{ v: 2 }] }, (v) => console.log(v));
