# Changes from upstream

This is the Asciiverse packaging of Chetas Lua's pelican.ride
(github.com/chetaslua/pelican-ride, the `upstream` remote), a pelican on a
bicycle raymarched in ASCII inside a browser `<pre>`. Its history is kept
whole, up to upstream's commit `d3e892c` (2026-11-20); everything after it
is ours, on branch `asciiverse`. MIT License (`LICENSE`), like the
original.

## The terminal port (`src/main.rs`)

`index.html` stays as it is; the catalog ships `pelican-ride`, the same
program ported to one Rust file (crossterm), so it runs in a terminal on
Linux, macOS and Windows. Functions keep the page's names (`map`,
`shadeRig`, `shadeBG`, `softShadow`, `drawOverlays`, `roadside`,
`hudText`, `compose`, ...) and follow it line for line: every SDF shape
and material, the six-shade palette of 53 materials, the glyph ramps,
lighting, silhouette pass, shadows, road, verge, lamps, signs, bushes,
fireflies, butterfly, seagull, sunset birds, particles, the boot text and
reveal, the five camera shots and every timing. The page's arithmetic is
kept in doubles, its `hash` with the same 32-bit integer steps, so the
world is laid out the same.

Changed for the terminal:

- Cells are taken as half as wide as they are tall (the page measured its
  font), for the aspect, line slopes and projection.
- Colour is 24-bit where the terminal says so (`COLORTERM`, Windows
  Terminal), otherwise the nearest of the 256 colours. Black background.
- Mouse: drag orbits, the wheel sets cadence and Shift+wheel zooms, a click
  squawks, rings or tosses a fish by what is under it, and the pelican
  looks at the pointer, as on the page.
- Keys added so it plays fully from a keyboard or a pad: Left and Right
  orbit, Page Up and Page Down tilt, `+` and `-` zoom; `q`, Esc and Ctrl+C
  quit. The help line at the bottom is shortened to fit 100 columns.
- The bell's second ding, a `setTimeout` on the page, is timed in the
  update loop.
- One grass glyph index is clamped to the table (the page reads past it
  only when a hash returns exactly 1.0).
- It runs on the alternate screen at up to 30 frames a second, redraws
  only cells that change, follows a resize, and puts the terminal back on
  SIGTERM, SIGHUP, Ctrl+C or a panic. When its terminal is closed under
  it, crossterm's input poll can spin without returning; a signal thread
  then ends the process after 300 ms, so it never lingers as an orphan
  using a whole core (seen 2026-12-07: copies left by closed tmux panes
  ran for hours and ignored SIGTERM).
- `--bench [WxH]` renders 300 frames off screen and prints the speed;
  `RUST_LOG=debug pelican-ride 2>pelican-ride.log` writes a session log
  (every input event, actions, a state snapshot twice a second).
- `.github/workflows/release.yml` and `asciiverse/` (preview script and
  cast) are ours.
