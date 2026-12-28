function on1(event: "a", l: (e: number) => void): () => void { l(1); return () => {}; }
const s1 = on1("a", (e) => { if (e > 1) s1(); });
function on2(event: "a", l: (e: number) => void): () => void;
function on2(event: "b", l: (e: string) => void): () => void;
function on2(event: string, l: any): () => void { setTimeout(() => l(event === "a" ? 1 : "x"), 0); return () => console.log("stopped"); }
const s2 = on2("b", (e) => { console.log(e.length); if (e === "x") s2(); });
function f() { const s3 = on2("a", (e) => { console.log(e + 1); s3(); }); }
f();
