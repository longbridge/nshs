// Matching, replacing, splitting and joining strings of one and two bytes a
// unit.
const texts = ["the quick brown fox", "", "aaa", "é à ü ß x", "中文 abc 中", "a😀b😀", "\ud83d x \ude00", "A-B_c.D", "x".repeat(300), "a\nb\r\nc"];
const res: RegExp[] = [/[aeiou]/g, /[aeiou]/gi, /a/, /(\w)(\w)?/g, /x*/g, /(?<first>\w)(?<second>\S)?/g, /\b/g, /$/g, /^/gm, /(?=b)/g, /(?<=a)b/g, /(.)\1/g, /É/gi, /ß/giu, /./gu, /./g, /😀/gu, /[^\x00-\x7f]/g, /\s+/g, /b/y, /t/gy, /(z)?(a)/g, /\ude00/g, /c|b|a/gi];
const reps = ["-", "", "$&$&", "[$1|$2]", "$$", "$`", "$'", "<$<first>>", "$0", "$10$01$2x", "$", "中$&", "é"];
let h = 0; const lines: string[] = [];
for (const t of texts) for (const re of res) for (const r of reps) { re.lastIndex = 0; const s = t.replace(re, r); for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) | 0; h = (h + s.length + re.lastIndex) | 0; if (lines.length < 60 && (t.length * 7 + r.length) % 5 === 0 && t.length < 30) lines.push(JSON.stringify([re.source, t, r, s])); }
console.log(h); for (const l of lines) console.log(l);
for (const t of texts) console.log(JSON.stringify(t.toUpperCase()), JSON.stringify(t.toLowerCase()), t.toUpperCase().length, JSON.stringify(t.split(" ")), JSON.stringify(t.split("a")), t.split("").length, JSON.stringify(t.split("ab")), t.indexOf("b"), t.indexOf("bc"), t.indexOf("中"), t.indexOf("é"), t.indexOf("😀"), t.lastIndexOf("a"), t.includes("x x"), JSON.stringify(t.replaceAll("a", "$&!")), JSON.stringify(t.split("x", 2)));
console.log("İIıi".toLowerCase().length, "ŉ".toUpperCase(), "ABC".toUpperCase() === "ABC", "abc".toUpperCase());
// join
class P { constructor(public n: number) {} toString() { return `P${this.n}`; } }
const mixed: (number | string | null | undefined | boolean | P)[] = [1, "a", null, undefined, true, 2.5, -0, NaN, "é", "中"];
console.log(mixed.join("|"), [...mixed, new P(3)].join("+"), [new P(1), new P(2)].join(""), [1, 2, 3].join(), [1.5, NaN, -0, 1e21, 1e-7].join(";"), [true, false].join(" "), ([] as string[]).join("x"), ["only"].join("x"), [[1, 2], [3, [4, 5]]].join("/"));
const opt: (number | undefined)[] = [1, undefined, 3]; opt.length = 2; console.log(opt.join("-"), [10n, 20n].join("-"), String([1, [2, 3]]), `${["a", "b"]}`);
const holes = new Array<string>(3); console.log(holes.join("-"), JSON.stringify(new Array(4).join("ab")));
const ro: readonly string[] = ["x", "y"]; console.log(ro.join("中"), ["a", "b"].join(undefined), (["p", 1] as [string, number]).join("."));
const anys: any = JSON.parse('["a",1,null,{"b":1},[1,2]]'); console.log(anys.join("~"));
console.log(Array.from({ length: 50 }, (_, i) => "k" + i).join(", ").length, ["a".repeat(20) + "b".repeat(20), "c"].join("d".repeat(30)).length);
const thr = [{ toString(): string { throw new Error("no"); } }]; try { thr.join(); } catch (e) { console.log((e as Error).message); }
console.log(new Uint8Array([1, 2, 3]).join("-"), new Date(NaN) + "", [new Date(NaN)].join());
