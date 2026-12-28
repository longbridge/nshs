// Local generic functions that capture variables, as values.
function o(k: number) { function g<T>(x: T): [T, number] { return [x, k]; } const h = g<number>; return [[1, 2].map(g), h(3)]; }
console.log(o(5));
