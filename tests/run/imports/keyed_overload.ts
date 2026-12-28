// The constraint of an overload's type parameter is of its module's types.
import { token } from "./modules/keyed_overload";
console.log(token("a") + 1, token("b"), (token as any)("zz"));
