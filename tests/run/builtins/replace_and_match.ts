// `replace` with functions, and matches.
export {};
console.log("a1b2".replace(/([a-z])(\d)/g, (m, ...r) => r.length + m));
console.log("abc".replace(/(a)(b)(c)/, (m, a, b, c, off, s) => c + b + a + off + s));
console.log("x-y".replace(/(?<l>x)-(?<r>y)/, (...args) => {
  const g = args.at(-1) as any;
  return g.r + g.l;
}));
console.log("abc".match("b")?.index, "abc".search("c"), "a.b".split("."), [..."a1a2".matchAll(/a(\d)/g)].map((m) => m[1]), "aXbX".replaceAll("X", "-"));
const p = "b";
console.log("abc".match(p)?.[0]);
console.log(/(?<y>\d{4})-(?<m>\d\d)/.exec("2020-11")?.groups?.y, /\p{L}+/u.exec("héé1")?.[0], "aBc".replace(/b/i, "$&$&"), /a.c/s.test("a\nc"), /(?<=\$)\d+/.exec("$42")?.[0]);
const r = /a/gy;
r.lastIndex = 1;
console.log(r.test("ba"), r.lastIndex, r.flags, r.source);
console.log("a".anchor("x"), "a".big(), "b".link("u"), "x".bold());
