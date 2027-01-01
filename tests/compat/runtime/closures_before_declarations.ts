// A function made before a variable is declared sees it once it is.
export {};
function make() { return { list: new Set<string>() }; }
function destructured() { const clear = () => { list.clear(); }; const { list } = make(); return clear; }
function later() { const go = () => p?.n; let p: { n: number } | undefined; p = { n: 1 }; return go; }
destructured()(); console.log(later()());
function a() { const go = () => n + 1; const n: number = 1; return go(); }
function b() { const go = () => n + 1; const n = 1; return go(); }
function c() { const go = () => n + 1; let n: number = 1; n = 5; return go(); }
function d() { const go = () => n + 1; let n = 1; n = 6; return go(); }
function e() { const go = () => n.length; const [n] = ["x"]; return go(); }
console.log(a(), b(), c(), d(), e());
