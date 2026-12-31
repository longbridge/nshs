// Values of type any given to the functions, constructors, methods and setters of the library are converted as in JavaScript.
const o: any = JSON.parse(
  '{"n":3,"on":true,"s":"x","z":null,"m":{"a":1,"b":"t"},"ps":[["a","1"],["b","2"]],"pn":[["a",1],[2,false]],"xs":[1,"b"],"ns":[1,2]}',
);

// Text, of a number, a boolean, null.
{
  console.log(encodeURIComponent(o.n), encodeURI(o.on), encodeURIComponent(o.n as string), encodeURIComponent(o.z));
  const later = async (x: any) => { const v = await x; return encodeURIComponent(v.on); };
  later(o).then((s) => console.log("later", s));
  const each = [o.n, o.s].map((x: any) => encodeURIComponent(x));
  console.log(each, encodeURIComponent(o.missing), encodeURIComponent(o.on ? o.n : "q"), encodeURIComponent(o.z ?? o.n));
}

// Options, a replacer of names, a separator.
{
  console.log(JSON.stringify({ a: 1, b: [2] }, ["a", o.xs[1]], o.n), JSON.stringify([1], null, o.s));
  console.log((1.2345).toLocaleString("en", { maximumFractionDigits: "2" as any }), ["a", "b"].join(o.n), "abc".padEnd(5, o.n));
  console.log(new Date(o.n).getTime(), new Date("2020-01-02" as any).getTime(), new Error(o.n).message, new RegExp(o.n).source);
}

// Arguments spread among others.
{
  const xs: any[] = ["7", 2];
  console.log(Math.max(1, ...xs), Math.max(...xs, 1), Math.min(o.n, ...o.ns), "a".concat("b", ...o.xs, o.on));
}

// `new Array` of what may be a number.
{
  const n: string | number = o.n;
  console.log(new Array(o.n).length, new Array<string>(o.n).length, new Array(o.s), Array(o.n).length, new Array(n).length);
}

// Functions of the program take what they are given, whatever is any.
{
  const text = (x: string) => typeof x;
  console.log(text(o.s), encodeURIComponent([1, 2].map((v) => v + o.n).join()));
}

// An any for an iterable: an array, a string, a set, an object with an iterator.
{
  const lengths = (x: Iterable<string>) => { let n = 0; for (const s of x) n += s.length; return n; };
  class Names { [Symbol.iterator](): IterableIterator<string> { return ["abc", "d"].values(); } }
  console.log(lengths(o.ps[0]), lengths(o.s), lengths(new Set(["xyz"]) as any), lengths(new Names() as any));
  const pairs = (x: string | Iterable<[string, string]> | Record<string, string>) => {
    if (typeof x === "string") return x;
    if (Symbol.iterator in x) return [...(x as Iterable<[string, string]>)].map(([k, v]) => k + v.length).join();
    return Object.keys(x).join();
  };
  console.log(pairs(o.ps), pairs(o.s), pairs({ k: "v" } as any));
  const sum = (x: Iterable<number>) => { let n = 0; for (const v of x) n += v; return n; };
  console.log(sum(o.ns), sum(new Uint8Array([3, 9]) as any));
  const names: any = new Names();
  for (const n of names) console.log(n);
}

// Collections of entries.
{
  class Entries { constructor(private list: [string, string][]) {} entries(): IterableIterator<[string, string]> { return this.list.values(); } [Symbol.iterator]() { return this.entries(); } }
  const map: any = new Map([["a", 1]]), own = new Entries([["c", "3"]]), entries: any = own;
  console.log(Object.fromEntries(map), Object.fromEntries(entries), Object.fromEntries(own), Object.fromEntries(o.ps));
  console.log(new Map(entries), [...entries], Array.from(entries), new Map(own));
}

// `any[]` as an array of other elements, checked.
{
  const words: any[] = ["a", "bc"], ns: any[] = [1, 2], rows: any[][] = [[1, 2], [3]];
  const f = (x: string[]) => x.map((s) => s.length), g = (x: number[][]) => x.map((r) => r.length);
  const u: number[] = ns;
  const nodes: any[] = [{ id: 1, name: "n" }];
  const named = (x: { id: number; name?: string }[]) => x.map((v) => v.id + (v.name ?? "")).join();
  console.log(f(words), g(rows), u[1] + 1, u === ns, named(nodes));
  const only: readonly string[] = words, some: string | string[] = words, maybe: string[] | undefined = words;
  console.log(only.length, some.length, maybe?.length);
}

// Arrays and tuples as ones of narrower elements.
{
  class File { constructor(readonly name: string) {} }
  const form = new Map<string, string | File>([["a", "v"], ["b", "ww"]]);
  const entries = [...form.entries()] as [string, string][];
  const from = Array.from(form) as [string, string][];
  const values = Array.from(form.values()) as string[];
  console.log(entries.map(([k, v]) => k + v.length), from[1][1].length, values[1].length);
  const row = ["a", "b"] as (string | number)[], rows = [["a", "b"]] as (string | number)[][];
  console.log((row as [string, string])[1].length, (rows as string[][])[0][1].length, (rows as [string, string][])[0][0].length);
  const t: [string, number | null] = ["a", 4];
  console.log((t as [string, number])[1] + 1);
  form.set("f", new File("n"));
  try { console.log(typeof ([...form.values()] as string[])[0]); } catch { console.log("string"); }
}

// `Array.from` for an array of wider elements.
{
  const wide: (string | number)[] = Array.from(new Set(["a"]));
  const maybe: (number | undefined)[] = Array.from(new Set([1]));
  const texts: string[] = Array.from(o.ps.map((p: any) => p[0]));
  console.log(wide, maybe, texts);
}

// An iterable that was an any, given on as one of wider or other elements.
{
  const count = (x: Iterable<unknown>) => [...x].length, words = (x: Iterable<string>) => count(x);
  const own: any = [1, 2] as number[], both: Iterable<any> = o.ns, ns: Iterable<number> = both;
  console.log(words(o.ps[0]), words(o.s), count(own), count(o.xs), [...ns], count([true] as boolean[] as any));
  const some = (x?: Iterable<number | string> | null) => (x ? [...x] : 0);
  console.log(some(o.ns), some(o.xs), some(own), some(o.z), some(o.missing), some("ab" as any), some(new Set([4]) as any));
}
