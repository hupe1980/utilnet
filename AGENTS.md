# AGENTS.md

A network model for utilities in any sector. One crate, no required dependency.

| Path | What |
|---|---|
| `src/lib.rs` | elements, roles, shapes, connections, placement, errors |
| `src/connect.rs` | inferring connections at line ends; `Reach`, `Basis`, `Evidence` |
| `src/trace.rs` | sources, paths, consumers behind |
| `src/check.rs` | questions and the checks |
| `src/geom.rs` | distances and the grid |
| `tests/network.rs` | invented networks, one per behaviour |
| `examples/street.rs` | a large invented network, timed |

`just ci` runs everything CI runs.

## Rules

1. **One model for every sector.** A sector is a set of rules on it, not a second model. Nothing sector-specific in
   the core.
2. **Every connection says how it is known.** Recorded beats inferred; an inference carries its evidence.
3. **No guesses.** Several candidates or none is a question with a stable id.
4. **Connection and place stay apart.**
5. **No I/O**, builds for `wasm32-unknown-unknown`.
6. **Never commit real network data.** Tests use invented networks.
