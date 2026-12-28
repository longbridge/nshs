import { log } from "./lazy_log";
import { shared } from "./lazy_shared";
import { helper } from "./lazy_helper";
log("a runs");
export const value = helper(shared + 1);
export let count = 0;
export function up() { return ++count; }
export class Thing { static made = value * 2; v = value; }
export default "a-default";
