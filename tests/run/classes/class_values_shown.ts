// What classes are as values: their length, and how they are shown. Functions get their names through type assertions.
{
  const s = { f: (() => 1) as () => number, g: (() => 2), h: <() => number>(() => 3), i: (() => 4)! , j: (() => 5) satisfies () => number}; console.log(s); const k = (() => 1) as () => number; console.log(k.name); class A { p = (() => 1) as () => number; } console.log(new A());
}
class K { constructor(a: number, b: number, c = 1) {} }
class L extends K {}
class M extends L { constructor(q?: string) { super(1, 2); } }
const k: any = K, l: any = L, m: any = M;
console.log(k.length, l.length, m.length, K.length, L.length, M.length);
console.log(k, l, m, [K, L], { M }, class {}, class extends K {});
class Own { static length = 7; }
console.log(Own.length, (Own as any).length);
const map: any = Map;
console.log(Map, map, [Date], Promise);
class E2 extends TypeError {}
class M2<T> extends Map<string, T> {}
console.log(E2, M2, class A3 extends M2<number> {});
const o: any = {};
console.log(typeof o.constructor, o.constructor.name, o.constructor, typeof (new Set() as any).constructor);
