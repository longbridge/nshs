// What an async function returns: a promise settles its own, in as many turns.

// Async returns promise.
{
  const log: string[] = []; async function a() { return Promise.resolve(1); } async function b() { return 1; } a().then(() => log.push("a")); b().then(() => log.push("b")); Promise.resolve().then(() => log.push("1")).then(() => log.push("2")).then(() => log.push("3")).then(() => log.push("4")); setTimeout(() => console.log(log.join()), 5);
}

// Then returns promise.
{
  const log: string[] = []; Promise.resolve().then(() => Promise.resolve(1)).then(() => log.push("a")); Promise.resolve().then(() => log.push("1")).then(() => log.push("2")).then(() => log.push("3")).then(() => log.push("4")); setTimeout(() => console.log(log.join()), 5);
}

// Resolve with promise.
{
  const log: string[] = []; new Promise((r) => r(Promise.resolve(1))).then(() => log.push("a")); Promise.resolve().then(() => log.push("1")).then(() => log.push("2")).then(() => log.push("3")).then(() => log.push("4")); setTimeout(() => console.log(log.join()), 5);
}

// Return promise finally order.
{
  const log: string[] = []; const slow = () => new Promise<number>((r) => setTimeout(() => { log.push("slow"); r(1); }, 2)); async function a() { try { return slow(); } finally { log.push("fin"); } } a().then((v) => log.push("a" + v)); setTimeout(() => console.log(log.join()), 15);
}

// Return union promise.
{
  async function a(n: number): Promise<number> { const p: number | Promise<number> = n > 1 ? Promise.resolve(n) : n; return p; } a(1).then(console.log); a(2).then(console.log); const f = async (x: any) => x; f(Promise.resolve(5)).then(console.log); f(6).then(console.log);
}

// Return any promise in try.
{
  const f = async (x: any) => { try { return x; } catch { return "caught"; } }; f(Promise.reject(new Error("r"))).then(console.log, (e) => console.log("rej", e.message));
}

// Async method and arrow.
{
  class A { async m() { return this.n(); } async n() { return 3; } } new A().m().then(console.log); (async () => new A().n())().then(console.log);
}
