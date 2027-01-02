// Variables a loop assigns after a function in it is made, or that live longer than one time around.
const fs: (() => number)[] = [];
let a: string | undefined = "a";
for (let i = 0; i < 2; i++) {
  if (a !== undefined) fs.push(() => a.length);
  a = undefined;
}
for (const s of ["x"]) {
  let b: string | undefined = s;
  for (let j = 0; j < 2; j++) {
    if (b !== undefined) fs.push(() => b.length);
    b = undefined;
  }
}
for (const s of ["x"]) {
  let d: string | undefined = s;
  fs.push(() => d.length);
  d = undefined;
}
for (const s of ["x"]) {
  var e: string | undefined = s;
  fs.push(() => e.length);
  e = undefined;
}
export {};
