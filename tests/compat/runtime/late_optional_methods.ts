// An optional function property, where the class has a method.
class M1 { log: string[] = []; set(k: string, v?: any) { this.log.push(k + ":" + v); return this; } }
interface S { set?: (v: string | null | undefined) => void }
const m = new M1();
const u: unknown = m;
(u as S).set?.("a");
const f = (u as S).set;
try { f?.call(m, null); } catch (e) { console.log("no"); }
const all: S[] = [u as S, {}];
for (const s of all) s.set?.("q");
console.log(m.log.length > 1);
