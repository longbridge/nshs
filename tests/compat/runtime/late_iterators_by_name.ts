// Generators got through an interface whose itable makes the conversion.
class G { m(): IterableIterator<string> { return ["x", "y"][Symbol.iterator](); } }
function f(a: unknown) { return (a as { m(): Generator<string> }).m(); }
console.log(f(new G()) === undefined);
for (const s of f(new G())) console.log(s);
console.log([...f(new G())]);
