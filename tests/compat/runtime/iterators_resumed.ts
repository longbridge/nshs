// Iterators gone on from after a pattern or a break.

// Array iterator.
{
  const it = [1, 2, 3].values(); const [q] = it; console.log(q, it.next().value, it.next().done); const it2 = [1, 2, 3][Symbol.iterator](); for (const x of it2) { if (x === 1) break; } console.log(it2.next().value); for (const x of it2) console.log("rest", x);
}

// Map iterator.
{
  const m = new Map([[1, 2], [3, 4], [5, 6]]); const mi = m.entries(); const [e1] = mi; console.log(e1, mi.next().value); for (const [k] of mi) { console.log(k); break; } console.log(mi.next()); const ks: MapIterator<number> = m.keys(); console.log(ks.next().value, [...ks]);
}

// Set and string iterator.
{
  const s = new Set(["a", "b", "c"]); const si: SetIterator<string> = s.values(); for (const x of si) { console.log(x); break; } console.log([...si]); const st = "héy"[Symbol.iterator](); const [c1] = st; console.log(c1, [...st]); const re = "a1b2c3".matchAll(/\d/g); for (const x of re) { console.log(x[0]); break; } console.log([...re].map((x) => x[0]));
}

// Generator closes.
{
  function* g() { try { yield 1; yield 2; } finally { console.log("closed"); } } const gi = g(); for (const x of gi) { console.log(x); break; } console.log(gi.next()); const gj = g(); const [z] = gj; console.log(z, gj.next());
}

// Typed array iterator.
{
  const u = new Uint8Array([1, 2, 3]).values(); const [u1] = u; console.log(u1, [...u]); const en = new Uint8Array([7, 8]).entries(); en.next(); for (const [i, v] of en) console.log(i, v);
}

// Own iterable.
{
  class R { constructor(private n: number) {} *[Symbol.iterator]() { for (let i = 0; i < this.n; i++) yield i; } } const r = new R(3); const [a, ...b] = r; console.log(a, b); const ri = r[Symbol.iterator](); for (const x of ri) break; console.log(ri.next());
}
