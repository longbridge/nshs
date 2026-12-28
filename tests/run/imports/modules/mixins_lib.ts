export type Ctor<T = {}> = new (...args: any[]) => T;
const unit = "ms";
export function Timed<B extends Ctor>(Base: B) { return class extends Base { at = 5; show() { return this.at + unit; } }; }
export const Evented = <B extends Ctor>(Base: B) => { class Evented extends Base { private hs: (() => void)[] = []; on(h: () => void) { this.hs.push(h); return this; } fire() { this.hs.forEach((h) => h()); } } return Evented; };
