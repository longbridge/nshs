// Calling an entry of a dictionary: `table["name"](args)`, `table.name(args)`.
const table: Record<string, (n: number) => number> = { a: (n) => n + 1 };
console.log(table.a(1), table["a"](2), table.a?.(3), table.b?.(3), table.hasOwnProperty("a"));
try {
  table.b(1);
} catch (e) {
  console.log(e instanceof TypeError);
}
// `any` satisfies a constraint, and indexes a type.
interface Tokens { size: number; name: string }
function token<K extends keyof Tokens>(key: K): Tokens[K] {
  return { size: 1, name: "n" }[key] as Tokens[K];
}
const got: any = token("size" as any);
console.log(got, token("name"));
