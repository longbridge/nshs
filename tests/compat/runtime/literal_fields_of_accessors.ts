// A property some class has an accessor for, of a narrower type in others.
export {};
class Reply {
  code: number;
  constructor(code: number) {
    this.code = code;
  }
  get ok(): boolean {
    return this.code < 300;
  }
}
type Parsed = { ok: false; error: string } | { ok: true; text: string };
const parse = (text: string): Parsed => (text === "" ? { ok: false, error: "empty" } : { ok: true, text });
interface Verdict {
  ok: boolean;
  error: string;
}
const verdict = (): Verdict => ({ ok: false, error: "" });
const read = (r: { ok: boolean }): boolean => r.ok;
const parsed = (r: Parsed): boolean => r.ok;
const any: any = [parse("x"), parse("")];
for (const x of any) console.log(read(x), parsed(x));
console.log(verdict().ok, read(verdict()), read(new Reply(200)), read(new Reply(500)));
function write(r: { ok: boolean }, value: boolean): void {
  r.ok = value;
}
const p = parse("z");
write(p, false);
console.log(read(p), JSON.stringify(p));
