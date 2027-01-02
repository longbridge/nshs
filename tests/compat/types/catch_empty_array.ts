// nsh-core/nshs#45
interface Item {
  id: string;
}
const load = async (): Promise<Item[]> => [{ id: "a" }];

async function main() {
  const list = await load().catch(() => []);
  console.log(list.length, list[0]?.id);
  const all: Item[] = list;
  console.log(all.some((i) => i.id === "a"));
}
main();

const tip = async (): Promise<{ lines: Item[] }> => ({ lines: [{ id: "b" }] });
async function other() {
  const { lines } = await tip().catch(() => ({ lines: [] }));
  console.log(lines.length);
}
other();
export {};

const numbers = async (fail: boolean): Promise<number[]> => {
  if (fail) throw new Error("no");
  return [1, 2];
};
async function more() {
  const some = await numbers(true).catch(() => []);
  const all = [...some, 3];
  console.log(all.join(), all[0] + 1);
  const blocks = await numbers(true).catch(() => {
    return [];
  });
  console.log(blocks.length);
  const other = await numbers(true).catch(() => null);
  console.log(other === null);
  const later = await numbers(true).catch(async () => []);
  console.log(later.length);
  const pair = await numbers(false).then((xs) => xs.map(String), () => []);
  console.log(pair.map((x) => x.length).join());
}
function or<T, U>(value: T | undefined, other: () => U): T | U {
  return value === undefined ? other() : value;
}
const names = or(undefined as string[] | undefined, () => []);
console.log(names.length, [...names, "n"][0].toUpperCase());
more();

const fails = async (): Promise<boolean[]> => {
  throw new Error("no");
};
async function kinds() {
  const flags: boolean[] = await fails().catch(() => []);
  flags.push(true);
  console.log(flags[0] === true, flags.length);
  const sum: number[] = await numbers(true).catch(() => []);
  sum.push(1.5, 2);
  console.log(sum[0] + sum[1]);
  const texts = await numbers(true).catch(() => ["s"]);
  console.log(texts.length, typeof texts[0]);
  const some = await numbers(true).catch((e) => {
    if (e === 1) return [7];
    return [];
  });
  console.log(some.length);
}
kinds();
