function pick<T>(xs: T[], f: (x: T) => string): string { return xs.map(f).join(); }
const choose = pick;
console.log(choose([1, 2], (n) => "n" + n.toFixed(1)));
