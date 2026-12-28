import { log } from "./lazy_log";
log("eager runs");
export const open = () => import("./lazy_a");
export const e = 1;
