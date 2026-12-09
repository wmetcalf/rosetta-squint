/**
 * Hash-stability goldens (squint/SPEC.md §3): every vector in
 * squint/spec/goldens.json must hash to the Python reference hex, or to this
 * port's frozen value in squint/spec/legacy.json where its released output has
 * always differed (squint/SPEC.md §1), through both the Node and the browser
 * entry.
 */
import { describe, expect, it } from "vitest";
import { readFile } from "node:fs/promises";
import * as browserEntry from "../src/browser.js";
import * as mainEntry from "../src/index.js";

const ROOT = new URL("../../../../", import.meta.url);

interface Vector {
  path: string;
  native: "exact" | "exact_or_error";
  hashes: Record<string, string>;
}

const ENTRIES = { main: mainEntry, browser: browserEntry } as const;

describe("squint goldens", () => {
  for (const [entryName, entry] of Object.entries(ENTRIES)) {
    it(`${entryName} entry matches the Python reference for every vector`, async () => {
      const goldens = JSON.parse(
        await readFile(new URL("squint/spec/goldens.json", ROOT), "utf8"),
      ) as { vectors: Vector[] };
      const legacy = (
        JSON.parse(await readFile(new URL("squint/spec/legacy.json", ROOT), "utf8")) as {
          ports: Record<string, Record<string, Record<string, string>>>;
        }
      ).ports.js ?? {};
      expect(goldens.vectors.length).toBeGreaterThanOrEqual(150);
      const hashers: Array<[string, (b: Uint8Array) => Promise<{ toString(): string }>]> = [
        ["phash", (b) => entry.phashBytes(b, 8)],
        ["dhash", (b) => entry.dhashBytes(b, 8)],
        ["average_hash", (b) => entry.averageHashBytes(b, 8)],
        ["colorhash", (b) => entry.colorhashBytes(b, 4)],
      ];
      const failures: string[] = [];
      for (const v of goldens.vectors) {
        const bytes = new Uint8Array(await readFile(new URL(v.path, ROOT)));
        for (const [name, fn] of hashers) {
          const want = legacy[v.path]?.[name] ?? v.hashes[name];
          let got: string;
          try {
            got = (await fn(bytes)).toString();
          } catch (err) {
            if (v.native !== "exact_or_error" && want !== "error") failures.push(`${v.path} ${name}: ${String(err)}`);
            continue;
          }
          if (got !== want) failures.push(`${v.path} ${name}: got ${got} want ${want}`);
        }
      }
      expect(failures, failures.join("\n")).toEqual([]);
    }, 300_000);
  }
});
