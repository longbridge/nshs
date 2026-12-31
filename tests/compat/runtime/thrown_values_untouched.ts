// Nothing of a thrown value is called or read when it is caught.
{
  let calls = 0;
  class V { toString() { calls++; console.log("toString called"); return "V"; } toJSON() { calls++; return "j"; } }
  try { throw new V(); } catch (e) { console.log(e instanceof V, calls); }
  const o = { a: 1, toString() { calls++; return "o"; } };
  try { throw o; } catch (e) { console.log(e === o, calls); }
  Promise.reject(new V()).catch((e) => console.log(e instanceof V, calls));
  (async () => { try { await Promise.reject(o); } catch (e) { console.log(e === o, calls); } })();
  new Promise((_, r) => r(o)).catch(e => console.log(e === o, calls));
  new Promise(() => { throw o; }).catch(e => console.log(e === o, calls));
}
{
  class Bad { get message() { console.log("message read"); return "m"; } toString() { console.log("ts"); return "b"; } get [Symbol.toStringTag]() { console.log("tag"); return "t"; } }
  function thrower(x: unknown): never { throw x; }
  for (const v of [new Bad(), { toString() { console.log("TS"); return "z"; } }, Symbol("q"), 5n, null, undefined, [1], () => 1, new Map([[1, 2]])]) {
    try { thrower(v); } catch (e) { console.log(e === v, typeof e); } finally { console.log("fin"); }
  }
  async function f(v: unknown) { try { await (async () => { throw v; })(); } catch (e) { return e === v; } }
  f(new Bad()).then((x) => console.log(x));
  function* g() { try { yield 1; } catch (e) { console.log(e instanceof Bad); yield 2; } }
  const i = g(); i.next(); console.log(i.throw(new Bad()).value);
  Promise.allSettled([Promise.reject(new Bad())]).then((r) => console.log(r[0].status));
  Promise.any([Promise.reject(new Bad())]).catch((e) => console.log(e.errors.length, e.errors[0] instanceof Bad));
}
