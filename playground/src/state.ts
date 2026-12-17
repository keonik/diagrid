// The shareable state of a drawing and its URL form: JSON, deflate-raw, base64url, in the hash.
// Nothing leaves the page; the link is the whole document.

export type Pins = Record<string, [number, number]>;
export interface Doc {
  src: string;
  theme: string;
  pins: Pins;
}

const PREFIX = "#v1=";

async function pipe(bytes: Uint8Array, stream: CompressionStream | DecompressionStream): Promise<Uint8Array> {
  const w = stream.writable.getWriter();
  void w.write(bytes as BufferSource).catch(() => {});
  void w.close().catch(() => {});
  return new Uint8Array(await new Response(stream.readable).arrayBuffer());
}

function toB64Url(b: Uint8Array): string {
  let s = "";
  for (let i = 0; i < b.length; i += 0x8000) s += String.fromCharCode(...b.subarray(i, i + 0x8000));
  return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function fromB64Url(t: string): Uint8Array {
  const s = atob(t.replace(/-/g, "+").replace(/_/g, "/"));
  return Uint8Array.from(s, (c) => c.charCodeAt(0));
}

export async function encode(doc: Doc): Promise<string> {
  const json = JSON.stringify({ s: doc.src, t: doc.theme, p: doc.pins });
  return PREFIX + toB64Url(await pipe(new TextEncoder().encode(json), new CompressionStream("deflate-raw")));
}

/** the document in `hash`, or null when it carries none (or is damaged) */
export async function decode(hash: string): Promise<Doc | null> {
  if (!hash.startsWith(PREFIX)) return null;
  try {
    const raw = await pipe(fromB64Url(hash.slice(PREFIX.length)), new DecompressionStream("deflate-raw"));
    const v = JSON.parse(new TextDecoder().decode(raw));
    if (typeof v.s !== "string") return null;
    const pins: Pins = {};
    for (const [id, p] of Object.entries(v.p ?? {})) {
      if (Array.isArray(p) && Number.isFinite(p[0]) && Number.isFinite(p[1])) pins[id] = [p[0], p[1]];
    }
    return { src: v.s, theme: typeof v.t === "string" ? v.t : "", pins };
  } catch {
    return null;
  }
}
