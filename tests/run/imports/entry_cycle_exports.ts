import { read, keys } from "./modules/entry_cycle_read";

const hidden = 40;
export type Count = number;
export let count = 1;
export function next(): number {
  return hidden + ++count;
}

console.log(read(), count, keys());
