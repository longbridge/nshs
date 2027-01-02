// nsh-core/nshs#40
interface Settings {
  size: number;
  lang: string;
}
const defaults: Settings = { size: 1, lang: "en" };

const kept = JSON.parse('{"size":2}') as Settings; // kept before `lang` was added
console.log("lang" in kept);
console.log(JSON.stringify({ ...defaults, ...kept }));

function read<T>(s: string, fallback: T): T {
  return { ...fallback, ...(JSON.parse(s) as T) };
}
console.log(JSON.stringify(read('{"size":3}', defaults)));

{
  interface S { size: number; lang: string; on: boolean; tags: string[]; n: number | null }
  const d: S = { size: 1, lang: "en", on: true, tags: ["a"], n: 3 };
  const p = (s: string): S => JSON.parse(s) as S;
  console.log(JSON.stringify({ ...d, ...p('{"on":false}') }));
  console.log(JSON.stringify({ ...d, ...p("{}"), lang: "zh" }));
  console.log(JSON.stringify({ ...d, ...p('{"lang":"ko"}'), ...p('{"size":9}') }));
  console.log(JSON.stringify({ ...p('{"lang":"ko"}'), ...p('{"size":9}') }));
  console.log(JSON.stringify({ ...p('{"lang":"ko","extra":1}'), ...d, ...p('{"n":null,"more":[1]}') }));
  console.log(Object.keys({ ...p('{"on":true}'), ...p('{"size":9}'), ...d }).join());
  for (let i = 0; i < 3; i++) {
    const m: S = { ...d, ...p(i % 2 ? '{"size":5}' : '{"lang":"x"}') };
    console.log(m.size, m.lang, m.on, m.tags.length, "n" in m);
  }
  const lit: S = { ...d, ...({ size: 2 } as S) };
  console.log(JSON.stringify(lit));
  function over<T extends object>(a: T, b: T): T { return { ...a, ...b }; }
  console.log(JSON.stringify(over(d, p('{"tags":[]}'))));
  console.log(JSON.stringify(over(d, { ...d, lang: undefined as unknown as string })));
  const q: { a: number; b: string } = { ...{ a: 1, b: "x" }, ...(JSON.parse('{"b":"y"}') as { a: number; b: string }) };
  console.log(q.a, q.b);
}

// The earlier value may be of another type.
const conf = { port: 80, host: "h" };
const read2 = (): { port: string; host: string } => JSON.parse('{"host":"z"}');
const merged = { ...conf, ...read2() };
console.log(merged.host, JSON.stringify(merged));
export {};
