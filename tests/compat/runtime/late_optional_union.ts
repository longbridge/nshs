// An optional property that is a function or not.
class P { constructor(public id: number) {} }
interface X { id: number; pick?: string | (() => string); get acc(): number | undefined }
const p = new P(1);
Object.assign(p, { pick: () => "fn", acc: 3 });
const show = (x: X) => { console.log(x.id, typeof x.pick === "function" ? x.pick() : x.pick, x.acc); };
show(p as X);
