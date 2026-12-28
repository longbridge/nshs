// x++, x += y and x = x + y on what is narrowed; x! as their target.
class C {
  n?: number;
  s: string | null = null;
  o: { v: number | undefined } = { v: 1 };
  f() {
    if (this.n === undefined) this.n = 1;
    else {
      this.n++;
      this.n *= 2;
    }
    if (this.s === null) this.s = "a";
    else this.s += "b";
    if (this.o.v !== undefined) this.o.v--;
    return `${this.n} ${this.s} ${this.o.v}`;
  }
}
const c = new C();
console.log(c.f(), c.f(), c.f());
let t: number | undefined = Math.random() < 2 ? 4 : undefined;
if (t !== undefined) {
  t++;
  t += 2;
  console.log(t, t--, t);
}
interface I {
  k?: number;
}
const i: I = { k: 1 };
if (i.k) {
  i.k++;
  i.k -= 5;
}
console.log(i, i.k!++, i);
let calls = 0;
function at() {
  calls++;
  return 0;
}
const arr: { n: number | null }[] = [{ n: 1 }];
arr[at()].n! += 4;
arr[at()].n!--;
console.log(arr, calls, arr[at()].n!++, ++arr[at()].n!, calls);
let w: number | undefined = 1;
function g() {
  w! *= 3;
  w! = w! + 1;
  return w;
}
console.log(g());
const d: Record<string, number | undefined> = { a: 1 };
d.a! += 1;
d["a"]!++;
console.log(d);
interface P {
  v?: number;
  k: "a" | "b";
}
let p: P = { v: 1, k: "a" };
const other: P = { k: "b" };
if (p.v !== undefined && p.k === "a") {
  p.v = p.v * 2 + 1;
  console.log(p.v);
  p = other;
  if (p.k === "b") console.log("b", p.v);
}
const q: { v?: number }[] = [{ v: 1 }];
for (const e of q) {
  if (e.v) e.v = e.v + e.v;
  else e.v ??= 1;
  e.v++;
}
console.log(q);
class Acc {
  get t(): number | undefined {
    return this.x;
  }
  set t(v: number | undefined) {
    this.x = v;
  }
  x?: number = 2;
  f() {
    if (this.t !== undefined) {
      this.t = this.t * 2;
      this.t++;
      this.t += 1;
    }
    return this.t;
  }
}
console.log(new Acc().f());
let z: string | undefined = "a";
if (z) {
  z = z + "b";
  z += "c";
}
console.log(z);
