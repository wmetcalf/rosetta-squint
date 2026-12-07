import { PNG } from "pngjs";

import { DecodeError } from "../errors.js";
import type { DecodedImage } from "../types.js";
import { checkDimensions } from "./limits.js";

// PNG IHDR chunk layout (after the 8-byte signature):
//   offset  8: chunk length (4 bytes, big-endian)
//   offset 12: chunk type "IHDR" (4 bytes)
//   offset 16: width (4 bytes, big-endian)
//   offset 20: height (4 bytes, big-endian)
//   offset 24: bit depth (1 byte)
//   offset 25: color type (1 byte)
const PNG_IHDR_WIDTH_OFFSET = 16;
const PNG_IHDR_HEIGHT_OFFSET = 20;
const PNG_IHDR_BITDEPTH_OFFSET = 24;
const PNG_IHDR_COLORTYPE_OFFSET = 25;

function readPngIhdrDimensions(bytes: Uint8Array): { width: number; height: number } | null {
  if (bytes.length < PNG_IHDR_HEIGHT_OFFSET + 4) return null;
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  return {
    width: view.getUint32(PNG_IHDR_WIDTH_OFFSET, false),
    height: view.getUint32(PNG_IHDR_HEIGHT_OFFSET, false),
  };
}

function readPngHeaderBitDepth(bytes: Uint8Array): { bitDepth: number; colorType: number } | null {
  if (bytes.length < PNG_IHDR_COLORTYPE_OFFSET + 1) return null;
  return {
    bitDepth: bytes[PNG_IHDR_BITDEPTH_OFFSET]!,
    colorType: bytes[PNG_IHDR_COLORTYPE_OFFSET]!,
  };
}

const CRC_TABLE = (() => {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c >>> 0;
  }
  return table;
})();

function crc32(bytes: Uint8Array, start: number, end: number): number {
  let c = 0xffffffff;
  for (let i = start; i < end; i++) c = CRC_TABLE[(c ^ bytes[i]!) & 0xff]! ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

/**
 * Remove intact tRNS chunks from a colour type 0 (grayscale) or 2 (truecolour)
 * PNG. Those types carry transparency only as a colour key: Pillow opens them
 * as 1/L/I;16/RGB with info["transparency"] and the golden generator converts
 * them to RGB, so the key never touches the samples (SPEC §11). pngjs instead
 * zeroes all four channels of every key-coloured pixel. A tRNS is removed only
 * when IHDR comes first and its CRC is valid; before IDAT it must also hold at
 * least the key (2 bytes for type 0, 6 for type 2: Pillow reads that prefix).
 * Pillow ignores a tRNS after IDAT. Anything else returns the input unchanged
 * so pngjs still reports the canonical error.
 */
function stripColourKeyTrns(bytes: Uint8Array, colourType: number): Uint8Array {
  if (String.fromCharCode(...bytes.subarray(12, 16)) !== "IHDR") return bytes;
  const keyLength = colourType === 0 ? 2 : 6;
  let seenIdat = false;
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const kept: Array<[number, number]> = [];
  let pos = 8;
  let keepFrom = 0;
  let stripped = false;
  while (pos + 12 <= bytes.length) {
    const length = view.getUint32(pos, false);
    const end = pos + 12 + length;
    if (end > bytes.length) return bytes;
    const type = String.fromCharCode(bytes[pos + 4]!, bytes[pos + 5]!, bytes[pos + 6]!, bytes[pos + 7]!);
    if (type === "IDAT") seenIdat = true;
    if (type === "tRNS") {
      // Pillow stops reading chunks at the first IDAT, so a later tRNS is
      // ignored there and is removed here whatever its length.
      if (!seenIdat && length < keyLength) return bytes;
      if (crc32(bytes, pos + 4, pos + 8 + length) !== view.getUint32(pos + 8 + length, false)) return bytes;
      kept.push([keepFrom, pos]);
      keepFrom = end;
      stripped = true;
    }
    pos = end;
    if (type === "IEND") break;
  }
  if (!stripped) return bytes;
  kept.push([keepFrom, bytes.length]);
  const out = new Uint8Array(kept.reduce((n, [a, b]) => n + (b - a), 0));
  let at = 0;
  for (const [a, b] of kept) {
    out.set(bytes.subarray(a, b), at);
    at += b - a;
  }
  return out;
}

export function decodePng(bytes: Uint8Array): DecodedImage {
  // Check declared dimensions before invoking pngjs to catch decompression bombs early.
  const ihdrDims = readPngIhdrDimensions(bytes);
  if (ihdrDims !== null) {
    checkDimensions(ihdrDims.width, ihdrDims.height, "png");
  }

  const colourType = bytes.length > PNG_IHDR_COLORTYPE_OFFSET ? bytes[PNG_IHDR_COLORTYPE_OFFSET] : undefined;
  if (colourType === 0 || colourType === 2) bytes = stripColourKeyTrns(bytes, colourType);

  const buf = Buffer.from(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const header = readPngHeaderBitDepth(bytes);
  const is16bit = header?.bitDepth === 16;

  let png: PNG;
  try {
    // Use skipRescale only for 16-bit images so we can apply PIL-compatible conversion.
    // For 1/2/4/8-bit images, pngjs's normal scaling is already correct.
    png = PNG.sync.read(buf, is16bit ? { skipRescale: true } : {});
  } catch (e: any) {
    throw new DecodeError("corruptInput", "png", `PNG.sync.read failed: ${e.message ?? e}`);
  }

  const width = png.width;
  const height = png.height;
  const ct = (png as any).colorType as number;

  // Determine if the source image has an alpha channel.
  //   color type 0 = grayscale (no alpha)
  //   color type 2 = RGB (no alpha)
  //   color type 3 = paletted (alpha iff tRNS chunk present — pngjs sets `alpha` boolean)
  //   color type 4 = grayscale+alpha
  //   color type 6 = RGB+alpha
  const sourceAlphaFlag = (png as any).alpha === true;
  const sourceHasAlpha = ct === 4 || ct === 6 || (ct === 3 && sourceAlphaFlag);

  if (is16bit) {
    // pngjs data is a Uint16Array with skipRescale=true: one uint16 per channel (RGBA layout).
    // PIL conversion rules (from PIL/PngImagePlugin.py rawmode handling):
    //   colorType 0 (16-bit grayscale, no alpha): min(value, 255)
    //   all other 16-bit types:                   value >> 8  (top byte)
    const src = png.data as unknown as Uint16Array;
    const useClip = ct === 0; // only 16-bit grayscale uses min(v, 255)

    if (sourceHasAlpha) {
      // Output is RGBA (4 channels)
      const out = new Uint8Array(width * height * 4);
      for (let i = 0; i < width * height * 4; i++) {
        const v = src[i]!;
        out[i] = useClip ? Math.min(v, 255) : (v >> 8);
      }
      return { width, height, data: out, channels: 4, format: "png" };
    } else {
      // Output is RGB (3 channels); pngjs expands grayscale to R=G=B in RGBA buffer
      const out = new Uint8Array(width * height * 3);
      let si = 0;
      let di = 0;
      for (let i = 0; i < width * height; i++) {
        const r = src[si]!;
        const g = src[si + 1]!;
        const b = src[si + 2]!;
        // si+3 is alpha (always 65535 for no-alpha images) — skip
        out[di] = useClip ? Math.min(r, 255) : (r >> 8);
        out[di + 1] = useClip ? Math.min(g, 255) : (g >> 8);
        out[di + 2] = useClip ? Math.min(b, 255) : (b >> 8);
        si += 4;
        di += 3;
      }
      return { width, height, data: out, channels: 3, format: "png" };
    }
  }

  // 8-bit (or 1/2/4-bit expanded to 8-bit by pngjs): data is a Buffer with uint8 RGBA values.
  if (sourceHasAlpha) {
    return {
      width,
      height,
      data: new Uint8Array(png.data),
      channels: 4,
      format: "png",
    };
  }

  // Convert RGBA → RGB by dropping the alpha byte.
  // For grayscale source, pngjs has already expanded R=G=B; we just drop alpha.
  const rgbData = new Uint8Array(width * height * 3);
  let si = 0;
  let di = 0;
  for (let i = 0; i < width * height; i++) {
    rgbData[di] = png.data[si]!;
    rgbData[di + 1] = png.data[si + 1]!;
    rgbData[di + 2] = png.data[si + 2]!;
    si += 4;
    di += 3;
  }
  return {
    width,
    height,
    data: rgbData,
    channels: 3,
    format: "png",
  };
}
