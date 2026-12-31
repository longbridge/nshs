class A { a = 1; #h = 2; b?: string; c: number | undefined = undefined; m() { return this.#h; } get g() { return 5; } static s = 3; }
class B extends A { d = [1, 2.5, -0, NaN, Infinity, 1e21, 1e-7, 123456789012, 0.1 + 0.2]; toJSON() { return { b: this.d }; } }
class C extends A { e = new Date(0); f = new Map([[1, 2]]); s = new Set([1]); r = /x/g; }
const sym = Symbol("k");
const o = { [sym]: 1, "2": "two", "1": "one", "a b": 1, 'q"': 2, "nl\n": 3, f() { return 1; }, get acc() { return { deep: [1] }; }, h: () => 1, u: undefined, n: null, nested: { x: [undefined, () => 1, null, sym] } };
const cases: [string, () => unknown][] = [
  ["A", () => new A()], ["B", () => new B()], ["C", () => new C()], ["o", () => o], ["arr", () => [new A(), o, new B()]],
  ["tuple", () => [1, "a", true] as [number, string, boolean]], ["typed", () => new Uint8Array([1, 2])], ["f64", () => new Float64Array([1.5, -0])],
  ["err", () => new Error("x")], ["err2", () => { const e = new TypeError("y", { cause: 1 }); e.name = "N"; return e; }],
  ["dyn", () => JSON.parse('{"a":[1,{"b":"c"}],"1":2,"":null}')], ["dict", () => ({ x: 1, y: 2 }) as Record<string, number>],
  ["ext", () => { const a: any = new A(); a.more = { z: 1 }; a[5] = 1; return a; }], ["del", () => { const a: any = new A(); delete a.a; a.a = 9; return a; }],
  ["spread", () => ({ ...new A(), z: 1, ...{ a: 5 } })], ["boxed", () => ({ a: true, b: 1.5, c: "é中\u2028\ud800" })], ["cls", () => A], ["fn", () => () => 1], ["undef", () => undefined], ["sym", () => sym], ["opt", () => ({ a: undefined as number | undefined, b: 1, c: undefined })],
  ["date", () => [new Date(0), new Date(NaN)]], ["mapv", () => new Map([["a", { b: 1 }]])],
];
for (const [n, f] of cases) for (const ind of [undefined, 2, "--"]) console.log(n, JSON.stringify(f(), null, ind));
console.log(JSON.stringify(new A(), ["a", "c", "g"]), JSON.stringify(o, ["nested", "x", "2"], 1));
console.log(JSON.stringify([new A(), o], (k, v) => (typeof v === "number" ? v + 1 : v)));
const cyc: any = { a: { b: [] } }; cyc.a.b.push(cyc);
try { JSON.stringify(cyc); } catch (e) { console.log((e as Error).name); }
interface N { v: number; next?: N } const n: N = { v: 1 }; n.next = n;
try { JSON.stringify(n); } catch (e) { console.log((e as Error).name); }
const shared = { s: 1 }; console.log(JSON.stringify({ a: shared, b: [shared, shared] }));
const late: any = JSON.parse('[{"a":1},{"a":2}]'); late[1].a = { toJSON: () => "called" }; console.log(JSON.stringify(late));
const late2: any = JSON.parse('[{"a":1},{"a":2},{"a":3}]'); late2[1].a = new B(); late2[2].toJSON = () => 7; console.log(JSON.stringify(late2));
class G { x = 1; get y() { return 2; } } console.log(JSON.stringify([new G(), { get y() { return { toJSON() { return "t"; } }; } }]));
class H { a = 1; get g() { return { a: 2, z: [new A()] }; } get b() { return "b"; } }
class I extends H { c = 3; get b() { return "c"; } }
console.log(JSON.stringify(new I(), ["g", "c", "z", "b", "a", "none"]), JSON.stringify([new I()], ["b"], 2), JSON.stringify(new I()));
console.log(JSON.stringify({ x: new H(), a: 5 }, ["a", "x"]));
