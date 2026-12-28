import { setTimeout as sleep } from "node:timers/promises";

// The two sequential suites can otherwise send over 60 requests in a few
// seconds, triggering a Cloudflare 429 page in place of the JSON under test.
export async function probe(url, options, wait = sleep, request = fetch) {
  const { hostname, pathname } = new URL(url);
  if (!["127.0.0.1", "localhost", "[::1]"].includes(hostname)) await wait(250);
  const response = await request(url, options);
  // Never replay sign-up, token exchange or task creation on a rate limit.
  if (response.status === 429) {
    const retry = response.headers.get("retry-after");
    throw new Error(`${options?.method ?? "GET"} ${pathname} returned HTTP 429` +
      (retry ? ` (Retry-After: ${retry})` : ""));
  }
  return response;
}
