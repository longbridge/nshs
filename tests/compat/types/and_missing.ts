// nsh-core/nshs#41
interface Area {
  act: number;
}
const areas: Record<string, Area> = { a: { act: 1 } };
const found = ["a", "gone"].map((id) => areas[id]);
console.log(found.filter((a) => a && a.act === 1).length);

const list: Area[] = [];
const submit = (): boolean => list[0] && list[0].act === 1;
console.log(submit() ? "yes" : "no");

{
  interface A { act: number; ok: boolean; name: string }
  const list: A[] = [];
  const rec: Record<string, A> = { k: { act: 2, ok: true, name: "n" } };
  const ok = (k: string): boolean => rec[k] && rec[k].ok;
  const act = (k: string): number => rec[k] && rec[k].act;
  const lit = (k: string) => rec[k] && rec[k].act === 2;
  console.log(ok("k"), ok("x"), act("k"), act("x"), lit("k"), lit("x"));
  console.log(String(ok("x")), typeof act("x"), act("x") === undefined, ok("x") === false, !ok("x"));
  const xs = ["k", "x"].map((k) => rec[k] && rec[k].act > 1);
  console.log(JSON.stringify(xs), xs.filter((b) => b).length);
  console.log(Number.isNaN(act("x") + 1), act("x") ?? "none");
  console.log(list.some((a) => a && a.ok), list[0] && list[0].name);
  function each(f: (k: string) => void) { f("k"); f("x"); }
  each((k) => rec[k] && rec[k].ok);
  let n = 0;
  for (let i = 0; i < 50; i++) if (rec[i % 2 ? "k" : "x"] && rec[i % 2 ? "k" : "x"].act > 1) n += 1;
  console.log(n);
}
export {};
