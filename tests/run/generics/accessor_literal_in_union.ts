interface P { checked?: boolean; onChange?: (e: { checked: boolean }) => void }
function merge<T extends object>(c: (p: T) => string, ...parts: (Partial<T> | (() => unknown))[]): T { return parts[0] as any as T; }
const C = (p: P): string => "x";
let v = false;
const r = merge(C, { get checked() { return v; }, onChange: ({ checked: n }) => { v = n; } }, { checked: true });
r.onChange!({ checked: true }); console.log(v);
