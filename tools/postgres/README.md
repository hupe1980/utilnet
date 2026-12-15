# PostgreSQL store check

Run `just postgres` from the repository root with Rust, Docker and OpenSSL.
The script starts PostgreSQL 17 on a random loopback port with a fresh password
and removes the container on exit. It ignores local database URLs.

The probe runs the async store suite against a fresh journal and checks
competing writes, rollback and visibility after reconnect. It replays the
full history for each operation. Use small fixtures.

For `named-ends`, keep the lexically first field per (line, end, target).
Include withdrawn peers in conflict checks and replay hidden candidates.

The `record-export` case starts with `Network::record_edits()` on a fresh
journal. It checks reversed joint orientation, hidden candidates and repeated
clears. Deduplicate groups for conflict discovery while applying every edit
in the original order.
