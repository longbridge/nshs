// `in` with a key known at run time, on one of several objects.
type U = { k: "a"; x: number } | { k: "b"; y: string }; const us: U[] = [{ k: "a", x: 1 }, { k: "b", y: "s" }]; const key: string = "x"; console.log(us.map((u) => key in u)); const kk: keyof any = "y"; console.log(us.map((u) => kk in u));
class K { z = 1; get g() { return 2; } } const mix: (K | Record<string, number>)[] = [new K(), { q: 1 }]; for (const n of ["z", "g", "q", "nope"]) console.log(n, mix.map((m) => n in m));
