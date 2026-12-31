// The stack of an error not thrown; symbols and functions in JSON.

// Error stack before throw.
{
  const e = new Error("a"); console.log(typeof e.stack, e.stack!.length > 0, e.stack!.split("\n")[0]); class My extends Error { constructor(m: string) { super(m); this.name = "My"; } } const m = new My("b"); console.log(m.stack!.length > 0);
}

// Symbols in json.
{
  console.log(JSON.stringify({ a: Symbol("x"), b: 1 }), JSON.stringify([Symbol("x"), 1]), JSON.stringify({ [Symbol("k")]: 1, c: 2 }), JSON.stringify(Symbol("z")));
}

// Functions in json.
{
  console.log(JSON.stringify({ a: () => 1, b: 1 }), JSON.stringify([() => 1, undefined]), JSON.stringify(() => 1));
}
