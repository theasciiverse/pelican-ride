<p align="center"><a href="https://asciiverse.sh"><img src="https://asciiverse.sh/img/logo.png" alt="Asciiverse: where text comes alive" width="396"></a></p>

> Part of [Asciiverse](https://asciiverse.sh), a free collection of over 400 terminal games and programs, old and new, installed and launched by one small client, [av](https://asciiverse.sh/get-av.html). To run this one: `av install pelican-ride`

# pelican.ride

**An ASCII machine.** Every visible pixel on the page is a printable 7-bit ASCII glyph rendered inside a single `<pre>` element -- zero `<canvas>`, zero `<svg>`, zero WebGL, zero images, zero external fonts, and zero network requests.

A pelican riding a bicycle along a winding sunset road, built from 3D signed-distance fields (SDFs), raymarched once per text cell in vanilla JavaScript, shaded with material-specific glyph ramps, outlined with slope-matched silhouette glyphs, and composited with depth-tested 3D projected wireframe parts and an analytic world.

---

## Run

- **Live (GitHub Pages):** https://chetaslua.github.io/pelican-ride/
- **Local / Offline:** Open [`index.html`](./index.html) directly in any modern browser (`file://` or any static HTTP server). Zero build step, zero dependencies, zero external requests.

---

## Controls

| Input | Action |
| --- | --- |
| **Drag** | Orbit camera (auto-returns after idle) |
| **Scroll** / **`ArrowUp`** / **`ArrowDown`** | Adjust pedaling cadence (`12`--`120` rpm) |
| **`Shift` + Scroll** | Zoom camera |
| **`Space`** | Hop / wheelie |
| **`w`** | Wave near wing at viewer |
| **`s`** / **Click pelican** | Squawk (with feather burst) |
| **`b`** / **Click bell / handlebars** | Ring bicycle bell |
| **`f`** / **Click basket or sky** | Toss a fish to catch and gulp |
| **`r`** | Replay the boot/reveal animation |

---

## Architecture

Everything lives in a single self-contained [`index.html`](./index.html) (`48,565` bytes, `821` lines):

- **3D SDF Rig & Raymarching:** Ellipsoids (`sEll`), tapered capsules (`sCone`), spheres (`sSph`), tori (`sTorZ`), boxes (`sBox`), and smooth unions (`smin`) define the bicycle frame, wheels, saddle, cranks, pedals, basket, fish, water bottle, headlamp, taillight, and articulated pelican (torso, tail, wings, neck, hinged bill, throat pouch with secondary motion, eyes with blinking/pupil drift, waving scarf, and IK-solved legs).
- **Glyph Shading & Silhouette Pass:** Per-cell surface normals via tetrahedral finite differences, key + sunset rim lighting, soft cast ground shadows (half-res cached), material-specific ASCII texture ramps, and a post-pass that outlines depth discontinuities using slope glyphs (`|`, `-`, `_`, `/`, `\`).
- **3D Depth-Tested Overlays:** Projected ASCII line segments (`line3` / `rigLine`) for rims, 16 spokes per wheel, valve stems, animated chain links, curved brake cable, headlamp beams, scarf fringe, roadside fences, street lamps, signs, bushes, fireflies, a circling butterfly, seagull fly-past, and particles.
- **Analytic World:** Winding road (`zc(X)`), asphalt/gravel/grass procedural value noise & FBM clouds, layered mountain silhouettes, setting sun with rotating rays, twinkling stars, and street-lamp / headlamp light pools.
- **Palette System:** 53 materials x 6 luminance shades = 318 generated CSS color classes applied via `<i>` spans inside `<pre id="scr">`.

---

## Pure-Code & Pure-ASCII Audit

- **Source bytes:** `48,565` bytes, `0` non-ASCII bytes (`> 0x7F`), `0` unexpected control bytes.
- **External assets & network calls:** `0` external URLs, `0` `data:`/`blob:` URIs, `0` `fetch`/`XHR`/`WebSocket` calls, `0` external fonts/stylesheets/scripts.
- **Graphics/media elements:** `0` `<canvas>`, `<svg>`, `<img>`, `<video>`, `<audio>`, or `<iframe>` elements.
- **Runtime verification:** Verified in headless Chrome and across 450 simulated animation frames (`22.5s` across all interactive actions) with `0` non-ASCII glyphs emitted, `NONASCII === 0`, and only `<i>` elements inside `<pre id="scr">`.
- **Built-in browser check:** Open DevTools Console on the live page and run `asciiAudit()` to verify `nonAsciiGlyphs: 0`, `guardHits: 0`, `extraElements: []`, and `mediaElements: 0` live.

---

## License

[MIT](./LICENSE)
