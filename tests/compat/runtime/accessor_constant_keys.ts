let v = 1; const o = { get x() { return v; }, set x(n: number) { v = n; } };
const k = "x" as const; o[k] = 5; console.log(v, o[k]); o["x"] = 6; console.log(v); o[k] += 2; console.log(v);
function set<T, K extends keyof T>(t: T, key: K, val: T[K]) { t[key] = val; } set(o, "x", 9); console.log(v);
class A { private n = 1; get y() { return this.n; } set y(z: number) { this.n = z * 2; } } const a = new A(); set(a, "y", 4); console.log(a.y);
