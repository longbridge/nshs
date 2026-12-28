// Promises of many types used as each other through `Promise<any>`, one of
// `void | undefined` among them.
const seen: string[] = [];
const note = (s: string): void => { seen.push(s); };
const ps: Promise<any>[] = [
  Promise.resolve(1), Promise.resolve("a"), Promise.resolve(true), Promise.resolve([1]),
  Promise.resolve({ x: 1 }), Promise.resolve<string | null>(null), Promise.resolve(2n),
];
async function work(quiet: boolean): Promise<void | undefined> {
  await ps[0];
  note("work");
  if (quiet) return undefined;
}
function chosen(quiet: boolean): Promise<void | undefined> {
  const any: Promise<any> = work(quiet);
  return any;
}
function cast<T>(x: unknown): T { return x as T; }
async function main(): Promise<void> {
  for (const quiet of [true, false]) {
    console.log(await chosen(quiet).finally(() => note("finally")));
    await chosen(quiet).then((v) => note("then " + v)).catch(() => note("catch"));
  }
  const failing: Promise<void | undefined> = Promise.reject(new Error("no"));
  await failing.catch((e) => note(e.message)).finally(() => note("end"));
  const of: Promise<string>[] = ps.map((p) => p.then((v) => typeof v));
  console.log((await Promise.all(of)).join(), seen.join());
  console.log(cast<void | undefined>(undefined), cast<void | string>("s"));
}
main();
// (What a `Promise<void>` that is a `Promise<any>` gives is not looked at.)
const loose: Promise<any> = Promise.resolve(3);
const nothing: Promise<void> = loose;
nothing.then(() => console.log("done"));
