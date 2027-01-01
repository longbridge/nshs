// A JSON module with non-ASCII text: source positions subtract the
// `export default ` prefix added when parsing it.
import names from "./modules/non_ascii.json";
console.log(names.a, names.b);
