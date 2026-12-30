/** The methods of strings that make HTML (Annex B of ECMAScript).
 *
 * @module
 */

/** `text` in an element `tag`, with an attribute when `name` is given. */
function __html(text: string, tag: string, name = "", value = ""): string {
  const attribute = name === "" ? "" : " " + name + "=\"" + value.split("\"").join("&quot;") + "\"";
  return "<" + tag + attribute + ">" + text + "</" + tag + ">";
}

String.prototype.anchor = function (this: string, value: string): string {
  return __html(this, "a", "name", value);
};
String.prototype.big = function (this: string): string {
  return __html(this, "big");
};
String.prototype.blink = function (this: string): string {
  return __html(this, "blink");
};
String.prototype.bold = function (this: string): string {
  return __html(this, "b");
};
String.prototype.fixed = function (this: string): string {
  return __html(this, "tt");
};
String.prototype.fontcolor = function (this: string, value: string): string {
  return __html(this, "font", "color", value);
};
String.prototype.fontsize = function (this: string, value: string): string {
  return __html(this, "font", "size", value);
};
String.prototype.italics = function (this: string): string {
  return __html(this, "i");
};
String.prototype.link = function (this: string, value: string): string {
  return __html(this, "a", "href", value);
};
String.prototype.small = function (this: string): string {
  return __html(this, "small");
};
String.prototype.strike = function (this: string): string {
  return __html(this, "strike");
};
String.prototype.sub = function (this: string): string {
  return __html(this, "sub");
};
String.prototype.sup = function (this: string): string {
  return __html(this, "sup");
};
