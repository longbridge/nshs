// Throwing and catching any value.

// Throw all.
{
  class Http extends Error { constructor(public status: number, m: string) { super(m); this.name = "Http"; } }
  function g(v: any) { try { throw v; } catch (e) { return e; } finally { } }
  console.log(g(1), g("s"), g(null), g(undefined), g(true), g({ a: [1] }), g([1, 2]));
  try { throw new Http(404, "nf"); } catch (e) { if (e instanceof Http) console.log(e.status, e.message); else throw e; }
  try { try { throw "in"; } catch (e) { throw e; } } catch (e) { console.log(typeof e, e); }
  try { try { throw "in"; } finally { console.log("fin"); } } catch (e) { console.log(typeof e, e); }
  try { JSON.parse("{"); } catch (e) { console.log(e instanceof SyntaxError, (e as Error).name); }
  try { throw { code: "E", message: "obj" }; } catch ({ code, message }: any) { console.log(code, message); }
}

// Error use.
{
  function msg(e: unknown): string { return e instanceof Error ? e.message : String(e); }
  try { (null as any).x; } catch (e) { console.log(msg(e).length > 3); }
  try { throw new Error("a", { cause: "c" }); } catch (e: any) { console.log(e.cause, e.message, `${e}`, e.stack.length > 0, e.nope); }
  try { throw Object.assign(new Error("x"), { code: "EX" }); } catch (e) { const er = e as Error & { code?: string }; console.log(er.code, er.message); }
  try { throw new Error("n"); } catch (e) { const c = (e as { code?: string }).code; const d = (e as { message: string }).message; console.log(c, d); }
  let last: Error | undefined; try { throw new TypeError("tt"); } catch (e) { last = e as Error; } console.log(last?.name, last instanceof TypeError);
  const errs: Error[] = []; try { throw new RangeError("tt"); } catch (e) { errs.push(e as Error); console.error; } console.log(errs.length, errs[0].message);
}

// Error name getter.
{
  class E1 extends Error { get name() { return "E1"; } } const e = new E1("x"); console.log(e.name, String(e), (e as Error).name, e.message); class E2 extends Error { code: number; constructor(c: number) { super(); this.code = c; } get message() { return "code " + this.code; } } console.log(new E2(5).message, (new E2(6) as Error).message, String(new E2(7)));
}

// Error name in catch.
{
  class NotFound extends Error { override get name() { return "NotFound"; } } class Sub extends NotFound {} class Named extends Error { get name() { return this.constructor.name; } } for (const mk of [() => new NotFound("a"), () => new Sub("b"), () => new Named("c")]) { try { throw mk(); } catch (e) { console.log((e as Error).name, `${e}`, e instanceof NotFound); } } function f(e: any) { return e.name + ":" + e.message; } console.log(f(new NotFound("q")));
}

// Error own message.
{
  class M extends Error { get message() { return "getter"; } } console.log(new M("given").message, new M().message);
}
