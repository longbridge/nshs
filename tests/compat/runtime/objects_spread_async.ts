// Spreads of records in async functions and generators.

async function load(x: string): Promise<Record<string, string>> {
  await null;
  return { [x]: x };
}

async function all() {
  const o = { ...(await load("a")), n: 1, ...(await load("b")) };
  const q: Record<string, unknown> = { s: 1, ...(await load("c")), t: await load("d") };
  return { ...o, q };
}

async function late(h: () => Promise<Record<string, number> | null>, d: Record<string, number>) {
  const r = { ...d, ...(await h()), at: 1 };
  d.late = 1;
  return r;
}

function* asked() {
  const o = { a: 1, ...((yield 1) as Record<string, number>), b: 2 };
  return o;
}

async function main() {
  const o = await all();
  console.log(o, o.n);
  const it = asked();
  it.next();
  console.log(it.next({ z: 1 }).value);
  const r = await late(async () => ({ z: 1 }), { a: 1 });
  console.log(r, r.at + 1);
  const s = await late(async () => null, { a: 1 });
  const l = await Promise.all([1, 2].map(async (i) => ({ ...s, i, ...(await Promise.resolve({ d: i })) })));
  console.log(l, l[1].i + l[0].d);
  const base: Record<string, number> = { a: 1 };
  const p = new Promise<Record<string, number>>((resolve) => resolve({ ...base, c: 3 }));
  console.log(await p.then((x) => ({ ...x, d: "s" })));
}
main();
