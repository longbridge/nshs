// A function taking its arguments as a rest parameter, given where one of
// several function types is expected, gets every argument passed.
type Node = string | Node[] | (() => Node);
function show(fallback: Node | ((error: Error, reset: () => void) => Node)): Node {
  if (typeof fallback !== "function") return fallback;
  return fallback(new Error("x"), () => {});
}
console.log(show((...args: unknown[]) => `rest ${args.length} ${String(args[0])}`));
console.log(show((e) => `one ${e.message}`));
console.log(show("plain"));
