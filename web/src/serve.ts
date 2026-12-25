/** Serves the built site locally the way the Worker does. PORT and OUT_DIR choose the port and folder. */
import { existsSync, statSync } from "node:fs";
import { join, normalize, resolve } from "node:path";

/** `host` keeps it to one address. On all of them a port is only free on some, and a browser may meet another program there. */
export function serve(out: string, port: number, host?: string) {
  const find = (path: string) => {
    const file = normalize(join(out, decodeURIComponent(path)));
    if (file !== out && !file.startsWith(out + "/")) return undefined;
    return [file, join(file, "index.html")].find((f) => existsSync(f) && statSync(f).isFile());
  };
  return Bun.serve({
    port,
    hostname: host,
    fetch(request) {
      const file = find(new URL(request.url).pathname);
      if (!file) return new Response(Bun.file(join(out, "404.html")), { status: 404 });
      return new Response(Bun.file(file), { headers: { "cache-control": "no-cache", "access-control-allow-origin": "*" } });
    },
  });
}
if (import.meta.main) {
  const out = resolve(import.meta.dir, "..", process.env.OUT_DIR ?? "out");
  console.log(`serving ${out} at ${serve(out, Number(process.env.PORT ?? 8790)).url}`);
}
