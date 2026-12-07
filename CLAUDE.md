# pelican.ride (Asciiverse packaging)

Chetas Lua's pelican on a bicycle, raymarched in ASCII (one HTML page,
MIT, 2026-11-20), packaged for the Asciiverse catalog (kind `art`, id
`pelican-ride`) as a Rust terminal port, `src/main.rs`, binary
`pelican-ride`. Upstream history kept to `d3e892c`; ours on branch
`asciiverse`. Changes in `PATCHES.md`.

- Remotes: `upstream` is github.com/chetaslua/pelican-ride; `origin` is
  github.com/theasciiverse/pelican-ride.
- The port follows `index.html` function for function under the same
  names; when upstream changes the page, port the change and note it in
  `PATCHES.md`.
- Release: tag `v<date of upstream's last commit>-av.<n>` (first
  `v2026.11.20-av.1`); the workflow builds static musl Linux, macOS and
  Windows.
- av starts it as `pelican-ride`; q, Esc and Ctrl+C quit.
- Speed: `pelican-ride --bench 200x60` (single thread; 2.4 ms a frame at
  100x30, 9 ms at 200x60 on beast).
- Preview: `asciiverse/record-preview.sh target/release/pelican-ride
  asciiverse/pelican-ride.cast` (needs tmux, asciinema 3 and uv).
- Session log: `RUST_LOG=debug pelican-ride 2>pelican-ride.log`.
