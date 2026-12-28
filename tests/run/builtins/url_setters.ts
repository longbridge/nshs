// The setters of `URL` parse what they are given as WHATWG's: percent-encoded,
// normalized, and nothing changes for what is not valid.
import { URL } from "url";

const s = new URL("http://h.test/p");
s.pathname = "/new path/../b c";
s.search = "a=1&b=x y";
s.hash = "h i";
s.port = "81";
s.protocol = "https:";
s.hostname = "Other.test";
console.log(s.href, s.searchParams.get("b"));
s.port = "443";
console.log(s.host);
s.port = "nope";
s.port = "99999";
s.hostname = "";
s.protocol = "mailto";
console.log(s.href);
s.host = "z.test:8080";
s.username = "me@";
s.password = "p:w";
console.log(s.href);
s.searchParams.append("c", "é");
console.log(s.search);
s.search = "";
s.hash = "";
console.log(s.href, [...s.searchParams].length);
s.href = "https://q.test/?z=1";
console.log(s.pathname, s.searchParams.get("z"));
try {
  s.href = "nope";
} catch (e) {
  console.log(e instanceof TypeError, s.href);
}
