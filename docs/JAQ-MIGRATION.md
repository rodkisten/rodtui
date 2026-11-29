# jaq v3 migration

Use jaq-core 3.1.2, jaq-std 3.0.4 and jaq-json 2.0.3. Compile with core, standard and JSON definitions and functions; execute with the lookup table context. Bridge through JSON bytes instead of the removed serde_json feature. Refresh and commit Cargo.lock using Cargo; validate normal query behavior before release.

Local update: `git stash push -u -m 'rodtui pre-update' && git pull --ff-only`.
