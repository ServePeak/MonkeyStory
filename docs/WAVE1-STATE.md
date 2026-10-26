# Wave 1 — parallel slices in flight

| Agent | Owns | Status |
| --- | --- | --- |
| TwinLoader | twin/src/loader.c + loader.h — gamedata container walker | spawned |
| TwinVM | twin/src/vm.c + vm.h — GML bytecode interpreter | spawned |
| OracleWine | tools/d3d8_hook/ — D3D8 Present capture | spawned |
| OracleCI | tools/check_ledger.py — ledger enforcement gate | spawned |

Integration owner: main session (me). All four write ONLY their own files;
contracts.h is the shared interface and is read-only to them.

## Acceptance for the wave to close

1. `make -C twin` green with the four new modules linked in.
2. `cargo test --workspace` green (248+).
3. `twin_test` on the real exe: section counts match the notes' table.
