// Methods given to a class by its prototype, in place of those it declares.
export {};
interface Named { name(): string }
class A implements Named {
  static made = 0;
  n: number;
  readonly label = "A" + ++A.made;
  constructor(n: number) { this.n = n; }
  name() { return "a" + this.n; }
  add(x: number, y = 1, ...rest: number[]): number { return this.n + x + y + rest.length; }
  twice(): string { return this.name() + this.name(); }
  chain(): this { this.n += 1; return this; }
  async later(ms?: number): Promise<string> { return "later" + (ms ?? "none"); }
  private hidden(): number { return 1; }
  peek() { return this.hidden(); }
  quiet(): void { this.n = 0; }
}
class B extends A {
  name() { return "b(" + super.name() + ")"; }
}
class C extends B {}
const a = new A(1), b = new B(2), c = new C(3);
const all: Named[] = [a, b, c];
const names = () => all.map((x) => x.name()).join(" ");
console.log(names(), a.twice(), b.twice());

// Around the one written.
const { name, add } = A.prototype;
A.prototype.name = function () { return "<" + name.call(this) + ">"; };
console.log(names(), a.twice(), b.twice());
A.prototype.add = function (x, y, ...rest) { return add.call(this, x, y, ...rest) * 10 + this.n; };
console.log(a.add(1), a.add(1, 2), c.add(1, 2, 3, 4), add.call(a, 1));

// Of a subclass, too: each has its own.
const inB = B.prototype.name;
B.prototype.name = function () { return "[" + inB.call(this) + "]"; };
console.log(names(), c.twice());
const before = A.prototype.name;
A.prototype.name = () => "arrow";
console.log(names(), A.prototype.name.call(a));
A.prototype.name = before;
B.prototype.name = inB;
console.log(names(), A.prototype.name === before, B.prototype.name === inB);
A.prototype.name = name;
console.log(names());

// Fewer parameters, `this` as the result, promises, no result.
A.prototype.chain = function () { this.n += 10; return this; };
console.log(a.chain().chain().n, b.chain().name());
const later = A.prototype.later;
A.prototype.later = async function (ms) { return "x" + (await later.call(this, ms)); };
a.later(5).then((s) => { console.log(s); return b.later(); }).then(console.log);
let calls = 0;
A.prototype.quiet = function () { calls++; };
a.quiet(); c.quiet();
console.log(a.n, c.n, calls, a.peek());

// Through an interface or any.
(A.prototype as any).name = function (this: A) { return "any" + this.n; };
const x: any = a;
console.log(x.name(), names(), ((o: Named) => o.name())(a));
console.log(Object.keys(a).join(), Object.keys(A).join(), JSON.stringify(a), a.label);

function spy(): string[] {
  class Local { hi(who: string) { return "hi " + who; } }
  const seen: string[] = [];
  const hi = Local.prototype.hi;
  Local.prototype.hi = function (who) { seen.push(who); return hi.call(this, who); };
  new Local().hi("x"); new Local().hi("y");
  return seen;
}
console.log(spy());
