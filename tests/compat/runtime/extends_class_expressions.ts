// Classes that extend class expressions, also by the name of a constant.
const C = class Named { who() { return "n"; } static make() { return new Named(); } }; class D extends C { more() { return this.who() + "!"; } } console.log(new D().more(), C.make().who(), C.name); const B = class { z = 1; }; class F extends B {} console.log(new F().z, B.name);
class G extends (class { q = 2; }) {} console.log(new G().q);
