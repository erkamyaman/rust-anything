import assert from "node:assert/strict";
import test from "node:test";
import { probe } from "./probe.mjs";

test("pace each public request and preserve expected negative responses", async () => {
  const order = [];
  const response = new Response(null, { status: 401 });
  const wait = async (ms) => {
    await Promise.resolve();
    order.push(ms);
  };
  const request = () => {
    order.push("fetch");
    return response;
  };
  for (const path of ["/mcp", "/a2a"]) {
    assert.equal(await probe("https://example.org" + path, {}, wait, request), response);
  }
  assert.deepEqual(order, [250, "fetch", 250, "fetch"]);
});

test("checking every local page adds no delay", async () => {
  for (const host of ["127.0.0.1", "localhost", "[::1]"]) {
    await probe("http://" + host + ":8765/", {}, assert.fail, () => new Response());
  }
});

test("report a rate limit without replaying the request or logging its query", async () => {
  let count = 0;
  const options = { method: "POST", body: "payload" };
  const request = (url, init) => {
    count++;
    assert.equal(init, options);
    return new Response("<!doctype html>", { status: 429, headers: { "Retry-After": "8" } });
  };
  await assert.rejects(
    probe("https://example.org/a2a?private=1", options, () => {}, request),
    { message: "POST /a2a returned HTTP 429 (Retry-After: 8)" },
  );
  assert.equal(count, 1);
});
