package squint_test

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"testing"

	"github.com/wmetcalf/rosetta-squint/squint/go/squint"
)

// TestGoldens asserts every vector in squint/spec/goldens.json hashes to the
// Python reference hex, or to this port's frozen value in
// squint/spec/legacy.json where its released output has always differed
// (squint/SPEC.md §1: a released hash never changes).
func TestGoldens(t *testing.T) {
	_, file, _, _ := runtime.Caller(0)
	root := filepath.Join(filepath.Dir(file), "..", "..", "..")
	raw, err := os.ReadFile(filepath.Join(root, "squint", "spec", "goldens.json"))
	if err != nil {
		t.Fatal(err)
	}
	var goldens struct {
		Vectors []struct {
			Path   string            `json:"path"`
			Native string            `json:"native"`
			Hashes map[string]string `json:"hashes"`
		} `json:"vectors"`
	}
	if err := json.Unmarshal(raw, &goldens); err != nil {
		t.Fatal(err)
	}
	rawLegacy, err := os.ReadFile(filepath.Join(root, "squint", "spec", "legacy.json"))
	if err != nil {
		t.Fatal(err)
	}
	var legacy struct {
		Ports map[string]map[string]map[string]string `json:"ports"`
	}
	if err := json.Unmarshal(rawLegacy, &legacy); err != nil {
		t.Fatal(err)
	}
	if len(goldens.Vectors) < 150 {
		t.Fatalf("expected the full vector set, got %d", len(goldens.Vectors))
	}
	var failures []string
	for _, v := range goldens.Vectors {
		b, err := os.ReadFile(filepath.Join(root, filepath.FromSlash(v.Path)))
		if err != nil {
			t.Fatal(err)
		}
		hashers := []struct {
			name string
			fn   func([]byte, int) (squint.Hash, error)
			size int
		}{
			{"phash", squint.PHashBytes, 8},
			{"dhash", squint.DHashBytes, 8},
			{"average_hash", squint.AverageHashBytes, 8},
			{"colorhash", squint.ColorHashBytes, 4},
		}
		for _, h := range hashers {
			want := v.Hashes[h.name]
			if l, ok := legacy.Ports["go"][v.Path][h.name]; ok {
				want = l
			}
			got, err := h.fn(b, h.size)
			if err != nil {
				if v.Native != "exact_or_error" && want != "error" {
					failures = append(failures, fmt.Sprintf("%s %s: %v", v.Path, h.name, err))
				}
				continue
			}
			if got.String() != want {
				failures = append(failures, fmt.Sprintf("%s %s: got %s want %s", v.Path, h.name, got, want))
			}
		}
	}
	if len(failures) > 0 {
		t.Fatalf("%d divergences:\n%s", len(failures), strings.Join(failures, "\n"))
	}
}
