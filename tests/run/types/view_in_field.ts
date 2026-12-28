class Ctl { s: Str<any>; constructor(s: Str<any>) { this.s = s; } push(x: number): string { return this.s.state + x; } }
class Str<R = any> {
  state = "readable";
  ctl: Ctl | null = null;
  constructor(src: { start(c: any): void }) { const c = new Ctl(this); this.ctl = c; src.start(c); }
}
function make(): Str<Uint8Array> { return new Str<Uint8Array>({ start(c: Ctl): void { console.log(c.push(1)); } }); }
const s = make(); console.log(s.ctl!.push(2));
const t = new Str<string>({ start(c: Ctl): void { console.log(c.push(1)); } });
{
class Str<R> { n: string = "a"; }
class Ctl { s: Str<any>; constructor(s: Str<any>) { this.s = s; } }
const s = new Str<number>(); const a = new Str<any>(); const c = new Ctl(s); console.log(c.s.n);
}
