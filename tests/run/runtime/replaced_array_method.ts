// The methods of arrays cannot be replaced: calls use the built-in ones.
const xs: any = [1];
try {
  xs.push = () => 7;
} catch (e: any) {
  console.log(e instanceof TypeError, e.message);
}
console.log(xs.push(2), xs);
// Other properties can be functions, and data may have the names.
xs.total = () => xs.length;
xs.values = "data";
console.log(xs.total(), xs.values, Object.keys(xs));
