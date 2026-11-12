# 0028: Leptos type erasure for the interface

## Context

The interface's WASM grew from 1.05 MB to 2.47 MB (973 KB gzipped) between Phases 3 and 6. A profile of a release build that keeps function names showed that about 70% of the code is view code: our components plus what Leptos generates for them (`tachys`, `reactive_graph`, `leptos`). Each `view!` has its own deeply nested type, so the rendering code is monomorphised once per shape. Optimisation is the project's first priority.

## Decision

Build the interface with `--cfg erase_components`, set for the `wasm32-unknown-unknown` target in `.cargo/config.toml`. Every Leptos component then returns a type-erased `AnyView`, so the code behind each component is generated once instead of for its whole nested type.

Measured on the same commit, after `wasm-opt -Oz`:

| | Before | After |
|---|---:|---:|
| WASM | 2,470,730 bytes | 1,861,619 bytes (−24.7%) |
| Gzipped | 973,031 bytes | 709,620 bytes (−27.1%) |

No source change was needed.

## Alternatives

- **`.into_any()` by hand at chosen boundaries:** finer control, but it touches many files and only gets part of the same gain.
- **Splitting screens into smaller components without erasure:** each component would still carry its full type.
- **Accepting the size:** the WASM ships inside the installer and loads from disk, but it costs installer size and start-up parse time.

## Consequences

- Rendering goes through dynamic dispatch at component boundaries. That cost is negligible next to the DOM work, and it also speeds up compilation.
- The flag lives in `.cargo/config.toml`, so `trunk serve`, `trunk build`, CI and the release all use it. A `RUSTFLAGS` environment variable would override it; CI sets none.
- The Markdown renderer (about 61 KB of code plus an entity table) and IPC deserialization are the next candidates.
