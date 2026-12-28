// Variables, functions and types declared in `declare global`.
interface Conf { url: string }
declare global { var appx: number; var conf: Conf; var later: string | undefined; function greet(n: string): string; interface Array<T> { } interface Extra { e: number } }
globalThis.appx = 5; console.log(globalThis.appx, appx, appx + 1);
appx = 7; appx++; appx += 2; console.log(appx, globalThis.appx * 2);
globalThis.conf = { url: "u" }; console.log(conf.url, globalThis.conf.url.length, typeof later, globalThis.later);
globalThis.greet = (n: string) => "hi " + n; console.log(greet("a"), globalThis.greet("b"));
const x: Extra = { e: 1 }; console.log(x.e, [1].map((n) => n + 1));
function f() { return appx; } console.log(f(), "appx" in globalThis);
export {};
