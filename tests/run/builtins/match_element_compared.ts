// Element 0 of a match is a `string`, also after it was compared.
const size = (s: string): number => s.length;
const words = /a+|b/g;
let m: RegExpExecArray | null;
while ((m = words.exec("xaaab"))) {
  console.log(m[0] === "b" ? "b" : size(m[0]), m[0].length);
}
const k = /(b)?c/.exec("c")!;
console.log(k[0] === "a" ? 1 : size(k[0]), k[1] === undefined ? "none" : k[1].length);
