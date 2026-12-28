export const { a, b } = { a: 1, b: 2 };
export const [p, q] = [3, 4];
export let z = 1;
export enum E { X }
function hid(): number { return 1; }
export { hid as shown };
export default class K { v = 1; }
export namespace N { export const t = 5; }
const inner = 3; export const outer = inner + 1;
