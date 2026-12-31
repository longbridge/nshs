// numbers
for (const t of ["0", "-0", "-0.0", "1.5", "-1.25", "123456789012345", "1234567890123456", "0.1", "0.000001", "0.0000001", "123456789.123456", "99999999999999.9", "9007199254740993", "1e3", "-1E-3", "0.30000000000000004", "5e-324", "1.7976931348623157e308", "1e400", "0.10", "10.50", "[1,2.5,-3]"]) {
  const v = JSON.parse(t); console.log(t, v, Object.is(v, -0), JSON.stringify(v));
}
for (const t of ["01", "-", "1.", ".5", "-.5", "1.e2", "00", "-01", "1e", "+1", "0x1", "1..2", "1.2.3", "--1", "", " ", "nul", "[1,]", "{\"a\":1,}", "{a:1}", "\"a", "\"a\nb\"", "\"\t\"", "{\"a\"}", "{\"a\":}", "[1 2]", "1 2", "\"\\x\"", "\"\\u12\"", "{\"a", "{\"a:1}", "[\"a\u0001bcdefghi\"]"]) {
  try { console.log("ok?", JSON.stringify(t), JSON.parse(t)); } catch (e) { console.log(JSON.stringify(t), (e as Error).name); }
}
// strings of each length, with a special unit at each place
let sum = 0;
for (let n = 0; n < 40; n++) for (let at = 0; at <= n; at++) for (const s of ["\"", "\\", "\n", "é", "中", "\u007f", "\u0080", " ", "!", "#", "[", "]", "\u001f"]) {
  const text = "abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGH".slice(0, at) + s + "abcdefghijklmnopqrstuvwxyz0123456789ABCDEFGH".slice(0, n - at);
  const o: any = JSON.parse(JSON.stringify({ [text]: text, z: [text] }));
  if (o[text] !== text || o.z[0] !== text || Object.keys(o).length !== 2) console.log("wrong", n, at, JSON.stringify(s));
  const t = JSON.parse(JSON.stringify({ a: text })) as { a: string };
  if (t.a !== text) console.log("wrong typed", n, at);
  sum += o[text].length;
}
console.log(sum);
// keys
const show = (t: string) => { const o = JSON.parse(t); console.log(JSON.stringify(o), Object.keys(o).join("|"), Object.values(o).join("|")); };
show('{"a":1,"b":2,"a":3}'); show('{"a":1,"b":2}'); show('{"b":1,"a":2}'); show('{"a":1,"bc":2}'); show('{"a":1,"b":2,"c":3}'); show('{"a":1}'); show('{}');
show('{"\\u0061":1,"a":2}'); show('{"a\\"b":1}'); show('{"a\\\\b":1,"c":{"a":{"a":[1,{"a":2}]}}}'); show('{"é":1,"é":2,"中":3}'); show('{"2":1,"1":2,"x":3,"0":4}'); show('{"":1," ":2}'); show('{"__proto__x":1,"constructor":2}'); show('{"a":1,"b":{"a":1,"b":{"a":5}},"a":{"b":2}}');
show('{"中文":"值","b":"\\n"}'); show(' { "a" : [ ] , "b" : { } , "c" : [ 1 , [ 2 , [ ] ] ] } ');
interface P { x: number; y?: string; z: { q: boolean | null }[] }
const ps = JSON.parse('[{"x":1,"y":"a","z":[{"q":true}]},{"z":[],"x":2},{"x":3,"z":[{"q":null},{"q":false}],"extra":5},{"extra":1,"x":4,"z":[]},{"x":5,"x":6,"z":[]},{"y":"b","x":7,"z":[]},{"\\u0078":8,"z":[]}]') as P[];
for (const p of ps) console.log(JSON.stringify(p), Object.keys(p).join(), p.x, p.y, p.z.length);
