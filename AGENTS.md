# AGENTS.md

A network model for utilities in any sector. One crate, no required dependency.

| Path | What |
|---|---|
| `src/lib.rs` | elements, roles, shapes, connections, placement, errors |
| `src/connect.rs` | inference from the drawing (line ends, sites, points on lines), cached per state; `Reach`, `Basis`, `Evidence` |
| `src/index.rs` | what tracing, checks and feeders read: ranks, parts, groups, lines cut at the points on them, dominator trees; built once per state |
| `src/trace.rs` | sources, paths, consumers behind |
| `src/check.rs` | questions and the checks, worked out once per state |
| `src/answer.rs` | answers: accept, separate, set open |
| `src/feeder.rs` | feeders between sources and open points |
| `src/survey.rs` | the survey of line ends: nearest per kind, to set reach from |
| `src/geom.rs` | distances and the grid |
| `tests/` | invented networks: one per behaviour (`network`, `feeders`, `answers`), every change seen at once (`state`), any order (`order`), hostile input (`hostile`), the survey (`survey`); generated networks against plain searches (`generated`, with `drawn/`) |
| `examples/` | `check` (a small street, its questions and feeders), `street` (a large network, timed) |
| `site/` | the guide (Zola); its Rust blocks and the README's run as doctests |

`just ci` runs everything CI runs; `just soak` runs generated networks longer; `just site` serves the guide.

## Rules

1. **One model for every sector.** A sector is a set of rules on it, not a second model. Nothing sector-specific in
   the core.
2. **Every connection says how it is known.** Recorded beats inferred; an inference carries its evidence.
3. **No guesses.** Several candidates or none is a question with a stable id.
4. **Connection and place stay apart.**
5. **Same answer in any order.** Every list and id is ordered by element id, never by insertion or hash order.
6. **No I/O**, builds for `wasm32-unknown-unknown`.
7. **Never commit real network data.** Tests use invented networks.
