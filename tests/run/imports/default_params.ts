// Parameters without a type whose default values use what is imported, or
// declared later; a local class and a local generic function that use what
// the module imports.
import { g, gi, C, K } from "./modules/default_params_lib.ts";
const early = q(2);
function q(n = K, f = () => gi(n), o = { a: K, c: new C() }) { return f() + o.a + o.c.v; }
function own(n: number) { return gi(n) + K; }
function r(x = own(1)): number { return x; }
class D { constructor(readonly k = K) {} m(x = gi(K), y = new C()) { return x + y.v; } static s(z = own(2)) { return z; } }
const arrow = (x = gi(2)) => x;
let level = "info";
function log(at = level) { return at.toUpperCase(); }
const viaValue: () => number = r;
console.log(early, q(), r(), new D().k, new D().m(), D.s(), arrow(), log(), viaValue(), [1].map((v) => r(v)));
level = "warn"; console.log(log(), log("x"));
function a(x = b()) { return x; }
function b(y = c(K)) { return y * 2; }
function c(z: number, w = g(z)) { return w; }
console.log(a(), b(), c(1));
function outer() {
  class Local { m(x: number) { return gi(x) + K; } }
  function pair<T>(x: T): [T, number] { return [x, g(K)]; }
  return [new Local().m(1), pair("p")];
}
console.log(outer());
