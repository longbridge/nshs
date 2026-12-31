// Objects of the standard modules' classes: what they keep is no property of
// theirs, their tags, JSON and iteration results are those of Node.
import { URL, URLSearchParams } from "url";
import { TextEncoder, TextDecoder } from "util";
import { Buffer, Blob } from "buffer";
import { ReadableStream, WritableStream, TransformStream } from "stream/web";
const show = (name: string, x: any) => {
  console.log(name, Object.prototype.toString.call(x), Object.keys(x), JSON.stringify(x));
};
const url = new URL("http://u:p@a.b:81/c?d=1#e");
show("url", url);
url.searchParams.append("f", "2");
console.log(url.href, url.searchParams === url.searchParams, { ...url });
const params = new URLSearchParams("a=1&b=2");
show("params", params);
console.log(params.entries().next(), Object.keys(params.keys().next()), JSON.stringify(params.values().next()));
const it = new URLSearchParams().entries();
console.log(it.next(), JSON.stringify(it.next()));
show("encoder", new TextEncoder());
show("decoder", new TextDecoder());
console.log(new TextDecoder().encoding, new TextDecoder("utf-8", { fatal: true }).fatal);
console.log(Object.keys(Buffer.from("ab")));
const blob = new Blob(["abc"], { type: "text/plain" });
show("blob", blob);
console.log(blob.size, blob.type);
const stream = new ReadableStream<string>({
  start(c) {
    show("controller", c);
    c.enqueue("x");
    c.close();
  },
});
show("readable", stream);
show("writable", new WritableStream());
show("transform", new TransformStream());
const reader = stream.getReader();
show("reader", reader);
(async () => {
  console.log(stream.locked, await reader.read(), JSON.stringify(await reader.read()));
})();
