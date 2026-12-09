import Foundation
import XCTest
import RosettaSquint

/// Hash-stability goldens (squint/SPEC.md §3): every vector in
/// squint/spec/goldens.json must hash to the Python reference hex, or to this
/// port's frozen value in squint/spec/legacy.json where its released output
/// has always differed (squint/SPEC.md §1: a released hash never changes).
final class GoldensTests: XCTestCase {
    private struct Goldens: Decodable {
        struct Vector: Decodable {
            let path: String
            let native: String
            let hashes: [String: String]
        }
        let vectors: [Vector]
    }

    private struct Legacy: Decodable {
        let ports: [String: [String: [String: String]]]
    }

    func testEveryVectorMatchesThePythonReference() throws {
        let root = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent()  // RosettaSquintTests
            .deletingLastPathComponent()  // Tests
            .deletingLastPathComponent()  // RosettaSquint
            .deletingLastPathComponent()  // swift
            .deletingLastPathComponent()  // squint
            .deletingLastPathComponent()  // repo root
        let data = try Data(contentsOf: root.appendingPathComponent("squint/spec/goldens.json"))
        let goldens = try JSONDecoder().decode(Goldens.self, from: data)
        XCTAssertGreaterThanOrEqual(goldens.vectors.count, 150)
        let legacyData = try Data(contentsOf: root.appendingPathComponent("squint/spec/legacy.json"))
        let legacy = try JSONDecoder().decode(Legacy.self, from: legacyData).ports["swift"] ?? [:]

        let hashers: [(String, ([UInt8]) throws -> String)] = [
            ("phash", { try RosettaSquint.phash(bytes: $0, hashSize: 8).hex }),
            ("dhash", { try RosettaSquint.dhash(bytes: $0, hashSize: 8).hex }),
            ("average_hash", { try RosettaSquint.averageHash(bytes: $0, hashSize: 8).hex }),
            ("colorhash", { try RosettaSquint.colorhash(bytes: $0, binbits: 4).hex }),
        ]
        var failures: [String] = []
        for v in goldens.vectors {
            let bytes = Array(try Data(contentsOf: root.appendingPathComponent(v.path)))
            for (name, fn) in hashers {
                let want = legacy[v.path]?[name] ?? v.hashes[name]
                let got: String
                do {
                    got = try fn(bytes)
                } catch {
                    if v.native != "exact_or_error" && want != "error" { failures.append("\(v.path) \(name): \(error)") }
                    continue
                }
                if got != want {
                    failures.append("\(v.path) \(name): got \(got) want \(want ?? "-")")
                }
            }
        }
        XCTAssertTrue(failures.isEmpty, "\(failures.count) divergences:\n" + failures.joined(separator: "\n"))
    }
}
