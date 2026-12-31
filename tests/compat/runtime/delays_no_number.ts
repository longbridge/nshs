// A delay that is no finite number is none.
const order: string[] = [];
for (const delay of [Infinity, NaN, -Infinity, -1]) {
  setTimeout(() => order.push(String(delay)), delay);
}
setTimeout(() => console.log(order.join(" ")), 20);
