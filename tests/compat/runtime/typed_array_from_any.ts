const x: unknown = [1, 2]; console.log(Uint8Array.from(x as any));
const f = (a: any, m?: any) => Uint8Array.from(a, m); console.log(f([1, 2]), f([1, 2], (x: number) => x * 2));
const x1: any = [1, 2]; console.log(Uint8Array.from(x1));
const y: any = new Set([1, 2]); console.log(Uint8Array.from(y), Array.from(y));
const o: any = {}; Object.defineProperty(o, "h", { value: 1 }); o.v = 2; console.log(Object.getOwnPropertyNames(o), Object.keys(o));
