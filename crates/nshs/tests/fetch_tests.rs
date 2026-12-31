use nshs::{Vm, VmConfig};

fn run_both_modes(src: &str) {
    for jit in [false, true] {
        let mut vm = Vm::with_config(VmConfig {
            jit,
            ..VmConfig::default()
        });
        vm.register_extension(nshs::modules::net::entry).unwrap();
        vm.load("fetch_test.ts", src).unwrap_or_else(|e| {
            panic!("failed to compile/load (jit={jit}): {e}");
        });
        vm.block_on_idle().unwrap_or_else(|e| {
            panic!("runtime error (jit={jit}): {e}");
        });
    }
}

#[test]
fn fetch_headers_redirects_and_abort_controller() {
    let src = r#"
import assert from "assert";
import http, { IncomingMessage, ServerResponse } from "http";
import {
  AbortController,
  AbortSignal,
  Headers,
  Request,
  Response,
  fetch,
} from "fetch";

interface EchoJson {
  method: string;
  path: string;
  custom: string;
  body: string;
}

// 1. Headers & Response helpers
const h = new Headers({ "X-Custom": "one", "Content-Type": "text/plain" });
h.append("x-custom", "two");
assert.strictEqual(h.get("x-custom"), "one, two");
assert.strictEqual(h.has("content-type"), true);
h.set("X-Custom", "replaced");
assert.strictEqual(h.get("x-custom"), "replaced");
h.delete("content-type");
assert.strictEqual(h.has("content-type"), false);

const staticResp = Response.json({ ok: true, count: 3 });
assert.strictEqual(staticResp.status, 200);
assert.strictEqual(staticResp.headers.get("content-type"), "application/json");

// 2. Local Hyper HTTP server for end-to-end fetch testing
const srv = http.createServer((req: IncomingMessage, res: ServerResponse) => {
  const url = req.url ?? "/";
  if (url === "/redirect") {
    res.writeHead(302, { Location: "/final" });
    res.end();
    return;
  }
  if (url === "/final") {
    res.writeHead(200, { "Content-Type": "text/plain" });
    res.end("arrived-at-final");
    return;
  }
  if (url === "/slow") {
    setTimeout(() => {
      res.writeHead(200, { "Content-Type": "text/plain" });
      res.end("too-late");
    }, 1500);
    return;
  }
  let body = "";
  req.setEncoding("utf8");
  req.on("data", (chunk: unknown) => {
    body += String(chunk);
  });
  req.on("end", () => {
    const custom = req.headers["x-test"] ?? "";
    res.writeHead(200, { "Content-Type": "application/json" });
    res.end(JSON.stringify({
      method: req.method ?? "GET",
      path: url,
      custom: String(custom),
      body,
    }));
  });
});

async function main(): Promise<void> {
  await new Promise<void>((resolve) => {
    srv.listen(0, "127.0.0.1", () => resolve());
  });
  const addr = srv.address()!;
  const base = `http://127.0.0.1:${addr.port}`;

  try {
    // POST + custom headers + typed JSON response + clone()
    const postRes = await fetch(new Request(`${base}/echo`, {
      method: "POST",
      headers: { "X-Test": "hello-fetch" },
      body: "payload-123",
    }));
    assert.strictEqual(postRes.ok, true);
    assert.strictEqual(postRes.status, 200);
    assert.strictEqual(postRes.redirected, false);
    const cloned = postRes.clone();
    const data = await postRes.json<EchoJson>();
    assert.strictEqual(data.method, "POST");
    assert.strictEqual(data.path, "/echo");
    assert.strictEqual(data.custom, "hello-fetch");
    assert.strictEqual(data.body, "payload-123");
    assert.ok((await cloned.text()).includes("payload-123"));

    // Redirect: follow
    const redRes = await fetch(`${base}/redirect`);
    assert.strictEqual(redRes.status, 200);
    assert.strictEqual(redRes.redirected, true);
    assert.ok(redRes.url.endsWith("/final"));
    assert.strictEqual(await redRes.text(), "arrived-at-final");

    // Redirect: manual
    const manRes = await fetch(`${base}/redirect`, { redirect: "manual" });
    assert.strictEqual(manRes.status, 302);
    assert.strictEqual(manRes.headers.get("location"), "/final");

    // Redirect: error
    let redErr = false;
    try {
      await fetch(`${base}/redirect`, { redirect: "error" });
    } catch (_e) {
      redErr = true;
    }
    assert.strictEqual(redErr, true);

    // Pre-aborted AbortController
    const preCtrl = new AbortController();
    preCtrl.abort(new Error("already-aborted"));
    assert.strictEqual(preCtrl.signal.aborted, true);
    let preCaught = "";
    try {
      await fetch(`${base}/final`, { signal: preCtrl.signal });
    } catch (e) {
      preCaught = (e as Error).message;
    }
    assert.strictEqual(preCaught, "already-aborted");

    // Mid-flight cancellation via AbortSignal.timeout + AbortSignal.any
    const c1 = new AbortController();
    const anySig = AbortSignal.any([c1.signal, AbortSignal.timeout(80)]);
    let timedOut = false;
    try {
      await fetch(`${base}/slow`, { signal: anySig });
    } catch (e) {
      timedOut = (e as Error).name === "TimeoutError" || (e as Error).message.includes("aborted");
    }
    assert.strictEqual(timedOut, true);
  } finally {
    srv.close();
  }
}

await main();
"#;
    run_both_modes(src);
}

/// What the objects of the module keep is no property of theirs, and headers
/// are iterated over by name, as in Node.
#[test]
fn fetch_classes_are_as_in_node() {
    run_both_modes(
        r#"
import assert from "assert";
import { AbortController, Headers, Request, Response } from "fetch";

const shown = (x: any) => Object.prototype.toString.call(x) + Object.keys(x).length + JSON.stringify(x);
const headers = new Headers({ a: "1" });
const controller = new AbortController();
assert.strictEqual(shown(headers), "[object Headers]0{}");
assert.strictEqual(shown(new Request("http://a/", { method: "POST", body: "b" })), "[object Request]0{}");
assert.strictEqual(shown(new Response("text", { status: 201 })), "[object Response]0{}");
assert.strictEqual(shown(controller), "[object AbortController]0{}");
assert.strictEqual(shown(controller.signal), "[object AbortSignal]0{}");

headers.append("c", "3");
headers.append("Set-Cookie", "x=1");
headers.append("B", "2");
headers.append("set-cookie", "y=2");
headers.append("C", "4");
const pairs = '[["a","1"],["b","2"],["c","3, 4"],["set-cookie","x=1"],["set-cookie","y=2"]]';
assert.strictEqual(JSON.stringify([...headers]), pairs);
assert.strictEqual(JSON.stringify([...headers.entries()]), pairs);
assert.strictEqual([...headers.values()].join(), "1,2,3, 4,x=1,y=2");
const names = headers.keys();
assert.strictEqual(JSON.stringify(names.next()), '{"value":"a","done":false}');
const seen: string[] = [];
headers.forEach((value, name) => seen.push(name + value));
assert.strictEqual(seen.join(), "a1,b2,c3, 4,set-cookiex=1,set-cookiey=2");

let calls = 0;
controller.signal.onabort = () => { calls++; };
controller.signal.addEventListener("abort", () => { calls += 10; });
controller.abort();
assert.strictEqual(calls, 11);
"#,
    );
}
