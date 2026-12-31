// Static fields are narrowed like other places, by conditions and by what is
// written to them; static functions are called. Static methods are set.
class S3 { static f: ((n: number) => number) | undefined = undefined; static g?: () => string; static k = 5; static go() { if (S3.f !== undefined) return S3.f(3); return -1; } static go2() { if (this.f) return this.f(3) + this.k; return -1; } }
console.log(S3.go(), S3.go2()); S3.f = (n) => n * 2; console.log(S3.go(), S3.go2(), S3.f(9)); if (S3.g) console.log(S3.g()); S3.g = () => "g"; if (S3.g) console.log(S3.g());
class S4 { static f: (n: number) => number = (n) => n; static s: string | undefined = "x"; static t() { if (S4.s !== undefined) return S4.s.length; return 0; } }
console.log(S4.f(3), S4.t());
class S5 { static i: S5 | undefined; v = 3; static get() { if (S5.i === undefined) S5.i = new S5(); return S5.i; } static get2() { if (!S5.i) { S5.i = new S5(); } return S5.i.v; } static get3() { return S5.i ??= new S5(); } }
console.log(S5.get().v, S5.get2(), S5.get3() === S5.get());
class Cd { static k = 1; static make(n: number) { return n + Cd.k; } } Cd.make = (n) => n * 100; console.log(Cd.make(2));
class Cache { static a: string | null = null; static n: number | undefined; static list?: number[]; static readonly m: Map<string, number> | undefined = new Map();
  static load() { this.a = "v"; return this.a.length; } static bump() { Cache.n ??= 1; Cache.n++; return Cache.n + 1; }
  static add(x: number) { if (!this.list) this.list = []; this.list.push(x); for (let i = 0; i < 2; i++) { if (this.list === undefined) this.list = [9]; this.list.push(i); } return this.list!.length; }
  static reset() { this.a = null; this.n = undefined; } static read() { while (this.a !== null) { const l: number = this.a.length; this.a = l > 1 ? this.a.slice(1) : null; } return this.a; } }
console.log(Cache.load(), Cache.bump(), Cache.bump(), Cache.add(1), Cache.read()); Cache.reset(); console.log(Cache.a, Cache.n, Cache.bump());
if (Cache.m) { Cache.m.set("k", 1); console.log(Cache.m.size, Cache.m.get("k")); }
class D extends Cache { static own: { v: number | null } = { v: null }; static f() { if (D.own.v === null) D.own.v = 4; D.own = { v: D.own.v + 1 }; return D.own.v; } } D.a = "zz"; if (D.a !== null) console.log(D.a.length, Cache.a, D.f());
