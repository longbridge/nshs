export {};
{
type A = { type: "add"; n: number } | { type: "reset" }; type X = Extract<A, { type: "add" }>; const x: X = { type: "add", n: 1 }; console.log(x.n);
type M = { [K in A["type"]]: Extract<A, { type: K }> }; const m: M = { add: { type: "add", n: 2 }, reset: { type: "reset" } }; console.log(m.add.n);
type F = { [K in A["type"]]: (a: Extract<A, { type: K }>) => number }; const f: F = { add: (a) => a.n, reset: () => 0 }; console.log(f.add(x));
}
{
type Evt = `on${Capitalize<"click" | "key">}`; const hs: Partial<Record<Evt, () => string>> = { onClick: () => "c" }; console.log(hs.onClick?.(), hs.onKey?.());
type R = Record<`${"a" | "b"}-${1 | 2}`, number>; const r: R = { "a-1": 1, "a-2": 2, "b-1": 3, "b-2": 4 }; console.log(r["b-1"]);
}
{
const conf = { port: 80, host: "h" } satisfies Record<string, string | number>; console.log(conf.port.toFixed(1), conf.host.length);
type Route = { path: string; auth?: boolean }; const routes = { home: { path: "/" }, me: { path: "/me", auth: true } } satisfies Record<string, Route>; console.log(routes.me.auth, Object.keys(routes)); type RK = keyof typeof routes; const k: RK = "home"; console.log(routes[k].path);
const p = [1, 2] satisfies number[]; console.log(p.length); const h = { f: (x) => x.length } satisfies Record<string, (s: string) => number>; console.log(h.f("abc"));
}
