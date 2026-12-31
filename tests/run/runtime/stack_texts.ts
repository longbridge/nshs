// The texts of stacks: of errors made at the same places again and again, by
// constructors of subclasses, and in code entered in the middle of a loop.
class A extends Error { constructor(m: string) { super(m); this.name = "AA"; } }
class B extends A { x = 1; }
class N extends Error {}
function f(n: number, k: number): number { if (n > 0) return f(n - 1, k) + 1; throw k === 0 ? new A("a" + n) : k === 1 ? new B("b") : k === 2 ? new N("é中") : k === 3 ? new RangeError("") : new Error("plain"); }
const seen = new Map<string, number>();
for (let i = 0; i < 300; i++) {
  try { f(i % 4, i % 5); } catch (e) {
    const s = (e as Error).stack!; const key = s.split("\n").map((l) => l.replace(/\(.*[\\/]/, "(")).join("|");
    seen.set(key, (seen.get(key) ?? 0) + 1);
  }
}
for (const [k, v] of seen) console.log(v, k);
function deep(n: number): number { if (n === 0) { const a: number[] = [1]; return a[JSON.parse("5") as number]!.toFixed().length; } return deep(n - 1) + 1; }
for (let i = 0; i < 3; i++) for (const d of [3, 100]) try { console.log(deep(d)); } catch (e) { console.log((e as Error).stack!.split("\n").length, (e as Error).stack!.split("\n")[0]); }
const made: Error[] = []; for (let i = 0; i < 3; i++) made.push(new Error("m" + i));
for (const m of made) console.log(m.stack!.split("\n")[0], m.stack!.split("\n").length === made[0].stack!.split("\n").length);
const e = new Error("one"); e.message = "two"; e.name = "Z"; try { throw e; } catch (x) { console.log((x as Error).stack!.split("\n")[0]); }
let lost = 0;
for (let i = 0; i < 9000; i++) {
  try { f(i % 4, 4); } catch (e) { if (!/<module> \(.*:\d+:\d+\)$/.test((e as Error).stack!)) lost++; }
}
console.log(lost);
