// Every value but `null` and `undefined` is a `{}`.
export {};
const take = (v: {} | null): string => String(v);
const granted: (boolean | null)[] = [true, null];
console.log(take(granted[0]), take(granted[1]));
const nb = [1, true]; console.log(take(nb[0]), take(nb[1]));
const loose = (v: any): string => take(v);
console.log(loose("s"), loose(1), loose(true), loose(null), loose([1]), loose({ a: 1 }));
const t2 = (v: {}): string => typeof v; const l2 = (v: any) => t2(v);
console.log(t2(1), t2("a"), t2(false), t2(() => 1), t2([1]), l2(1), l2("a"), l2(false), l2([1]), l2(10n));
function id<T extends {}>(x: T): T { return x; } console.log(id(granted[0]!), id(3));
