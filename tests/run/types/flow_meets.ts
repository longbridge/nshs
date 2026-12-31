// What is known of variables where ways through loops, `switch`, `try` and
// labeled statements meet.
{
  let w: number[] | undefined;
  for (const a of [] as number[][]) w = a;
  console.log(w === undefined, w?.length);
}
{
  function f(ok: boolean) {
    let x: string | undefined;
    try {
      if (!ok) throw new Error("e");
      x = "abc";
    } catch {
      x = "d";
    }
    return x.length;
  }
  console.log(f(true), f(false));
}
{
  let x: string;
  while (true) {
    x = "a";
    break;
  }
  console.log(x.length);
  function g(n: number) {
    let r: string | null = null;
    while (true) {
      if (n > 3) {
        r = "big" + n;
        break;
      }
      n++;
    }
    return r.length;
  }
  console.log(g(1));
}
{
  function f() {
    let w: number[] | undefined = [];
    for (let i = 0; i < 3; i++) {
      w.push(i);
      w = w.concat(i);
    }
    return w.length;
  }
  console.log(f());
}
{
  function f(xs: (string | null)[]) {
    let best: string | null = null;
    for (const x of xs) {
      if (x === null) continue;
      if (best === null || x > best) best = x;
    }
    if (best === null) return "none";
    return best.length + best;
  }
  console.log(f(["a", null, "c"]), f([]));
}
{
  function f(s: string) {
    let m: RegExpExecArray | null;
    const re = /\d/g;
    const out: string[] = [];
    while ((m = re.exec(s)) !== null) {
      out.push(m[0]);
    }
    return out.join();
  }
  console.log(f("a1b2"));
  function h(s: string) {
    let m: RegExpExecArray | null;
    const re = /\d/g;
    const out: string[] = [];
    do {
      m = re.exec(s);
      if (m) out.push(m[0]);
    } while (m);
    return out.join() + m;
  }
  console.log(h("a1b2"));
}
{
  interface N {
    v: number;
    next: N | null;
  }
  function last(n: N) {
    let c = n;
    while (c.next) c = c.next;
    return c.v;
  }
  function sum(n: N | null) {
    let s = 0;
    let c = n;
    while (c) {
      s += c.v;
      c = c.next;
    }
    return [s, c];
  }
  const l: N = { v: 1, next: { v: 2, next: null } };
  console.log(last(l), sum(l));
  function del(h: N | null, v: number) {
    let p: N | null = null,
      c = h;
    while (c && c.v !== v) {
      p = c;
      c = c.next;
    }
    if (!c) return h;
    if (p) p.next = c.next;
    else h = c.next;
    return h;
  }
  console.log(del(l, 2), del(l, 1));
}
{
  function f(k: number) {
    let x: string | undefined;
    switch (k) {
      case 1:
        x = "one";
        break;
      case 2:
        x = "two";
        break;
      default:
        x = "many";
    }
    return x.length;
  }
  console.log(f(1), f(3));
  function g(k: number) {
    let x: string | undefined;
    switch (k) {
      case 1:
        x = "one";
        break;
      case 2:
        return 0;
      default:
        throw new Error("x");
    }
    return x.length;
  }
  console.log(g(1), g(2));
}
{
  class P {
    cur: string | null = null;
    toks: string[] = ["a", "b"];
    next() {
      this.cur = this.toks.shift() ?? null;
    }
    run() {
      let o = "";
      this.next();
      while (this.cur !== null) {
        o += this.cur.toUpperCase();
        this.next();
      }
      return o + this.cur;
    }
  }
  console.log(new P().run());
}
{
  function f(a: number[]) {
    let i = 0;
    let found: { i: number } | undefined;
    do {
      if (a[i] === 3) {
        found = { i };
        break;
      }
      i++;
    } while (i < a.length);
    return found ? found.i : -1;
  }
  console.log(f([1, 2, 3]), f([1]));
  function g() {
    let v: string | number = 1;
    for (let i = 0; i < 2; i++) {
      if (typeof v === "number") v = String(v);
      else v = v.length;
    }
    return typeof v;
  }
  console.log(g());
}
{
  async function f() {
    let r: Response2 | undefined;
    let tries = 0;
    while (!r) {
      tries++;
      try {
        r = await get(tries);
      } catch (e) {
        if (tries > 5) throw e;
      }
    }
    return r.v + tries;
  }
  interface Response2 {
    v: number;
  }
  async function get(n: number): Promise<Response2> {
    if (n < 3) throw new Error("no");
    return { v: 10 };
  }
  console.log(await f());
  async function g() {
    let last: unknown;
    for (let i = 0; i < 3; i++) {
      try {
        return await get(i + 1);
      } catch (e) {
        last = e;
      }
    }
    throw last;
  }
  console.log(await g());
}
{
  function f(xs: string[]) {
    let prev: string | undefined;
    const o: string[] = [];
    for (const x of xs) {
      if (prev !== undefined) o.push(prev + x);
      prev = x;
    }
    return [o.join(), prev];
  }
  console.log(f(["a", "b", "c"]));
  function g(xs: string[]) {
    let a: string | null = null;
    let b: string | null = null;
    outer: for (const x of xs) {
      for (const y of xs) {
        if (x + y === "bc") {
          a = x;
          b = y;
          break outer;
        }
      }
    }
    return a !== null && b !== null ? a + b : "no";
  }
  console.log(g(["a", "b", "c"]), g([]));
}
{
  let timer: ReturnType<typeof setTimeout> | null = null;
  function s() {
    if (timer) clearTimeout(timer);
    timer = setTimeout(() => {
      timer = null;
      console.log("t", timer);
    }, 1);
  }
  s();
  s();
  let q: { n: number } | undefined = { n: 1 };
  const upd = () => {
    q = undefined;
  };
  if (q) {
    console.log(q.n);
    upd();
    console.log(q === undefined);
  }
}
{
  function f(o: { a?: { b?: number[] } }) {
    o.a ??= {};
    o.a.b ??= [];
    for (let i = 0; i < 2; i++) o.a.b.push(i);
    while (o.a.b.length > 1) o.a.b.pop();
    return o.a.b.length;
  }
  console.log(f({}));
  function g(m: Map<string, number[]>, k: string) {
    let l = m.get(k);
    if (!l) {
      l = [];
      m.set(k, l);
    }
    for (const x of [1, 2]) l.push(x);
    return l.length;
  }
  console.log(g(new Map(), "a"));
}
{
  function f(n: number) {
    let st: "a" | "b" | "c" = "a";
    let c = 0;
    while (st !== "c") {
      switch (st) {
        case "a":
          st = n > 1 ? "b" : "c";
          break;
        case "b":
          st = "c";
          break;
      }
      c++;
    }
    return st + c;
  }
  console.log(f(1), f(2));
}
{
  function f(x: string | number | null) {
    try {
      if (x === null) return "null";
      if (typeof x === "number") {
        x = x.toFixed(1);
      }
      return x.length + x;
    } finally {
      x = null;
    }
  }
  console.log(f(null), f(2), f("ab"));
  function g() {
    let r: number | undefined;
    try {
      r = JSON.parse("5") as number;
    } finally {
      console.log("fin");
    }
    return r + 1;
  }
  console.log(g());
  function h(s: string) {
    let v: { a: number } | null = null;
    try {
      v = JSON.parse(s) as { a: number };
    } catch {
      return "bad";
    }
    return v.a;
  }
  console.log(h('{"a":1}'), h("{"));
}
{
  class A {
    x: { n: number } | null = { n: 1 };
    drop() {
      this.x = null;
    }
    f(c: boolean) {
      if (this.x) {
        if (c) {
          this.drop();
        } else {
          if (!this.x) return 0;
        }
        return this.x.n;
      }
      return -1;
    }
  }
  console.log(new A().f(false));
  try {
    console.log(new A().f(true));
  } catch (e) {
    console.log(e instanceof TypeError);
  }
}
{
  function f(xs: string[][]) {
    let i = 0;
    let n = 0;
    let s: string[] | undefined;
    do {
      s = xs[i++] as string[] | undefined;
      if (i === 1) continue;
      s = ["q"];
      n += s.length;
    } while (s !== undefined && s.length > 0 && i < 5);
    return n;
  }
  console.log(f([]), f([["a"], ["b"]]));
}
{
  function f(xs: string[]) {
    let w: string | undefined = undefined;
    for (const x of xs) w = x;
    return w === undefined ? "none" : w;
  }
  console.log(f([]), f(["a"]));
  function g(k: string | undefined) {
    lbl: {
      if (k === undefined) break lbl;
      if (k === "a") return "A";
    }
    return k === undefined ? "u" : k;
  }
  console.log(g(undefined), g("a"), g("b"));
}
{
  function f(n: number) {
    while (true) {
      try {
        if (n > 2) break;
        n++;
      } catch {
        return -1;
      }
    }
    return n;
  }
  console.log(f(0));
  function last(h: N) {
    for (let n: N = h; ; n = n.next) {
      if (n.next === null) return n.v;
    }
  }
  interface N {
    v: number;
    next: N | null;
  }
  console.log(last({ v: 1, next: { v: 2, next: null } }));
}
{
  interface T {
    v: number;
    kids: T[] | null;
  }
  function f(r: T) {
    let level: T[] | null = [r];
    let s = 0;
    for (const n of level) {
      s += n.v;
      level = n.kids;
    }
    while (level) {
      const next: T[] = [];
      for (const n of level) {
        s += n.v;
        if (n.kids) next.push(...n.kids);
      }
      level = next.length ? next : null;
    }
    return s;
  }
  console.log(
    f({
      v: 1,
      kids: [
        { v: 2, kids: null },
        { v: 3, kids: [{ v: 4, kids: null }] },
      ],
    }),
  );
}
{
  function f(x: string | number | boolean) {
    switch (typeof x) {
      case "string":
        x = x.length;
      case "number":
        return x;
    }
    return x;
  }
  console.log(f("abc"), f(2), f(true));
  function g(k: "a" | "b" | "c" | undefined) {
    switch (k) {
      case "a":
      case "b":
        break;
      default:
        return "other";
    }
    const r: "a" | "b" = k;
    return r;
  }
  console.log(g("a"), g("c"));
}
{
  function f() {
    let x: string | undefined = "a";
    for (let i = 0; i < 2; i++) {
      if (i > 5) x = "b";
    }
    return x.length;
  }
  console.log(f());
  function g(a: string[]) {
    let x: string | null = "s";
    for (const y of a) {
      x = x + y;
      if (x.length > 2) continue;
      x += "!";
    }
    return x.length;
  }
  console.log(g(["a", "b"]));
  function h() {
    let o: { v: number; p: number[] | null } = { v: 1, p: null };
    o.p = [1];
    for (let i = 0; i < 2; i++) {
      o.p.push(i);
      if (i > 9) o.p = [];
    }
    return o.p.length;
  }
  console.log(h());
}
{
  function f() {
    let n: number | undefined = 0;
    let p: string | undefined = "a";
    while (n < 3) {
      n += 1;
      for (let j = 0; j < 2; j++) {
        p = p.toUpperCase() + j;
        n = n + 0;
      }
    }
    return [n + 1, p.length];
  }
  console.log(f());
  async function r<T>(fn: () => Promise<T>): Promise<T> {
    let err: Error | null = null;
    for (let i = 0; i < 2; i++) {
      try {
        return await fn();
      } catch (e) {
        err = e as Error;
      }
    }
    throw err;
  }
  let c = 0;
  console.log(
    await r(async () => {
      if (c++ === 0) throw new Error("x");
      return c;
    }),
  );
}
