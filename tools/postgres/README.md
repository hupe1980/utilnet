# PostgreSQL store check

Run `just postgres` from the repository root with Rust, Docker and OpenSSL.
The script starts PostgreSQL 17 on a random loopback port with a fresh password
and removes the container on exit. It ignores local database URLs.

The standalone Cargo workspace exercises the public async conformance cases
against an independent journal. Additional checks use separate connections
for competing writes, rollback and reads after reconnect. The journal replays
history for each operation, which suits small fixtures. Production adapters
should run the same cases against their own persistence and revision logic.
