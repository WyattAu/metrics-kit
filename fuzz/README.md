# Fuzz targets and corpus policy

Targets: `fuzz_registry` (registration/render invariants under adversarial
names, labels and concurrent registration) and `fuzz_render_numbers` (NaN,
infinities, subnormals, bad bucket bounds).

Input format: length-prefixed records (u16 LE length + payload); see
`split_records` in each target.

## Corpus layout

- `fuzz/seeds/<target>/` — **committed** seed corpus (reviewable, stable).
- `fuzz/corpus/<target>/` — local mutable corpus, gitignored; libFuzzer grows it.

## Run

```sh
cargo +nightly fuzz run fuzz_registry fuzz/seeds/fuzz_registry
cargo +nightly fuzz cmin fuzz_registry fuzz/seeds/fuzz_registry fuzz/corpus/fuzz_registry
cargo +nightly fuzz tmin fuzz_registry <crash-file>
```

## Policy

1. Every crash is minimized (`tmin`) and added to `seeds/` with the regression.
2. Seeds come from unit-test inputs and real failures, not invented bytes.
3. Before adding a grown corpus back to `seeds/`, minimize it (`cmin`).
4. A target with no seed corpus is a target that finds nothing twice.
