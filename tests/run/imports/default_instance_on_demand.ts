// A constant of another module whose type is needed before the module is
// checked (`typeof join` in a declaration): by the names of its own module.
import paths from "./modules/default_instance";

type Joined = ReturnType<typeof join>;
interface Holder {
  value: Joined;
}
function join(a: string) {
  return { path: paths.join(a) };
}
class Local {}
const h: Holder = { value: join("x") };
console.log(h.value.path, new Local() instanceof Local);
