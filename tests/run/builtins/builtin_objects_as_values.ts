// The objects of the standard library as values: their tags, their text, and no listed properties.
{
  console.log(String(JSON), String(Math), `${Math}`, `${JSON as any}`, Object.prototype.toString.call(Math), Object.prototype.toString.call(JSON));
  const m: any = Math, j: any = JSON; console.log(m[Symbol.toStringTag], j[Symbol.toStringTag], String(m), "" + j, typeof m, typeof j, m.max(1, 2), j.stringify([1])); console.log(Object.keys(m), Object.keys(j), JSON.stringify(m)); console.log(m, j);
}
{
  const a: any = JSON, b: any = Math, c: any = Array; console.log(a); console.log(b); console.log([a, b], { a }); console.log(c, [c], String(c).slice(0, 14), Object.keys(c));
}
{
  const g: any = Array, m: any = Map, n: any = Number; console.log(String(g), String(m), `${n}`, String(Array), String(Map), String([Map]), "" + (Object as any)); console.log(Object.prototype.toString.call(Map), Object.prototype.toString.call(Array));
}
