// A class used as an object type with an optional property that its
// subclasses have, one of them, or none.
class E42 extends Error {
  code = 42;
}
class F extends Error {
  code: string | undefined = "f";
}
function g(e: Error): string {
  return String((e as { code?: string }).code);
}
console.log(g(new F("x")));
try {
  g(new F("m"));
} catch (e) {
  console.log((e as Error).message);
}
export {};
console.log(g(new Error("x")));
