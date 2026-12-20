# Lilyco Fingerprint
Goal: rank a saved numerical reply locally without sending user text or secrets to any model API.
Design: Rust core validates one sample; MIT lmfpd 0.4.0 loads a pinned local bank. No live calls. Ranking is not identity proof. When insufficient is true, do not interpret rank as a reliable classification. Upstream challenges may use different languages. Reset discards the prior reply.
Run from repository root:
    sh prepare.sh
    cargo test --workspace
    cargo run --bin server
    cargo run --bin fingerprint -- --input reply.txt --expected 300 --json
Use the actual count from the prompt instead of 300. Preparation needs npm, zstd and sha256sum. If the data files are missing or damaged, run preparation again.

## Web
Keep a built lilyco-ui checkout beside this repository (web/dist-lib required). Start the Rust server first. In a second terminal:
    cd web
    bun install --frozen-lockfile
    bun x vite build
    bun x vite preview
Loopback-only development; use same-origin /api proxy, no cross-origin access. Settings: settings.toml; UI strings: web/labels.toml. Restart both processes after port changes. Regenerate contract with bun x openapi-typescript http://127.0.0.1:PORT/openapi.json -o api.ts from web/. No persistent history. Verified locally on Linux, not packaged for release.
