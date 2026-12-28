// `any` (and `unknown`, with `as`) as `object`: checked at run time.
class A {}
const seen = new WeakSet<object>();
const f: any = (): number => 1;
if (typeof f === "function") seen.add(f);
console.log(seen.has(f));
const values: any[] = [new A(), [1], { a: 1 }, f, 5, "s", true];
for (const v of values) {
  try {
    const x: object = v;
    console.log(typeof x);
  } catch (e) {
    console.log(e instanceof TypeError ? "TypeError" : e.message);
  }
}
const u: unknown = { a: 1 };
console.log(JSON.stringify(u as object));

// Functions of different types in one array: each stays as it is.
{
  let kept: any = { n: 1 };
  const read = (): any => kept;
  const set = (next: any): boolean => {
    kept = next;
    return true;
  };
  const pair = [read, set];
  const first: any = pair[0];
  const get: () => { n: number } = first;
  console.log(get().n);
}
