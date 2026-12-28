// Accessors of a class or object do not change the object types it is not a
// value of; types it is one of read and write through them.
interface Bounds {
  x: number;
  y: number;
  size: number;
}
class Grid {
  private n = 2;
  get size(): number {
    return this.n * this.n;
  }
  set size(v: number) {
    this.n = Math.sqrt(v);
  }
  get title(): string {
    return "grid " + this.n;
  }
}
const b = JSON.parse('{"x":1,"y":2,"size":3}') as Bounds;
console.log(b.size, JSON.stringify(b));
b.size++;
console.log(b);
// Its own properties, required and optional.
interface Sized {
  size: number;
}
interface Weak {
  size?: number;
  title?: string;
  other?: string;
}
function grow(s: Sized): number {
  s.size = s.size * 4;
  return s.size;
}
function describe(w: Weak): string {
  const { title = "none" } = w;
  return `${w.size}/${title}/${w.other}`;
}
function set(w: Weak, n: number) {
  w.size = n;
  w.size = w.size! + 0;
  w.other = "o" + n;
}
const g = new Grid();
const p = { size: 5 };
console.log(grow(g), grow(p), describe(g), describe(p), describe({}));
set(g, 9);
set(p, 9);
console.log(describe(g), describe(p));
const lit = {
  k: 1,
  get size() {
    return this.k++;
  },
};
console.log(describe(lit), describe(lit), lit.size);
function viaBase(list: Weak[]): string {
  return list.map((w) => describe(w)).join(" ");
}
console.log(viaBase([g, p, lit, { title: "t" }]));
// A base whose property an object has an accessor for, and an interface
// extending it that the object is no value of.
interface Named extends Sized {
  size: number;
  name: string;
}
const named: Named = { size: 7, name: "n" };
const either: (Named | Sized)[] = [named, g, { size: 2, name: "m" }];
console.log(grow(named), either.map((e) => e.size).join());
const both: Sized & Named = named;
console.log(both.size, both.name);
const { size, ...rest } = named;
console.log(size, rest);
for (let i = 0; i < 3000; i++) set(g, i);
console.log(describe(g));
