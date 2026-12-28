import { log } from "./lazy_log";
import { helper } from "./lazy_helper";
log("waits starts");
export const late = await new Promise<number>((ok) => setTimeout(() => ok(5), 5));
export const more = helper(late);
log("waits ends");
