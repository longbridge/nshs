// `Object.entries` of an object with a value of another type than its properties.
interface Row {
  id: number;
  name: string;
}
const row: Row = JSON.parse('{"id":1,"name":"n","extra":true}');
console.log(Object.entries(row), Object.values(row));
const dict: Record<string, string> = JSON.parse('{"a":"x","b":2}');
for (const read of [() => Object.entries(dict), () => Object.values(dict), () => Object.entries({ ...row })]) {
  try {
    console.log(read());
  } catch (e) {
    console.log(String(e));
  }
}
console.log(Object.entries(dict as any));
