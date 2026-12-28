// A function an object got by name (`Object.defineProperty`, a write through
// `any`), read as an optional property of a function type.
interface P { title?: string; onBack?: () => void }
function read(props: P): string { const own = props.onBack; if (own !== undefined) own(); return `${own !== undefined}`; }
const f = (): void => console.log("called");
const g = async () => { console.log("async"); };
const a: any = {}; a.onBack = f; console.log("plain", read(a));
const b: any = {}; Object.defineProperty(b, "onBack", { get: (): any => f, enumerable: true, configurable: true }); console.log("getter", read(b));
const c: any = {}; c.onBack = g; console.log("async plain", read(c));
const d: any = {}; Object.defineProperty(d, "onBack", { get: (): any => g, enumerable: true, configurable: true }); console.log("async getter", read(d));
const h: any = { onBack: g } as Partial<P>; console.log("async partial", read(h));
const e: any = {}; Object.defineProperty(e, "onBack", { get: (): any => h.onBack, enumerable: true, configurable: true }); console.log("getter of partial", read(e));
