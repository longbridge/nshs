export {};
{
class A { protected n = 1; protected static s = 2; } class B<T> extends A { v: T; constructor(v: T) { super(); this.v = v; } static sum<U>(a: B<U>, b: B<string>): number { return a.n + b.n + B.s; } add(o: B<number>): number { return this.n + o.n; } } console.log(B.sum(new B(1), new B("a")), new B("x").add(new B(3)));
const p: Promise<any> = Promise.resolve({ a: 1 }); p.then((x) => console.log(x.a));
const u: any = Promise.resolve("s"); (u as Promise<string>).then((s) => console.log(s.length)).catch(() => 1).finally(() => console.log("fin")); (u as Promise<unknown>).then((v) => { throw new Error(String(v)); }).catch((e) => console.log(e.message));
}
{
class A { static s = 2; static f() { return "A.f"; } static g<T>(x: T) { return x; } } class B<T> extends A { v!: T; static t = 3; static f() { return "B.f"; } static h() { return B.s + B.t; } } class C<T> extends B<T> { static k() { return C.s + C.t; } } console.log(B.s, B.f(), B.h(), C.k(), C.f(), C.s); class D extends B<number> {} console.log(D.s, D.t, D.f(), B.g(3)); const K = B<string>; console.log(new K() instanceof A);
}
{
class B<T> { v!: T; static t = 3; static m = new Map<string, number>(); static f() { return "B.f" + B.t; } } class D extends B<number> {} console.log(D.t, B.t, D.f()); D.m.set("a", 1); console.log(B.m.size, D.m === B.m); B.t = 9; console.log(D.t);
class R<T> { static all: R<string>[] = []; static first: Sub | null = null; static #n = 0; v: T; constructor(v: T) { this.v = v; R.#n++; } static count() { return R.#n; } static make<U>(v: U) { return new R<U>(v); } static self() { return this.#n + this.count(); } } class Sub extends R<string> { static who() { return Sub.count() + super.count(); } } R.all.push(new R("a")); R.first = new Sub("b"); console.log(R.count(), Sub.count(), Sub.who(), Sub.all.length, Sub.first?.v, Sub.make(3).v, R.self(), R.all === Sub.all);
}
