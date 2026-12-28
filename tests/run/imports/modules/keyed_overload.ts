export interface Tokens { a: number; b: string }
const t: Tokens = { a: 1, b: "x" };
export function token<K extends keyof Tokens>(name: K): Tokens[K];
export function token(name: string): any { return name === "a" ? t.a : name === "b" ? t.b : name; }
