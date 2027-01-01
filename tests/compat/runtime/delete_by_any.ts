// `delete` of a dictionary's entries through `any`.
export {};
const sizes: Record<string, number> = { x: 1, y: 2, z: 3 };
function drop(o: any, key: string | number): boolean { return delete o[key]; }
console.log(drop(sizes, "x"), drop(sizes, "none"), sizes, "x" in sizes, Object.keys(sizes));
const rows: Record<number, string[]> = { 1: ["a"], 2: ["b"] };
console.log(drop(rows, 1), rows, rows[1] === undefined);
const wide: any = sizes;
delete wide.y;
console.log(sizes, JSON.stringify(wide));
sizes.x = 9;
console.log(sizes);
