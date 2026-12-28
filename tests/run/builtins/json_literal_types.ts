// `JSON.parse<T>` into number and boolean literal types.
interface Settings {
  day: 1 | 2 | 3;
  on: true;
  size?: 1.5 | "auto";
  kind: { ok: true; value: number } | null;
}
const s = JSON.parse<Settings>('{"day": 2, "on": true, "size": "auto", "kind": {"ok": true, "value": 7}}');
console.log(s.day + 1, s.on, s.size, s.kind?.value);
const t = JSON.parse<Settings>('{"day": 3, "on": true, "size": 1.5, "kind": null}');
console.log(t.day, t.size, t.kind);
const days = JSON.parse<(1 | 2 | 3)[]>("[1, 2, 3]");
console.log(days.map((d) => d * 2).join());
for (const text of ['{"day": 4, "on": true, "kind": null}', '{"day": 1, "on": false, "kind": null}', '{"day": "1", "on": true, "kind": null}']) {
  try {
    JSON.parse<Settings>(text);
    console.log("parsed");
  } catch (e) {
    console.log(String(e));
  }
}
