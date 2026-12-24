import { createHmac } from "node:crypto";

/** The part of an address that stays the same for a home: all of an IPv4 one, the first half of an IPv6 one. */
export function home(ip) {
  const old = ip.match(/^(?:::ffff:)?(\d+\.\d+\.\d+\.\d+)$/i);
  if (old) return old[1];
  if (!ip.includes(":")) return "";
  const [a, b] = ip.toLowerCase().split("::").map((x) => (x ? x.split(":") : []));
  const all = b ? [...a, ...Array(Math.max(0, 8 - a.length - b.length)).fill("0"), ...b] : a;
  return all.slice(0, 4).map((x) => x.replace(/^0+(?=.)/, "")).join(":");
}

/** A name for whoever is asking that says nothing about them, and is the same each time. Empty for a machine. */
export function person(request, key) {
  const agent = request.headers["user-agent"] ?? "";
  const asked = request.headers["sec-purpose"] ?? request.headers.purpose ?? "";
  if (request.method !== "GET" || !key || /prefetch|preview/.test(asked)) return "";
  if (!agent.startsWith("Mozilla/") || /bot|crawl|spider|slurp|preview|headless|externalhit|monitor|lighthouse/i.test(agent)) return "";
  const from = home(String(request.headers["x-real-ip"] ?? "").trim());
  return from && createHmac("sha256", key).update(from).digest("hex").slice(0, 32);
}
