/** Fetches a gzipped file and opens it in the browser. */
export async function unzipped(url: string): Promise<Uint8Array> {
  const r = await fetch(url);
  if (!r.ok || !r.body) throw new Error(`${url}: ${r.status}`);
  // Some servers undo the gzip on the way; the first two bytes tell.
  const got = new Uint8Array(await r.arrayBuffer());
  if (got[0] !== 0x1f || got[1] !== 0x8b) return got;
  return new Uint8Array(await new Response(new Blob([got]).stream().pipeThrough(new DecompressionStream("gzip"))).arrayBuffer());
}
