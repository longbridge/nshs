// `globalThis` as a value, and the properties programs add to it.
const g: any = globalThis;
console.log(typeof globalThis.setTimeout, typeof (globalThis as any).nope, typeof g);
(globalThis as any).mine = { n: 1 };
(globalThis as any).mine.n++;
(globalThis as any).count = 2;
(globalThis as any).count++;
(globalThis as any).count += 3;
function read(): number { return (globalThis as any).count; }
console.log((globalThis as any).mine.n, read(), "count" in globalThis, "nope" in globalThis);
delete (globalThis as any).count;
console.log((globalThis as any).count);
g.other = () => "called";
console.log((globalThis as any).other(), globalThis === g);
if ((globalThis as any).setTimeout) console.log("has setTimeout");
