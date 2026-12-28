import { URL, URLSearchParams } from "url";
const p = new URLSearchParams(new Map([["a", "1"], ["b", "2"]]));
console.log([...p].length, [...p.keys()].join(), p.toString(), new URLSearchParams([["x", "1"]]).toString(), new URLSearchParams({ q: "z z" }).toString());
for (const [k, v] of p) console.log(k, v);
console.log(new URL(new URL("https://a.b/c")).href, URL.canParse(new URL("https://a.b")));
