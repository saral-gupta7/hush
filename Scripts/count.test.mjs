// node --test Scripts/count.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";
import { home, person } from "../web/api/_person.js";

const MAC = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 Version/26.0 Safari/605.1.15";
const ask = (ip, agent = MAC, more = {}) => person({ method: "GET", headers: { "x-real-ip": ip, "user-agent": agent, ...more } }, "key");

test("one person is one mark, whatever they use and however often they come", () => {
  assert.equal(ask("203.0.113.7"), ask("203.0.113.7"));
  assert.equal(ask("203.0.113.7"), ask("::ffff:203.0.113.7", "Mozilla/5.0 (Windows NT 10.0) Chrome/140"));
  // A computer changes the second half of its IPv6 address every day.
  assert.equal(ask("2001:db8:1:2:aaaa:bbbb:cccc:dddd"), ask("2001:0DB8:0001:0002::9"));
  assert.equal(home("2001:db8::1"), "2001:db8:0:0");
});
test("two people are two marks", () => {
  assert.notEqual(ask("203.0.113.7"), ask("203.0.113.8"));
  assert.notEqual(ask("2001:db8:1:2::1"), ask("2001:db8:1:3::1"));
});
test("machines, looks ahead and unknown callers leave none", () => {
  for (const agent of ["curl/8.7", "Homebrew/5.0", "Mozilla/5.0 (compatible; Googlebot/2.1)", "Mozilla/5.0 HeadlessChrome/140", ""]) assert.equal(ask("203.0.113.7", agent), "");
  assert.equal(ask("203.0.113.7", MAC, { "sec-purpose": "prefetch" }), "");
  assert.equal(ask(""), "");
  assert.equal(person({ method: "HEAD", headers: { "x-real-ip": "203.0.113.7", "user-agent": MAC } }, "key"), "");
  assert.equal(person({ method: "GET", headers: { "x-real-ip": "203.0.113.7", "user-agent": MAC } }, undefined), "");
});
test("the mark doesn’t show the address", () => assert.match(ask("203.0.113.7"), /^[0-9a-f]{32}$/));
