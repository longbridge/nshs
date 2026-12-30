// Arrays of unions are arrays of `unknown`; literals passed to `concat` are of
// the array's tuples.
const a: (string|number)[] = ["a", 1]; const u: unknown[] = a; console.log(u, u.length); u[1] = "z"; console.log(a); const r: readonly unknown[] = a; console.log(r.map(String)); const s: any[] = a; console.log(s); const o: object[] = [{}, []]; const uo: unknown[] = o; console.log(uo.length); const n: number[] = [1]; const un: unknown[] = n; console.log(un);
const m = new Map<number, number>([[1, 2]]);
console.log([...m.entries()].concat([[9, 9]]));
const e: [string, number][] = Object.entries({ a: 1 });
console.log(e.concat([["b", 2]]), e.concat([["b", 2]], [["c", 3]]));
