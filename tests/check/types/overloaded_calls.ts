// A call of a function type of several signatures has to match one.
interface Over { (x: number): number; (x: string): string }
declare const over: Over;
const n: number = over(1);
over(true);
const m: number = over("s");
