// Spread arguments of `bind()` and `new Array()`.
const f = (...a: number[]) => a.length;
const xs = [1, 2];
const bound = f.bind(null, ...xs);
xs.push(9);
console.log(bound(3), f.bind(null, 0, ...xs)(3), (f as any).bind(null, ...xs)(3, 4));
class P {
  n = 5;
  m(k: string, ...r: number[]) { return k + this.n + r.join(); }
}
const p = new P();
console.log(p.m.bind(p, "a", ...xs)(7));
console.log(new Array(...xs), new Array<number>(...xs, 3), new Array(...[3]).length, new Array(...["a"]));
console.log(new Array(...([4] as any[])).length, new Array(...([] as number[])));
