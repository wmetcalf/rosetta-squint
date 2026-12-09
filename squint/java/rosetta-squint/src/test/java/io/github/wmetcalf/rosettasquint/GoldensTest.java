package io.github.wmetcalf.rosettasquint;

import org.junit.jupiter.api.Test;

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

import static org.junit.jupiter.api.Assertions.assertTrue;

/**
 * Hash-stability goldens (squint/SPEC.md §3): every vector in
 * squint/spec/goldens.json must hash to the Python reference hex, or to this
 * port's frozen value in squint/spec/legacy.json where its released output has
 * always differed (squint/SPEC.md §1: a released hash never changes).
 */
class GoldensTest {

    private static final Path ROOT = Paths.get("..", "..", "..").toAbsolutePath().normalize();

    // goldens.json is generated with a fixed layout (regenerate.py), so a
    // pattern per vector avoids pulling a JSON library into the test scope.
    private static final Pattern VECTOR = Pattern.compile(
        "\"path\": \"([^\"]+)\",\\s*\"native\": \"([a-z_]+)\",\\s*\"hashes\": \\{\\s*"
        + "\"phash\": \"([0-9a-f]+)\",\\s*\"dhash\": \"([0-9a-f]+)\",\\s*"
        + "\"average_hash\": \"([0-9a-f]+)\",\\s*\"colorhash\": \"([0-9a-f]+)\"");

    // legacy.json is also generated with a fixed layout: one line per path
    // inside each port's block, values in phash/dhash/average_hash/colorhash
    // order. "error" means this port refuses the input.
    private static final Pattern LEGACY_ENTRY = Pattern.compile(
        "\"([^\"]+)\": \\{\"phash\": \"([0-9a-z]+)\", \"dhash\": \"([0-9a-z]+)\", "
        + "\"average_hash\": \"([0-9a-z]+)\", \"colorhash\": \"([0-9a-z]+)\"\\}");

    static Map<String, String[]> legacyFor(String port) throws Exception {
        String json = new String(Files.readAllBytes(ROOT.resolve("squint/spec/legacy.json")),
            StandardCharsets.UTF_8);
        Map<String, String[]> out = new HashMap<>();
        int start = json.indexOf("\n    \"" + port + "\": {");
        if (start < 0) {
            return out;
        }
        int end = json.indexOf("\n    }", start);
        Matcher m = LEGACY_ENTRY.matcher(json.substring(start, end));
        while (m.find()) {
            out.put(m.group(1), new String[] {m.group(2), m.group(3), m.group(4), m.group(5)});
        }
        return out;
    }

    @FunctionalInterface
    interface Hasher {
        String hash(byte[] bytes) throws Exception;
    }

    @Test
    void everyVectorMatchesThePythonReference() throws Exception {
        String json = new String(Files.readAllBytes(ROOT.resolve("squint/spec/goldens.json")),
            StandardCharsets.UTF_8);
        String[] names = {"phash", "dhash", "average_hash", "colorhash"};
        Hasher[] hashers = {
            b -> Squint.phashBytes(b, 8).toString(),
            b -> Squint.dhashBytes(b, 8).toString(),
            b -> Squint.averageHashBytes(b, 8).toString(),
            b -> Squint.colorhashBytes(b, 4).toString(),
        };
        Map<String, String[]> legacy = legacyFor("java");
        Matcher m = VECTOR.matcher(json);
        int count = 0;
        List<String> failures = new ArrayList<>();
        while (m.find()) {
            count++;
            String rel = m.group(1);
            boolean mayError = m.group(2).equals("exact_or_error");
            byte[] bytes = Files.readAllBytes(ROOT.resolve(rel));
            String[] frozen = legacy.get(rel);
            for (int i = 0; i < hashers.length; i++) {
                String want = frozen != null ? frozen[i] : m.group(3 + i);
                String got;
                try {
                    got = hashers[i].hash(bytes);
                } catch (Exception e) {
                    if (!mayError && !want.equals("error")) {
                        failures.add(rel + " " + names[i] + ": " + e);
                    }
                    continue;
                }
                if (!got.equals(want)) {
                    failures.add(rel + " " + names[i] + ": got " + got + " want " + want);
                }
            }
        }
        assertTrue(count >= 150, "expected the full vector set, got " + count);
        assertTrue(failures.isEmpty(), failures.size() + " divergences:\n" + String.join("\n", failures));
    }
}
