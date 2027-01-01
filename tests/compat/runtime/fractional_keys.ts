// Numbers as property names: the text JavaScript gives them.
export {};
const space = { 0.5: 2, 1: 4, 1.5: 6 } as const;
console.log(space[0.5], space[1], space["0.5"], JSON.stringify(space));
type Sizes = { 0.5: string; 2: number };
const sizes: Sizes = { 0.5: "x", 2: 3 };
console.log(sizes[0.5] + sizes[2]);
const named = { 1e3: "a", 0x10: "b", 1e21: "c", 1e-7: "d" };
console.log(named[1000], named[16], named[1e21], named[1e-7], Object.keys(named).join());
const { 0.5: half, [1.5]: more } = space;
console.log(half, more);
