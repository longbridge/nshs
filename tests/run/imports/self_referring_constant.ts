// A module's constant whose own closure refers to it, used before it in the
// module by a function without a declared result.
import shown from "./modules/self_referring";
console.log(shown({ text: "a", children: [{ text: "b" }, { children: [{ text: "c" }] }] }));
