function a<T>(b: T, o?: number): void { console.log(o); }
function b<T>(b: T, o?: number, s?: number): void { console.log(o, s); }
const at: number | undefined = Math.random() > 2 ? 1 : undefined;
a("x", at);
b("x", at, at);
