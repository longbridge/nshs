import * as m from "./modules/star_outer.ts";
import { connect } from "./modules/star_outer.ts";
console.log(Object.keys(m).sort().join(","), m.connect(), connect(), m.seven, m.connect === connect);
const o = m; console.log(o.connect());
