import type { DecodedImage } from "rosetta-squint-decode";

/**
 * True when a decoded RGBA image's alpha comes from a transparency key (PNG
 * tRNS on colour types 0/2/3, GIF Graphic Control Extension index) rather than
 * from an alpha channel.
 *
 * Pillow opens those inputs as 1/L/I;16/RGB/P with info["transparency"], and
 * the reference hash converts them to RGB without compositing, so their
 * transparent pixels hash as the stored colour. The decoder still reports them
 * as RGBA (decode SPEC §11/§12); the alpha must be discarded here, not
 * composited onto black by the hash (squint/SPEC.md §2).
 */
export function alphaIsTransparencyKey(bytes: Uint8Array, d: DecodedImage): boolean {
  if (d.channels !== 4) return false;
  if (d.format === "gif") return true;
  if (d.format !== "png" || bytes.length <= 25) return false;
  // IHDR is always the first chunk: 8-byte signature, length (4), type (4),
  // width (4), height (4), bit depth (1), colour type (1).
  const isIhdr = bytes[12] === 0x49 && bytes[13] === 0x48 && bytes[14] === 0x44 && bytes[15] === 0x52;
  const ct = bytes[25];
  return isIhdr && (ct === 0 || ct === 2 || ct === 3);
}

/** Return the image every port hashes for `bytes`: a transparency key is dropped, not kept as alpha. */
export function canonicalDecoded(bytes: Uint8Array, d: DecodedImage): DecodedImage {
  if (!alphaIsTransparencyKey(bytes, d)) return d;
  const rgb = new Uint8Array(d.width * d.height * 3);
  for (let i = 0, o = 0; o < rgb.length; i += 4, o += 3) {
    rgb[o] = d.data[i]!;
    rgb[o + 1] = d.data[i + 1]!;
    rgb[o + 2] = d.data[i + 2]!;
  }
  return { ...d, data: rgb, channels: 3 };
}
