// Values that are one of several array types, where a union of them is
// expected: each stays what it is.
type Styled = (string | (string | null)[] | { style: any })[];
type Named = (string | (string | null)[] | { role: any })[];
type Content = string | { style: any } | Styled | Named;

const styled: Styled = ["x", { style: 1 }];
const named: Named = [["y", null], { role: "z" }];
const all: Content[] = [styled, named, "w", { style: 2 }];
const show = (v: Content): string => (typeof v === "string" ? v : JSON.stringify(v));
console.log(all.map(show).join(" "));
console.log(show(styled), show(named));
