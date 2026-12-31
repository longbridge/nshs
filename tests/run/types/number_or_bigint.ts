// `++` and `--` of a `number | bigint`.
let n: number | bigint = 1;
n++;
let b: number | bigint = 1n;
b++;
console.log(n, b);
const o: { v: number | bigint } = { v: 5n };
console.log(o.v--, --o.v, o);
function inc(x: number | bigint) { return ++x; }
console.log(inc(1), inc(2n), inc(-1n));
