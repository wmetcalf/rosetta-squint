import Foundation
import RosettaSquintDecode
import RosettaSquintHash

// Re-export the hash types so callers only need to import RosettaSquint.
public typealias Hash = RosettaSquintHash.Hash
public typealias ImageMultiHash = RosettaSquintHash.ImageMultiHash
public typealias ImageHashError = RosettaSquintHash.ImageHashError

// Re-export hex round-trip helpers.
public let hexToHash: (String) throws -> Hash = RosettaSquintHash.hexToHash
public let hexToFlathash: (String, Int) throws -> Hash = { hex, sz in
    try RosettaSquintHash.hexToFlathash(hex, hashSize: sz)
}
public let hexToMultiHash: (String) throws -> ImageMultiHash = RosettaSquintHash.hexToMultiHash

public enum RosettaSquint {
    /// Maximum allowed size for path-based decode inputs. Refuse anything
    /// larger BEFORE reading bytes. Callers that genuinely need to process
    /// images larger than this should decode via rosetta-squint-decode
    /// directly after explicit validation.
    public static let maxFileSize: Int = 256 * 1024 * 1024 // 256 MiB

    public enum RSError: Error, CustomStringConvertible {
        case io(String)
        case decode(RosettaSquintDecode.DecodeError)
        case hash(RosettaSquintHash.ImageHashError)
        case notRegularFile(String)
        case symlinkNotAllowed(String)
        case fileTooLarge(size: Int, max: Int)

        public var description: String {
            switch self {
            case .io(let s): return "io: \(s)"
            case .decode(let e): return "decode: \(e)"
            case .hash(let e): return "hash: \(e)"
            case .notRegularFile(let path): return "not a regular file: \(path)"
            case .symlinkNotAllowed(let path): return "symlink not allowed: \(path)"
            case .fileTooLarge(let size, let max):
                return "input file too large: \(size) bytes (max \(max) bytes / 256 MiB). "
                    + "For images above this threshold, decode via "
                    + "rosetta-squint-decode directly after explicit validation."
            }
        }
    }

    /// Bridge a `RosettaSquintDecode.DecodedImage` into the `RGBImage` shape
    /// expected by `RosettaSquintHash`. Both packages define a `Channels` enum
    /// with `.rgb` and `.rgba` cases — we map by name to avoid the clash.
    public static func adapt(_ d: RosettaSquintDecode.DecodedImage) -> RosettaSquintHash.RGBImage {
        let hashChannels: RosettaSquintHash.RGBImage.Channels =
            d.channels == RosettaSquintDecode.Channels.rgba ? .rgba : .rgb
        return RosettaSquintHash.RGBImage(
            width: d.width,
            height: d.height,
            data: d.data,
            channels: hashChannels
        )
    }

    /// True when a decoded RGBA image's alpha comes from a transparency key
    /// (PNG tRNS on colour types 0/2/3, GIF Graphic Control Extension index)
    /// rather than from an alpha channel.
    ///
    /// Pillow opens those inputs as 1/L/I;16/RGB/P with `info["transparency"]`,
    /// and the reference hash converts them to RGB without compositing, so
    /// their transparent pixels hash as the stored colour. The decoder still
    /// reports them as RGBA (decode SPEC §11/§12); the alpha must be discarded
    /// here, not composited onto black by the hash (squint/SPEC.md §2).
    static func alphaIsTransparencyKey(_ bytes: [UInt8], _ d: RosettaSquintDecode.DecodedImage) -> Bool {
        guard d.channels == RosettaSquintDecode.Channels.rgba else { return false }
        switch d.format {
        case .gif:
            return true
        case .png:
            // IHDR is always the first chunk: 8-byte signature, length (4),
            // type (4), width (4), height (4), bit depth (1), colour type (1).
            guard bytes.count > 25, Array(bytes[12..<16]) == Array("IHDR".utf8) else { return false }
            let ct = bytes[25]
            return ct == 0 || ct == 2 || ct == 3
        default:
            return false
        }
    }

    /// The image every port hashes for `bytes`: a transparency key is dropped
    /// (stored RGB kept), not kept as alpha.
    static func canonical(_ bytes: [UInt8], _ d: RosettaSquintDecode.DecodedImage) -> RosettaSquintHash.RGBImage {
        guard alphaIsTransparencyKey(bytes, d) else { return adapt(d) }
        var rgb = [UInt8]()
        rgb.reserveCapacity(d.width * d.height * 3)
        var i = 0
        while i + 3 < d.data.count {
            rgb.append(d.data[i])
            rgb.append(d.data[i + 1])
            rgb.append(d.data[i + 2])
            i += 4
        }
        return RosettaSquintHash.RGBImage(width: d.width, height: d.height, data: rgb, channels: .rgb)
    }

    /// Decode raw image bytes (any supported format) into an `RGBImage`.
    ///
    /// A transparency key (PNG tRNS on a non-alpha colour type, GIF
    /// transparency index) is dropped rather than returned as alpha, matching
    /// Pillow's `Image.open()` and the Python reference hashes (squint/SPEC.md §2).
    public static func decodeBytes(_ bytes: [UInt8]) throws -> RosettaSquintHash.RGBImage {
        do {
            let decoded = try RosettaSquintDecode.Decoder.decode(bytes)
            return canonical(bytes, decoded)
        } catch let e as RosettaSquintDecode.DecodeError {
            throw RSError.decode(e)
        }
    }

    /// Read a file from `path` and decode it into an `RGBImage`.
    ///
    /// Refuses symlinks (via POSIX `open(2)` with `O_NOFOLLOW`),
    /// non-regular files (FIFOs, `/dev/zero`, character devices, etc.)
    /// and files larger than `maxFileSize` BEFORE reading bytes — without
    /// these guards `Data(contentsOf:)` on `/dev/zero` would loop until
    /// OOM and a 300 MiB sparse file would allocate 300 MiB even though
    /// it contains no image. Callers who genuinely want symlink
    /// resolution must do it explicitly (for example via
    /// `URL(fileURLWithPath:).resolvingSymlinksInPath()`) before calling
    /// this method.
    ///
    /// We use POSIX `open(2)` with `O_NOFOLLOW` directly rather than
    /// `FileHandle(forReadingAtPath:)` because Foundation's path-based
    /// open follows symlinks unconditionally. The descriptor returned
    /// from `open` is wrapped in a `FileHandle` so the rest of the read
    /// can use the existing code. The regular-file and size checks then
    /// run against `fstat` on the open fd, not against the path, closing
    /// the TOCTOU window between the size check and the read. The read
    /// is bounded by `maxFileSize + 1` so a concurrent writer that grows
    /// the file post-stat is still rejected.
    public static func decodeFile(at path: String) throws -> RosettaSquintHash.RGBImage {
        // POSIX `open(2)` with O_NOFOLLOW: fails with ELOOP if the final
        // path component is a symlink.
        let fd = path.withCString { cpath -> Int32 in
            open(cpath, O_RDONLY | O_NOFOLLOW)
        }
        if fd < 0 {
            let err = errno
            if err == ELOOP {
                throw RSError.symlinkNotAllowed(path)
            }
            throw RSError.io("open failed: \(path): errno=\(err)")
        }
        // Wrap the descriptor in a FileHandle so we can reuse the existing
        // read loop. `closeOnDealloc: true` ensures the fd is released
        // when the handle goes away (or when we explicitly close below).
        let handle = FileHandle(fileDescriptor: fd, closeOnDealloc: true)
        defer { try? handle.close() }

        // fstat the open fd to defeat TOCTOU. POSIX `stat` struct lives in
        // Darwin/Glibc — Foundation doesn't surface fstat directly, but the
        // raw fd is exposed on FileHandle.
        var st = stat()
        guard fstat(handle.fileDescriptor, &st) == 0 else {
            throw RSError.io("fstat failed: \(path): errno=\(errno)")
        }
        // S_IFREG check: regular file
        let isRegular = (st.st_mode & S_IFMT) == S_IFREG
        if !isRegular {
            throw RSError.notRegularFile(path)
        }
        // st_size is off_t (Int64 on Darwin/Linux). Bound to Int with
        // overflow check.
        let rawSize = Int64(st.st_size)
        let size: Int
        if rawSize > Int64(Int.max) {
            size = Int.max
        } else if rawSize < 0 {
            size = 0
        } else {
            size = Int(rawSize)
        }
        if size > Self.maxFileSize {
            throw RSError.fileTooLarge(size: size, max: Self.maxFileSize)
        }
        // Read up to maxFileSize+1 bytes total. `readData(ofLength:)` may
        // return fewer bytes than requested in a single call (e.g. for
        // sockets, pipes, or partial reads on regular files); loop until
        // we hit EOF or the limit. If we get the (maxFileSize+1)th byte
        // it means the file grew after fstat → reject.
        let limit = Self.maxFileSize + 1
        var data = Data()
        data.reserveCapacity(min(size, Self.maxFileSize) + 1)
        while data.count < limit {
            let chunk = handle.readData(ofLength: limit - data.count)
            if chunk.isEmpty { break }
            data.append(chunk)
        }
        if data.count > Self.maxFileSize {
            throw RSError.fileTooLarge(size: data.count, max: Self.maxFileSize)
        }
        return try decodeBytes(Array(data))
    }

    // MARK: - phash

    public static func phash(at path: String, hashSize: Int = 8) throws -> Hash {
        let img = try decodeFile(at: path)
        return try RosettaSquintHash.phash(img, hashSize: hashSize)
    }

    public static func phash(bytes: [UInt8], hashSize: Int = 8) throws -> Hash {
        let img = try decodeBytes(bytes)
        return try RosettaSquintHash.phash(img, hashSize: hashSize)
    }

    // MARK: - phashSimple

    public static func phashSimple(at path: String, hashSize: Int = 8) throws -> Hash {
        let img = try decodeFile(at: path)
        return try RosettaSquintHash.phashSimple(img, hashSize: hashSize)
    }

    public static func phashSimple(bytes: [UInt8], hashSize: Int = 8) throws -> Hash {
        let img = try decodeBytes(bytes)
        return try RosettaSquintHash.phashSimple(img, hashSize: hashSize)
    }

    // MARK: - averageHash

    public static func averageHash(at path: String, hashSize: Int = 8) throws -> Hash {
        let img = try decodeFile(at: path)
        return try RosettaSquintHash.averageHash(img, hashSize: hashSize)
    }

    public static func averageHash(bytes: [UInt8], hashSize: Int = 8) throws -> Hash {
        let img = try decodeBytes(bytes)
        return try RosettaSquintHash.averageHash(img, hashSize: hashSize)
    }

    // MARK: - dhash

    public static func dhash(at path: String, hashSize: Int = 8) throws -> Hash {
        let img = try decodeFile(at: path)
        return try RosettaSquintHash.dhash(img, hashSize: hashSize)
    }

    public static func dhash(bytes: [UInt8], hashSize: Int = 8) throws -> Hash {
        let img = try decodeBytes(bytes)
        return try RosettaSquintHash.dhash(img, hashSize: hashSize)
    }

    // MARK: - dhashVertical

    public static func dhashVertical(at path: String, hashSize: Int = 8) throws -> Hash {
        let img = try decodeFile(at: path)
        return try RosettaSquintHash.dhashVertical(img, hashSize: hashSize)
    }

    public static func dhashVertical(bytes: [UInt8], hashSize: Int = 8) throws -> Hash {
        let img = try decodeBytes(bytes)
        return try RosettaSquintHash.dhashVertical(img, hashSize: hashSize)
    }

    // MARK: - whashHaar

    public static func whashHaar(at path: String, hashSize: Int = 8) throws -> Hash {
        let img = try decodeFile(at: path)
        return try RosettaSquintHash.whashHaar(img, hashSize: hashSize)
    }

    public static func whashHaar(bytes: [UInt8], hashSize: Int = 8) throws -> Hash {
        let img = try decodeBytes(bytes)
        return try RosettaSquintHash.whashHaar(img, hashSize: hashSize)
    }

    // MARK: - whashDb4

    public static func whashDb4(at path: String, hashSize: Int = 8) throws -> Hash {
        let img = try decodeFile(at: path)
        return try RosettaSquintHash.whashDb4(img, hashSize: hashSize)
    }

    public static func whashDb4(bytes: [UInt8], hashSize: Int = 8) throws -> Hash {
        let img = try decodeBytes(bytes)
        return try RosettaSquintHash.whashDb4(img, hashSize: hashSize)
    }

    // MARK: - whashDb4Robust

    public static func whashDb4Robust(at path: String, hashSize: Int = 8) throws -> Hash {
        let img = try decodeFile(at: path)
        return try RosettaSquintHash.whashDb4Robust(img, hashSize: hashSize)
    }

    public static func whashDb4Robust(bytes: [UInt8], hashSize: Int = 8) throws -> Hash {
        let img = try decodeBytes(bytes)
        return try RosettaSquintHash.whashDb4Robust(img, hashSize: hashSize)
    }

    // MARK: - colorhash

    public static func colorhash(at path: String, binbits: Int = 3) throws -> Hash {
        let img = try decodeFile(at: path)
        return try RosettaSquintHash.colorhash(img, binbits: binbits)
    }

    public static func colorhash(bytes: [UInt8], binbits: Int = 3) throws -> Hash {
        let img = try decodeBytes(bytes)
        return try RosettaSquintHash.colorhash(img, binbits: binbits)
    }

    // MARK: - cropResistantHash

    public static func cropResistantHash(
        at path: String,
        limitSegments: Int? = nil,
        segmentThreshold: Float = 128.0,
        minSegmentSize: Int = 500,
        segmentationImageSize: Int = 300
    ) throws -> ImageMultiHash {
        let img = try decodeFile(at: path)
        return try RosettaSquintHash.cropResistantHash(
            img,
            limitSegments: limitSegments,
            segmentThreshold: segmentThreshold,
            minSegmentSize: minSegmentSize,
            segmentationImageSize: segmentationImageSize
        )
    }

    public static func cropResistantHash(
        bytes: [UInt8],
        limitSegments: Int? = nil,
        segmentThreshold: Float = 128.0,
        minSegmentSize: Int = 500,
        segmentationImageSize: Int = 300
    ) throws -> ImageMultiHash {
        let img = try decodeBytes(bytes)
        return try RosettaSquintHash.cropResistantHash(
            img,
            limitSegments: limitSegments,
            segmentThreshold: segmentThreshold,
            minSegmentSize: minSegmentSize,
            segmentationImageSize: segmentationImageSize
        )
    }
}
