// Syntax errors in a non-ASCII JSON module report positions in the JSON file,
// not shifted by the `export default ` prefix.
import bad from "./modules/bad_non_ascii.json";
console.log(bad);
