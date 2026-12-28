// A pattern whose type says no more than that it is one.
function f(s: string, p: string | RegExp): void {
  console.log(s.search(p), s.match(p), s.split(p), s.replace(p, "z"), s.replaceAll(p, "z"), [...s.matchAll(p)].length, s.replace(p, (m) => m + m));
}
f("a-b-a", /a/g); f("a-b-a", "a");
function g(s: string, sep: "," | ";"): string[] { return s.split(sep); }
console.log(g("a;b", ";"));
function h(s: any, p: any): void {
  console.log(s.search(p), s.match(p), s.split(p), s.replace(p, "z"), s.replaceAll(p, "z"), s.replace(p, (m: string) => m + m));
}
h("a-b-a", /a/g); h("a-b-a", "a"); h("a1b", 1);
