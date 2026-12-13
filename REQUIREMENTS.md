# Requirements: metrics-kit

## IO lane

Declared per the io-lanes contract (2026-12-13). Lanes: `native-only`,
`io_uring`, `both` (IO behind a trait), `wasm` (pure logic, stdio, clock, fs).

| Crate | Lane | Reason |
|-------|------|--------|
| metrics-kit | wasm | Zero-dependency metric core (counters, gauges, histograms); the optional `axum` feature is a native-only HTTP adapter. |
