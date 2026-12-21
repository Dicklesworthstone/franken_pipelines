// Runs before the static assets: one canonical https host, and long caching for versioned addresses.
const HEADERS = {
  "Strict-Transport-Security": "max-age=31536000",
  "X-Content-Type-Options": "nosniff",
  "Referrer-Policy": "strict-origin-when-cross-origin",
  "X-Frame-Options": "SAMEORIGIN",
};
/** Chapters renamed since the first release, and their link previews. */
const MOVED = { gap: "filings", status: "engine" };
export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const www = url.hostname.startsWith("www.");
    if (www || url.protocol === "http:") {
      if (www) url.hostname = url.hostname.slice(4);
      url.protocol = "https:";
      return Response.redirect(url.href, 308);
    }
    const now = url.pathname.replace(/^\/(media\/share\/)?(gap|status)(?=[/.-]|$)/, (_, dir = "", id) => `/${dir}${MOVED[id]}`);
    if (now !== url.pathname) return Response.redirect(new URL(now, url).href, 301);
    const found = await env.ASSETS.fetch(request);
    const response = new Response(found.body, found);
    for (const [name, value] of Object.entries(HEADERS)) response.headers.set(name, value);
    if (found.ok && url.searchParams.has("v")) response.headers.set("Cache-Control", "public, max-age=31536000, immutable");
    if (found.ok && url.pathname.endsWith(".wasm")) response.headers.set("Content-Type", "application/wasm");
    return response;
  },
};
