// Methods set through `any`, by names the program has: the object has its own
// then. Those of a prototype that the program names can be replaced, too. By
// other names, and for accessors it is an error rather than a call of the old
// one.
class A {
  n = 1;
  f(): number { return this.n; }
  get x(): number { return this.n; }
}
class B extends A {}
interface I { f(): number }

function attempt(what: string, run: () => void): void {
  try {
    run();
    console.log(what, "done");
  } catch (e) {
    console.log(what, (e as Error).name + ": " + (e as Error).message);
  }
}

const a = new A();
const b = new B();
class D { h(): number { return 1; } }
const d = new D();
const i: I = { f() { return 1; } };
attempt("class", () => { (a as any).f = () => 2; });
attempt("inherited", () => { (b as any).f = () => 2; });
attempt("literal", () => { (i as any).f = () => 2; });
attempt("literal deleted", () => { delete (i as any).f; });
attempt("getter", () => { (a as any).x = 2; });
attempt("assign", () => { Object.assign(a, { f: () => 2 }); });
attempt("define", () => { Object.defineProperty(a, "f", { value: () => 2 }); });
attempt("prototype", () => { (A.prototype as any).f = () => 2; });
attempt("constructor", () => { (a.constructor as any).n = 2; });
for (const name of ["h", "k"]) {
  attempt("by name " + name, () => { (d as any)[name] = () => 2; });
}
attempt("class deleted", () => { delete (a as any).f; });
attempt("other", () => { (a as any).g = () => 3; });
console.log(a.f(), b.f(), d.h(), typeof i.f, (a as any).g(), Object.keys(a), Object.keys(b), Object.keys(i));
