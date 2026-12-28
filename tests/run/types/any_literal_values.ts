{
const o: any = {};
o.meta = { title: "T", artwork: [], sub: { list: [] } };
console.log(o.meta.artwork.length, JSON.stringify(o));
function f(x: any): string { return JSON.stringify(x); }
console.log(f({ a: [] }), f([[], {}]));
(o as any).m2 = { a: [] };
const g = () => { (o as any).x = { title: "T", artwork: [] }; }; g(); console.log(JSON.stringify(o.x));
}
