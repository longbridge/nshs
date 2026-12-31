// A method as written has its name in traces, and as a value, when another one
// was given to the class.
class A {
  f(n: number): number { if (n > 1) throw new Error("no"); return n; }
}
const f = A.prototype.f;
A.prototype.f = function (n) { return f.call(this, n + 1); };
try { new A().f(1); } catch (e) { console.log((e as Error).stack); }
console.log(f.name);
class B { g(): void { throw new Error("own"); } }
const g = B.prototype.g;
if (g.length > 0) B.prototype.g = () => {};
try { new B().g(); } catch (e) { console.log((e as Error).stack); }
