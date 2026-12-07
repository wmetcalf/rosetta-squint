package imagedecode

import (
	"bytes"
	"image"
	"image/gif"
)

// gifGlobalColorTable reads the global color table from raw GIF bytes, returning
// the RGB triples (one [3]byte per palette entry). Returns nil if no global
// color table is present or the data is too short.
func gifGlobalColorTable(b []byte) [][3]byte {
	if len(b) < 13 {
		return nil
	}
	flags := b[10]
	if flags>>7 == 0 {
		return nil // no global color table
	}
	entries := 1 << (int(flags&0x7) + 1)
	offset := 13
	if offset+entries*3 > len(b) {
		return nil
	}
	palette := make([][3]byte, entries)
	for i := 0; i < entries; i++ {
		palette[i] = [3]byte{b[offset], b[offset+1], b[offset+2]}
		offset += 3
	}
	return palette
}

// gifTransparentIndex scans the GIF byte stream for a Graphic Control Extension
// and returns the transparent color index, or -1 if none.
func gifTransparentIndex(b []byte, gctEntries int) int {
	pos := 13 + gctEntries*3
	for pos < len(b) {
		switch b[pos] {
		case 0x21: // Extension introducer
			if pos+1 >= len(b) {
				return -1
			}
			isGCE := b[pos+1] == 0xF9
			pos += 2
			for pos < len(b) {
				sz := int(b[pos])
				pos++
				if sz == 0 {
					break
				}
				if isGCE && sz >= 4 && pos+sz-1 < len(b) {
					packed := b[pos]
					if packed&0x01 != 0 {
						return int(b[pos+3])
					}
					isGCE = false
				}
				pos += sz
			}
		case 0x2C: // Image descriptor
			return -1
		case 0x3B: // Trailer
			return -1
		default:
			pos++
		}
	}
	return -1
}

func decodeGif(b []byte) (DecodedImage, error) {
	// Sniff dimensions without full decode to guard against decompression bombs.
	cfg, err := gif.DecodeConfig(bytes.NewReader(b))
	if err != nil {
		return DecodedImage{}, newError(CorruptInput, Gif, true, "gif.DecodeConfig failed: "+err.Error())
	}
	if err := checkDimensions(cfg.Width, cfg.Height, Gif); err != nil {
		return DecodedImage{}, err
	}

	img, err := gif.Decode(bytes.NewReader(b))
	if err != nil {
		return DecodedImage{}, newError(CorruptInput, Gif, true, "gif.Decode failed: "+err.Error())
	}
	bnds := img.Bounds()
	width := bnds.Dx()
	height := bnds.Dy()

	p, isPaletted := img.(*image.Paletted)

	// Pillow's first frame is the whole logical screen, its palette is the
	// frame's local colour table when present (else the global one), and the
	// area the frame does not cover is filled with the transparency index, or
	// index 0 without one (GifImagePlugin.load_prepare). Go returns only the
	// frame rectangle and zeroes the transparent palette entry, so rebuild that
	// canvas from the raw bytes.
	if frame, ok := gifFirstFrame(b); ok && isPaletted {
		return gifCanvas(p, frame, cfg.Width, cfg.Height), nil
	}

	// Determine if the image has transparency and which palette index is transparent.
	// Go's image/gif decoder zeroes the RGB of the transparent palette entry (sets it to
	// {0,0,0,0}). PIL/Pillow preserves the original palette RGB. To match the reference
	// golden outputs we read the original palette from the raw GIF bytes.
	transpIdx := -1
	var rawPalette [][3]byte
	if isPaletted {
		rawPalette = gifGlobalColorTable(b)
		if rawPalette != nil {
			transpIdx = gifTransparentIndex(b, len(rawPalette))
		}
	}

	hasAlpha := transpIdx >= 0
	if !hasAlpha && !isPaletted {
		// Non-palette GIF (unusual): scan all pixels for alpha != 0xFFFF
		for y := bnds.Min.Y; y < bnds.Max.Y && !hasAlpha; y++ {
			for x := bnds.Min.X; x < bnds.Max.X; x++ {
				_, _, _, a := img.At(x, y).RGBA()
				if a != 0xFFFF {
					hasAlpha = true
					break
				}
			}
		}
	}

	channelCount := 3
	channels := RGB
	if hasAlpha {
		channelCount = 4
		channels = RGBA
	}

	out := make([]byte, width*height*channelCount)
	idx := 0

	if isPaletted && rawPalette != nil {
		// Fast path: use raw palette index to avoid premultiplied-alpha loss.
		// For transparent pixels, use the original palette RGB (not Go's zeroed {0,0,0}).
		for y := bnds.Min.Y; y < bnds.Max.Y; y++ {
			for x := bnds.Min.X; x < bnds.Max.X; x++ {
				pixOffset := p.PixOffset(x, y)
				palIdx := int(p.Pix[pixOffset])
				var r, g, bl byte
				var a byte = 255
				if palIdx < len(rawPalette) {
					rgb := rawPalette[palIdx]
					r, g, bl = rgb[0], rgb[1], rgb[2]
				}
				if palIdx == transpIdx {
					a = 0
				}
				out[idx] = r
				out[idx+1] = g
				out[idx+2] = bl
				idx += 3
				if hasAlpha {
					out[idx] = a
					idx++
				}
			}
		}
	} else {
		// Fallback: use At() for non-paletted images.
		for y := bnds.Min.Y; y < bnds.Max.Y; y++ {
			for x := bnds.Min.X; x < bnds.Max.X; x++ {
				r, g, bl, a := img.At(x, y).RGBA()
				out[idx] = byte(r >> 8)
				out[idx+1] = byte(g >> 8)
				out[idx+2] = byte(bl >> 8)
				idx += 3
				if hasAlpha {
					out[idx] = byte(a >> 8)
					idx++
				}
			}
		}
	}

	return DecodedImage{Width: width, Height: height, Data: out, Channels: channels, Format: Gif}, nil
}

// gifFrameInfo is what Pillow uses to build the first frame: its palette
// (local colour table, else global) and its transparency index (-1 if none).
type gifFrameInfo struct {
	palette     [][3]byte
	transparent int
}

// gifColorTable reads n RGB entries at off, or nil if the data is short.
func gifColorTable(b []byte, off, n int) [][3]byte {
	if off+n*3 > len(b) {
		return nil
	}
	t := make([][3]byte, n)
	for i := range t {
		t[i] = [3]byte{b[off+3*i], b[off+3*i+1], b[off+3*i+2]}
	}
	return t
}

// gifFirstFrame walks the blocks up to the first image descriptor. The
// transparency index comes from the last Graphic Control Extension before it.
func gifFirstFrame(b []byte) (gifFrameInfo, bool) {
	if len(b) < 13 {
		return gifFrameInfo{}, false
	}
	var global [][3]byte
	pos := 13
	if b[10]&0x80 != 0 {
		n := 1 << (int(b[10]&0x7) + 1)
		if global = gifColorTable(b, pos, n); global == nil {
			return gifFrameInfo{}, false
		}
		pos += n * 3
	}
	transparent := -1
	for pos < len(b) {
		switch b[pos] {
		case 0x21:
			if pos+1 >= len(b) {
				return gifFrameInfo{}, false
			}
			isGCE := b[pos+1] == 0xF9
			pos += 2
			for pos < len(b) {
				sz := int(b[pos])
				pos++
				if sz == 0 {
					break
				}
				if isGCE && sz >= 4 && pos+3 < len(b) {
					if b[pos]&0x01 != 0 { // sticky, like Pillow
						transparent = int(b[pos+3])
					}
					isGCE = false
				}
				pos += sz
			}
		case 0x2C:
			if pos+10 > len(b) {
				return gifFrameInfo{}, false
			}
			palette := global
			if packed := b[pos+9]; packed&0x80 != 0 {
				if palette = gifColorTable(b, pos+10, 1<<(int(packed&0x7)+1)); palette == nil {
					return gifFrameInfo{}, false
				}
			}
			if palette == nil {
				return gifFrameInfo{}, false
			}
			return gifFrameInfo{palette: palette, transparent: transparent}, true
		default:
			return gifFrameInfo{}, false
		}
	}
	return gifFrameInfo{}, false
}

// gifCanvas renders the first frame onto the logical screen the way Pillow
// does: frame pixels inside the frame rectangle, the fill index elsewhere.
// Palette RGB is kept for transparent pixels; alpha is 0 for the
// transparency index and the output is RGBA only when one is set.
func gifCanvas(p *image.Paletted, frame gifFrameInfo, width, height int) DecodedImage {
	fill := 0
	channels := RGB
	if frame.transparent >= 0 {
		fill = frame.transparent
		channels = RGBA
	}
	bpp := int(channels)
	out := make([]byte, width*height*bpp)
	frameRect := p.Bounds()
	i := 0
	for y := 0; y < height; y++ {
		for x := 0; x < width; x++ {
			idx := fill
			if (image.Point{X: x, Y: y}).In(frameRect) {
				idx = int(p.Pix[p.PixOffset(x, y)])
			}
			if idx < len(frame.palette) {
				out[i], out[i+1], out[i+2] = frame.palette[idx][0], frame.palette[idx][1], frame.palette[idx][2]
			}
			if bpp == 4 {
				out[i+3] = 255
				if idx == frame.transparent {
					out[i+3] = 0
				}
			}
			i += bpp
		}
	}
	return DecodedImage{Width: width, Height: height, Data: out, Channels: channels, Format: Gif}
}
