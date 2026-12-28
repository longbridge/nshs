type MB = "left" | "right" | "other" | "back";
interface Base { x: number }
type A = Base & ({ button: Exclude<MB, "left" | "other"> } | { button: "other"; nativeButton: number });
function on(f: (e: A) => void) { f({ x: 1, button: "other", nativeButton: 3 }); f({ x: 1, button: "back" }); }
on((e) => console.log(e.button === "other" ? e.nativeButton : 0));
on((e) => console.log(`${e.button}${e.button === "other" ? `:${e.nativeButton}` : ""} at ${e.x}`));
type MC = "left" | "right" | "middle";
type B = Pick<{ x: number; y: string; z: 1 }, "x" | "y"> & ({ button: Exclude<MC, "left"> } | { button: "other"; nativeButton: number });
function onB(f: (e: B) => void) { f({ x: 1, y: "", button: "other", nativeButton: 3 }); f({ x: 1, y: "", button: "right" }); }
onB((e) => console.log(`${e.button}${e.button === "other" ? `:${e.nativeButton}` : ""} at ${e.x}`));
type V = { k: number; button: "a" | "b" } | { k: number; button: "other"; n: number };
function g(w: V) { if (w.button === "other") console.log(w.n); }
type V2 = { button: "a" | "b"; k: number } | { button: "other"; n: number; k: number };
function h(w: V2) { if (w.button === "other") console.log(w.n); }
g({ k: 1, button: "other", n: 5 });
h({ k: 1, button: "other", n: 6 });
h({ k: 1, button: "a" });
