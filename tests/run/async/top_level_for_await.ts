// `for await` at the top level of a file without imports and exports, of a
// generator declared to give `any`.
async function* gen(): any { yield 1; yield 2; }
const g: any = gen();
for await (const x of g) console.log(x);
function* sync(): any { yield "a"; }
for (const x of sync()) console.log(x);
