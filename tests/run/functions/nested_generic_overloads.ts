// Overloads of nested functions, some of them generic.
function f() {
  let count = 0;
  function over(a: string): string;
  function over<T>(a: T): T;
  function over(a: any) { count++; return a; }
  const inner = () => over("in").length;
  return over(3) + over("s").length + over<number>(4) + inner() + count;
}
console.log(f());
function g<K>(k: K) {
  function pair(a: null): null;
  function pair<T>(a: T, b: K): [T, K];
  function pair(a: any, b?: any): any { return a === null ? null : [a, b]; }
  return [pair(null), pair(1, k)] as const;
}
console.log(g("k"), g(true));
