interface St { a?: string; b?: string; c?: number; d?: boolean; e?: string; f?: number; g?: boolean; h?: string; i?: string }
const base: St = { a: "a", c: 3, d: true, h: "h" };
let n = 0;
function pick(on: boolean): St {
  return { ...base, b: on ? "yes" : String(++n), i: on ? "1" : "2" };
}
function many(k: number): St[] {
  const out: St[] = [];
  const s: St = { a: "x", e: "e" + k };
  for (let i = 0; i < k; i++) {
    out.push({ ...s, f: i });
  }
  s.a = "changed";
  return out;
}
function late(): St {
  const s: St = { a: "1", b: "2", c: 3, d: false, e: "5" };
  const change = (): string => { s.a = "changed"; s.e = undefined; return "h"; };
  return { ...s, h: change() };
}
function guarded(bad: boolean): St | string {
  let r: St = {};
  try {
    r = { ...base, i: bad ? JSON.parse("{") as string : "ok" };
  } catch (e) {
    return "caught " + JSON.stringify(r);
  }
  return r;
}
console.log(JSON.stringify(pick(true)), JSON.stringify(pick(false)), JSON.stringify(base));
const l = many(3);
console.log(JSON.stringify(l), l[0] === l[1]);
console.log(JSON.stringify(late()));
console.log(JSON.stringify(guarded(true)), JSON.stringify(guarded(false)));
let total = 0;
for (let i = 0; i < 3000; i++) {
  const p = pick(i % 2 === 0);
  total += Number(p.i) + (p.d ? 1 : 0) + p.a!.length + many(2).length;
}
console.log(total, Object.keys(pick(true)).join());
class Node1 { next: Node1 | null = null; prev: Node1 | null = null; n = 7; on = true; s: string | undefined = undefined; k: number | undefined; v: number; constructor(v: number) { this.v = v; if (v > 1) this.next = new Node1(v - 1); } }
let cnt = 0; for (let i = 0; i < 2000; i++) { let q: Node1 | null = new Node1(3); while (q !== null) { cnt += q.v + q.n + (q.on ? 1 : 0) + (q.prev === null ? 1 : 0) + (q.s === undefined ? 1 : 0) + (q.k === undefined ? 1 : 0); q = q.next; } }
console.log(cnt);
const m = new Map<string | undefined, number>();
const log: string[] = [];
for (let i = 0; i < 12; i++) { m.set("k" + i, i); if (i % 3 === 0) m.delete("k" + (i - 1)); log.push(m.size + ":" + (m.get("k" + i) ?? -1) + ":" + m.has("k2") + ":" + m.has(undefined)); }
m.set(undefined, 99); console.log(log.join(" "), m.get(undefined), [...m.keys()].join());
const w = new Map<number, string>(); for (let i = 0; i < 40; i++) { w.set(i % 5, "v" + i); w.delete((i + 2) % 5); }
w.set(NaN, "nan"); w.set(-0, "zero"); console.log([...w].join("|"), w.get(NaN), w.get(0));
const it = new Map<string, number>([["a", 1], ["b", 2], ["c", 3]]);
const seen: string[] = []; for (const [k, v] of it) { seen.push(k + v); if (v < 14) { it.delete(k); it.set(k + "x", v + 4); } } console.log(seen.join(), it.size);
it.clear(); console.log(it.size, it.has("a")); it.set("z", 1); console.log([...it].join());
