// A static method of a class used as a value, called as a statement (it might
// be an assertion of its argument).
class First {
  static note(text: string): void {
    console.log("first", text);
  }
}
class Second extends First {
  static note(text: string): void {
    console.log("second", text);
  }
}
const pick = (second: boolean) => (second ? Second : First);
const Class = pick(false);
Class.note("a");
pick(true).note("b");
const holder = { Class: pick(true) };
holder.Class.note("c");
