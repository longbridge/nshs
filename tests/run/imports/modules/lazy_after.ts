import { log } from "./lazy_log";
import { more } from "./lazy_waits";
log("after runs " + more);
export const twice = more * 2;
