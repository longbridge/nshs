// nsh-core/nshs#56
const NUMBER = /\d+/g;
const numbers: string[] = "a 1 b 22".match(NUMBER) ?? [];
console.log(numbers.join());
export {};
const list: string[] = "a 1".match(NUMBER) || [];
const fixed: readonly string[] = "b 2".match(NUMBER) ?? [];
console.log(list.length, fixed[0], ("none".match(NUMBER) ?? []).length);
