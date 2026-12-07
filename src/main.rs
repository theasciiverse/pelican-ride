//! pelican.ride: a pelican on a bicycle, raymarched once per terminal cell.
//!
//! A port of Chetas Lua's pelican.ride (index.html in this repository, MIT)
//! from a browser <pre> to the terminal. The pelican and its bicycle are
//! signed-distance shapes, marched once per text cell, shaded with glyph
//! ramps, outlined with slope glyphs and coloured per material; spokes,
//! chain and cables are projected line glyphs with a depth test, and the
//! world (road, grass, mountains, sun, clouds, birds) is analytic. Functions
//! keep the names of the original, so the two read side by side.

use std::io::{self, BufWriter, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind},
    queue,
    style::{Color, Print, SetBackgroundColor, SetForegroundColor},
    terminal,
};

const TAU: f64 = std::f64::consts::TAU;
const PI: f64 = std::f64::consts::PI;
const FPS: f64 = 30.0;
/// Width over height of one terminal cell (the page measured its font).
const CELL_ASPECT: f64 = 0.5;

fn clamp(v: f64, a: f64, b: f64) -> f64 {
    if v < a {
        a
    } else if v > b {
        b
    } else {
        v
    }
}
fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
fn fract(x: f64) -> f64 {
    x - x.floor()
}
fn smooth01(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}
/// JavaScript's Math.round.
fn jround(x: f64) -> f64 {
    (x + 0.5).floor()
}
/// JavaScript's `x|0`.
fn toi32(v: f64) -> i32 {
    if v.is_finite() {
        (v.trunc() as i64) as i32
    } else {
        0
    }
}
fn hash_i(n: i32) -> f64 {
    let mut n = n as u32;
    n = (n ^ (n >> 16)).wrapping_mul(0x45d9f3b);
    n = (n ^ (n >> 16)).wrapping_mul(0x45d9f3b);
    n ^= n >> 16;
    n as f64 / 4294967295.0
}
fn hash(n: f64) -> f64 {
    hash_i(toi32(n))
}
fn hash2(x: f64, y: f64) -> f64 {
    hash_i(toi32(x).wrapping_mul(73856093) ^ toi32(y).wrapping_mul(19349663))
}
fn vnoise(x: f64, y: f64) -> f64 {
    let (xi, yi) = (x.floor(), y.floor());
    let (xf, yf) = (x - xi, y - yi);
    let u = xf * xf * (3.0 - 2.0 * xf);
    let v = yf * yf * (3.0 - 2.0 * yf);
    let a = hash2(xi, yi);
    let b = hash2(xi + 1.0, yi);
    let c = hash2(xi, yi + 1.0);
    let d = hash2(xi + 1.0, yi + 1.0);
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}
fn fbm(x: f64, y: f64) -> f64 {
    0.55 * vnoise(x, y) + 0.3 * vnoise(x * 2.1 + 5.2, y * 2.1 + 1.3) + 0.15 * vnoise(x * 4.3 + 9.1, y * 4.3 + 7.7)
}
fn rnd() -> f64 {
    fastrand::f64()
}
// the road winds: centre line z(X) in world-distance X
fn zc(x: f64) -> f64 {
    1.5 * (x * 0.05).sin() + 0.75 * (x * 0.13 + 1.0).sin()
}
fn zc_d(x: f64) -> f64 {
    0.075 * (x * 0.05).cos() + 0.0975 * (x * 0.13 + 1.0).cos()
}
fn zc_dd(x: f64) -> f64 {
    -0.00375 * (x * 0.05).sin() - 0.012675 * (x * 0.13 + 1.0).sin()
}

// ---------------------------------------------------------------- palette: every material gets 6 shades

const MATS: &[(u8, &str, &str)] = &[
    (1, "#3d4552", "#eef2f7"), (2, "#1a1e26", "#8590a3"), (3, "#8f8a80", "#fffaf0"), (4, "#9a958c", "#fffdf6"),
    (5, "#7a6440", "#f8de9c"), (6, "#7a1c12", "#ff5a3c"), (7, "#7a2e24", "#ffa07c"), (8, "#8a7a30", "#fff6a0"),
    (9, "#040404", "#141414"), (10, "#7a3a10", "#ffa850"), (11, "#6a0c14", "#ff4456"), (12, "#0b4a4a", "#52f2de"),
    (13, "#141418", "#626474"), (14, "#4a5566", "#f4f9ff"), (15, "#3a1e0e", "#c8803f"), (16, "#0e0e10", "#55555e"),
    (17, "#4a2e10", "#ecb86a"), (18, "#1e4a7a", "#c4ecff"), (19, "#8a7a20", "#fffbd0"), (21, "#4f5b6b", "#e2ebf8"),
    (22, "#353944", "#a0a8b8"), (23, "#1f2c42", "#86acdc"), (24, "#4a3a24", "#d2b07e"), (25, "#c0a040", "#fff3a8"),
    (26, "#8a8578", "#fffaf0"), (27, "#4a4010", "#fae47a"), (30, "#353b52", "#eef0ff"), (31, "#b04010", "#ffe58a"),
    (32, "#2a1a40", "#7a5a9a"), (33, "#170e24", "#503468"), (34, "#3a1a40", "#ffa0b8"), (35, "#1c1c22", "#5c5c68"),
    (36, "#6a5a10", "#ffe24c"), (37, "#55555c", "#ececf2"), (38, "#0d2a12", "#72d652"), (39, "#6a1a40", "#ff6cbc"),
    (40, "#6a5a10", "#fff266"), (41, "#5a5a6a", "#ffffff"), (42, "#08080c", "#262834"), (43, "#1a6a7a", "#a6fcff"),
    (44, "#34343a", "#d6d6de"), (45, "#36405a", "#8c98b4"), (46, "#7a4a10", "#ffba4c"), (47, "#8a3a10", "#ffc678"),
    (48, "#3e2212", "#b8743e"), (49, "#7a5a0c", "#ffe45a"), (50, "#7a5a00", "#ffd23a"), (51, "#2a1020", "#c0588a"),
    (52, "#203a20", "#b6f59a"), (53, "#3a2c20", "#d8c0a0"), (54, "#0e3a2a", "#5af0a0"), (55, "#3a2614", "#b48454"),
    (56, "#3a0606", "#ff2a2a"),
];
const NSH: usize = 6;
const NMAT: usize = 57;

fn build_palette() -> Vec<[u8; 3]> {
    let hx = |h: &str| -> [f64; 3] {
        let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap() as f64;
        [p(1), p(3), p(5)]
    };
    // a material the page has no class for keeps the browser's default text colour
    let mut pal = vec![[200u8, 200, 200]; NMAT * NSH];
    for &(m, a, b) in MATS {
        let (a, b) = (hx(a), hx(b));
        for s in 0..NSH {
            let t = (s as f64 / (NSH - 1) as f64).powf(0.85);
            let c = |i: usize| jround(a[i] + (b[i] - a[i]) * t) as u8;
            pal[m as usize * NSH + s] = [c(0), c(1), c(2)];
        }
    }
    pal
}

// ---------------------------------------------------------------- glyph ramps

const RAMP: &[u8] = b" .:-=+*#%@";
const WING: &[u8] = b" .,-~=#%";
const POUCH: &[u8] = b" .:;o0O@";
const SCARF: &[u8] = b" :+*%#&@";
const BILLR: &[u8] = b" .-=+=#%";
fn ramp_ch(r: &[u8], l: f64) -> u8 {
    r[clamp(jround(l * (r.len() - 1) as f64), 0.0, (r.len() - 1) as f64) as usize]
}
fn slope_glyph(a: f64) -> u8 {
    if !(22.5..157.5).contains(&a) {
        b'-'
    } else if a < 67.5 {
        b'/'
    } else if a < 112.5 {
        b'|'
    } else {
        b'\\'
    }
}

// ---------------------------------------------------------------- SDF primitives

fn s_ell(x: f64, y: f64, z: f64, a: f64, b: f64, c: f64) -> f64 {
    let (ia, ib, ic) = (1.0 / a, 1.0 / b, 1.0 / c);
    let (xx, yy, zz) = (x * ia, y * ib, z * ic);
    let k0 = (xx * xx + yy * yy + zz * zz).sqrt();
    let (x2, y2, z2) = (xx * ia, yy * ib, zz * ic);
    let k1 = (x2 * x2 + y2 * y2 + z2 * z2).sqrt();
    if k1 < 1e-9 {
        -a.min(b).min(c)
    } else {
        k0 * (k0 - 1.0) / k1
    }
}
#[allow(clippy::too_many_arguments)]
fn s_cone(px: f64, py: f64, pz: f64, ax: f64, ay: f64, az: f64, bx: f64, by: f64, bz: f64, ra: f64, rb: f64) -> f64 {
    let (pax, pay, paz, bax, bay, baz) = (px - ax, py - ay, pz - az, bx - ax, by - ay, bz - az);
    let h = clamp((pax * bax + pay * bay + paz * baz) / (bax * bax + bay * bay + baz * baz), 0.0, 1.0);
    let (dx, dy, dz) = (pax - bax * h, pay - bay * h, paz - baz * h);
    (dx * dx + dy * dy + dz * dz).sqrt() - (ra + (rb - ra) * h)
}
fn s_sph(x: f64, y: f64, z: f64, r: f64) -> f64 {
    (x * x + y * y + z * z).sqrt() - r
}
fn s_tor_z(x: f64, y: f64, z: f64, rr: f64, r: f64) -> f64 {
    let q = (x * x + y * y).sqrt() - rr;
    (q * q + z * z).sqrt() - r
}
fn s_box(x: f64, y: f64, z: f64, bx: f64, by: f64, bz: f64) -> f64 {
    let (qx, qy, qz) = (x.abs() - bx, y.abs() - by, z.abs() - bz);
    let (ox, oy, oz) = (qx.max(0.0), qy.max(0.0), qz.max(0.0));
    (ox * ox + oy * oy + oz * oz).sqrt() + qx.max(qy.max(qz)).min(0.0)
}
fn smin(a: f64, b: f64, k: f64) -> f64 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

// ---------------------------------------------------------------- rig geometry constants

const RWX: f64 = -1.6;
const FWX: f64 = 1.6;
const WY: f64 = 1.0;
const BBX: f64 = -0.1;
const BBY: f64 = 0.95;
const NKX: f64 = 0.58;
const NKY: f64 = 4.35;
const CRANK: f64 = 0.42;
const GEAR: f64 = 1.6;
const WR: f64 = 1.03;
const RIGPX: f64 = RWX;
const TANF: f64 = 0.43;

fn nrm(v: [f64; 3]) -> [f64; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    [v[0] / l, v[1] / l, v[2] / l]
}

fn ik(hx: f64, hy: f64, px: f64, py: f64, l1: f64, l2: f64) -> (f64, f64) {
    let (dx, dy) = (px - hx, py - hy);
    let d = clamp((dx * dx + dy * dy).sqrt(), 0.2, l1 + l2 - 1e-3);
    let a = dy.atan2(dx);
    let al = clamp((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d), -1.0, 1.0).acos();
    (hx + l1 * (a + al).cos(), hy + l1 * (a + al).sin())
}

// ---------------------------------------------------------------- state

#[derive(Default)]
struct St {
    cadence: f64,
    psi: f64,
    wheel: f64,
    travel: f64,
    dist: f64,
    hop_t: f64,
    bell_t: f64,
    squawk_t: f64,
    gulp_t: f64,
    clack_t: f64,
    blink_at: f64,
    blink_t: f64,
    yaw: f64,
    pitch: f64,
    open: f64,
    last_move: f64,
    mx: i32,
    my: i32,
    fish_eaten: u32,
    pup_t: f64,
    glance_t: f64,
}

struct Part {
    kind: u8,
    x: f64,
    y: f64,
    z: f64,
    vx: f64,
    vy: f64,
    vz: f64,
    age: f64,
    life: f64,
    len: f64,
    ph: f64,
}
struct Pop {
    txt: &'static str,
    x: f64,
    y: f64,
    z: f64,
    age: f64,
    life: f64,
    mat: u8,
}
struct Fish {
    x0: f64,
    y0: f64,
    z0: f64,
    u: f64,
    dur: f64,
    x: f64,
    y: f64,
    z: f64,
}
struct Gull {
    t0: f64,
    z: f64,
    y: f64,
    x: f64,
    yy: f64,
    cawed: bool,
}
#[derive(Default)]
struct Fly {
    x: f64,
    y: f64,
    z: f64,
    land: f64,
    next_land: f64,
    on: bool,
}
struct Bug {
    x: f64,
    y: f64,
    z: f64,
    ph: f64,
    sp: f64,
}
struct Bird {
    az: f64,
    e: f64,
    sp: f64,
    ph: f64,
}
struct Down {
    c: i32,
    r: i32,
    yaw: f64,
    pitch: f64,
    moved: bool,
}

const SIGNS: [&str; 6] =
    ["[ FISH  2 km ]", "[ PELICAN XING ]", "[ NO SQUAWKING ]", "[ SPEED LIMIT 30 ]", "[ BEACH  -> ]", "[ YIELD TO BIRDS ]"];
const GL: &[u8] = b"#$%?!*+=/\\|01{}[]~^";
const HELP: &str = " space hop  w wave  s squawk  f fish  b bell  up/down pedal  drag orbit  r replay  q quit ";

type V3 = [f64; 3];

struct World {
    cols: usize,
    rows: usize,
    asp: f64,
    dep: Vec<f64>,
    isr: Vec<bool>,
    fch: Vec<u8>,
    fm: Vec<u8>,
    fl: Vec<f64>,
    snx: Vec<f64>,
    sny: Vec<f64>,
    pk: Vec<u8>,
    rev: Vec<f64>,
    shc: Vec<f64>,

    // per-frame pose
    bob: f64,
    hop: f64,
    rc: f64,
    rs: f64,
    p1x: f64,
    p1y: f64,
    p2x: f64,
    p2y: f64,
    k1x: f64,
    k1y: f64,
    k2x: f64,
    k2y: f64,
    ryc: f64,
    rys: f64,
    rlc: f64,
    rls: f64,
    wex: f64,
    wey: f64,
    wez: f64,
    wgx: f64,
    wgy: f64,
    wgz: f64,
    wtx: f64,
    wty: f64,
    tailf: f64,
    rearon: bool,
    hyc: f64,
    hys: f64,
    hpc: f64,
    hps: f64,
    boc: f64,
    bos: f64,
    puff: f64,
    sag: f64,
    crest: f64,
    fwag: f64,
    bellw: f64,
    pupx: f64,
    pupy: f64,
    blink: bool,
    sc: [V3; 7],

    // camera
    ro: V3,
    fwd: V3,
    rgt: V3,
    upv: V3,
    tgt: V3,
    cam_zoom: f64,
    user_yaw: f64,
    user_pitch: f64,
    last_drag: f64,

    lk: V3,
    sun: V3,
    lsh: V3,

    st: St,
    t: f64,
    form0: f64,
    parts: Vec<Part>,
    pops: Vec<Pop>,
    fish: Option<Fish>,
    wave_t: f64,
    wave: f64,
    roadoff0: f64,
    lean: f64,
    head: f64,
    gull: Option<Gull>,
    gull_next: f64,
    fly: Fly,
    bugs: Vec<Bug>,
    birds: Vec<Bird>,
    bell2: f64,
    down: Option<Down>,
    hud: Vec<(i32, i32, String, u8, f64)>,
}

impl World {
    fn new(cols: usize, rows: usize) -> World {
        let mut w = World {
            cols: 0,
            rows: 0,
            asp: 1.0,
            dep: vec![],
            isr: vec![],
            fch: vec![],
            fm: vec![],
            fl: vec![],
            snx: vec![],
            sny: vec![],
            pk: vec![],
            rev: vec![],
            shc: vec![],
            bob: 0.0,
            hop: 0.0,
            rc: 1.0,
            rs: 0.0,
            p1x: 0.0,
            p1y: 0.0,
            p2x: 0.0,
            p2y: 0.0,
            k1x: 0.0,
            k1y: 0.0,
            k2x: 0.0,
            k2y: 0.0,
            ryc: 1.0,
            rys: 0.0,
            rlc: 1.0,
            rls: 0.0,
            wex: 0.6,
            wey: 3.1,
            wez: 0.56,
            wgx: 0.9,
            wgy: 2.9,
            wgz: 0.5,
            wtx: 0.09,
            wty: -0.09,
            tailf: 0.0,
            rearon: false,
            hyc: 1.0,
            hys: 0.0,
            hpc: 1.0,
            hps: 0.0,
            boc: 1.0,
            bos: 0.0,
            puff: 0.0,
            sag: 0.0,
            crest: 0.0,
            fwag: 0.0,
            bellw: 0.0,
            pupx: 0.0,
            pupy: 0.0,
            blink: false,
            sc: [[0.0; 3]; 7],
            ro: [0.0; 3],
            fwd: [0.0, 0.0, -1.0],
            rgt: [1.0, 0.0, 0.0],
            upv: [0.0, 1.0, 0.0],
            tgt: [0.2, 2.9, 0.0],
            cam_zoom: 1.0,
            user_yaw: 0.0,
            user_pitch: 0.0,
            last_drag: -99.0,
            lk: nrm([0.32, 0.76, 0.58]),     // key light (front, warm white)
            sun: nrm([-0.62, 0.13, -0.78]),  // visible setting sun behind the rig
            lsh: nrm([-0.35, 0.62, -0.7]),   // shadow light (sun, raised so shadows stay readable)
            st: St {
                cadence: 44.0,
                hop_t: -99.0,
                bell_t: -99.0,
                squawk_t: -99.0,
                gulp_t: -99.0,
                clack_t: -99.0,
                blink_at: 2.0,
                blink_t: -99.0,
                last_move: -99.0,
                mx: -1,
                my: -1,
                glance_t: -99.0,
                ..Default::default()
            },
            t: 0.0,
            form0: 0.0,
            parts: vec![],
            pops: vec![],
            fish: None,
            wave_t: -99.0,
            wave: 0.0,
            roadoff0: 0.0,
            lean: 0.0,
            head: 0.0,
            gull: None,
            gull_next: 9.0,
            fly: Fly { x: 0.8, y: 5.4, z: 0.6, land: 0.0, next_land: 12.0, on: false },
            bugs: vec![],
            birds: vec![],
            bell2: -1.0,
            down: None,
            hud: vec![],
        };
        for _ in 0..26 {
            w.bugs.push(Bug {
                x: -9.0 + rnd() * 21.0,
                y: 0.2 + rnd() * 1.3,
                z: (if rnd() < 0.5 { -1.0 } else { 1.0 }) * (2.0 + rnd() * 3.0),
                ph: rnd() * TAU,
                sp: 0.6 + rnd() * 1.4,
            });
        }
        for i in 0..5 {
            w.birds.push(Bird {
                az: -2.4 + i as f64 * 0.35 + rnd() * 0.2,
                e: 0.18 + rnd() * 0.12,
                sp: 0.01 + rnd() * 0.012,
                ph: rnd() * TAU,
            });
        }
        w.layout(cols, rows);
        w
    }

    fn layout(&mut self, cols: usize, rows: usize) {
        self.cols = cols.max(1);
        self.rows = rows.max(1);
        let nc = self.cols * self.rows;
        self.asp = self.cols as f64 * CELL_ASPECT / self.rows as f64;
        self.dep = vec![0.0; nc];
        self.isr = vec![false; nc];
        self.fch = vec![b' '; nc];
        self.fm = vec![0; nc];
        self.fl = vec![0.0; nc];
        self.snx = vec![0.0; nc];
        self.sny = vec![0.0; nc];
        self.pk = vec![0; nc];
        self.shc = vec![0.0; nc];
        self.rev = vec![0.0; nc];
        for r in 0..self.rows {
            for c in 0..self.cols {
                let k = r * self.cols + c;
                self.rev[k] = 0.9
                    + 3.0 * ((c as f64 / self.cols as f64) * 0.72 + (1.0 - r as f64 / self.rows as f64) * 0.28)
                    + 0.45 * hash((k * 7 + 3) as f64);
            }
        }
    }

    // ------------------------------------------------------------ the distance field

    fn map(&self, x0: f64, y0: f64, z0: f64) -> (f64, u8) {
        // inverse rig transform: road heading (yaw), lean into the curve (roll), hop + wheelie (pitch)
        let mut x = x0 * self.ryc - z0 * self.rys;
        let mut z = x0 * self.rys + z0 * self.ryc;
        let mut y = y0 * self.rlc + z * self.rls;
        z = -y0 * self.rls + z * self.rlc;
        x -= RIGPX;
        y -= self.hop;
        {
            let xr = x * self.rc + y * self.rs;
            let yr = -x * self.rs + y * self.rc;
            x = xr + RIGPX;
            y = yr;
        }
        let az = z.abs();
        let mut best = 1e9;
        let mut m = 0u8;
        let mut d;
        let mut bd;
        macro_rules! take {
            ($d:expr, $m:expr) => {
                if $d < best {
                    best = $d;
                    m = $m;
                }
            };
        }

        // rear wheel
        bd = s_box(x - RWX, y - WY, z, 1.06, 1.06, 0.16);
        if bd > 0.2 {
            take!(bd, 0);
        } else {
            let (dx, dy) = (x - RWX, y - WY);
            d = s_tor_z(dx, dy, z, 0.95, 0.078);
            take!(d, 13);
            d = s_cone(dx, dy, z, 0.0, 0.0, -0.1, 0.0, 0.0, 0.1, 0.06, 0.06);
            take!(d, 14);
            d = ((dx * dx + dy * dy).sqrt() - 0.125).max((z - 0.12).abs() - 0.016);
            take!(d, 22);
        }
        // front wheel
        bd = s_box(x - FWX, y - WY, z, 1.06, 1.06, 0.16);
        if bd > 0.2 {
            take!(bd, 0);
        } else {
            let (dx, dy) = (x - FWX, y - WY);
            d = s_tor_z(dx, dy, z, 0.95, 0.078);
            take!(d, 13);
            d = s_cone(dx, dy, z, 0.0, 0.0, -0.12, 0.0, 0.0, 0.12, 0.06, 0.06);
            take!(d, 14);
        }
        // frame, saddle, bars, cranks
        bd = s_box(x - 0.03, y - 1.7, z, 1.72, 1.3, 0.58);
        if bd > 0.2 {
            take!(bd, 0);
        } else {
            let (p1x, p1y, p2x, p2y) = (self.p1x, self.p1y, self.p2x, self.p2y);
            d = s_cone(x, y, z, BBX, BBY, 0.0, -0.5, 2.4, 0.0, 0.062, 0.052);
            d = d.min(s_cone(x, y, z, -0.48, 2.3, 0.0, 1.15, 2.45, 0.0, 0.052, 0.05));
            d = d.min(s_cone(x, y, z, BBX, BBY, 0.0, 1.27, 2.02, 0.0, 0.068, 0.056));
            d = d.min(s_cone(x, y, z, 1.15, 2.5, 0.0, 1.29, 1.96, 0.0, 0.078, 0.078));
            d = d.min(s_cone(x, y, az, BBX, BBY, 0.07, RWX, WY, 0.1, 0.042, 0.03));
            d = d.min(s_cone(x, y, az, -0.47, 2.25, 0.04, RWX, WY, 0.1, 0.036, 0.03));
            d = d.min(s_cone(x, y, az, 1.29, 1.97, 0.06, 1.46, 1.45, 0.11, 0.046, 0.04));
            d = d.min(s_cone(x, y, az, 1.46, 1.45, 0.11, FWX, WY, 0.11, 0.04, 0.034));
            take!(d, 12);
            d = s_cone(x, y, z, -0.5, 2.4, 0.0, -0.53, 2.58, 0.0, 0.036, 0.036);
            d = d.min(s_cone(x, y, z, 1.15, 2.48, 0.0, 1.1, 2.8, 0.0, 0.042, 0.04));
            d = d.min(s_cone(x, y, z, 1.1, 2.8, -0.42, 1.1, 2.8, 0.42, 0.036, 0.036));
            d = d.min(s_sph(x - 1.06, y - 2.885 - self.bellw, z - 0.27, 0.056));
            d = d.min(s_sph(x - 1.37, y - 2.2, z, 0.078));
            d = d.min(s_cone(x, y, z, BBX, BBY, -0.11, BBX, BBY, 0.11, 0.07, 0.07));
            d = d.min(s_cone(x, y, z, BBX, BBY, 0.15, p1x, p1y, 0.27, 0.036, 0.03));
            d = d.min(s_cone(x, y, z, BBX, BBY, -0.15, p2x, p2y, -0.27, 0.036, 0.03));
            d = d.min(s_cone(x, y, z, 1.6, 2.3, 0.0, 1.38, 2.06, 0.0, 0.026, 0.026));
            take!(d, 14);
            d = s_cone(x, y, az, 1.1, 2.8, 0.42, 0.9, 2.84, 0.5, 0.048, 0.048);
            d = d.min(s_box(x - p1x, y - p1y, z - 0.34, 0.1, 0.022, 0.07));
            d = d.min(s_box(x - p2x, y - p2y, z + 0.34, 0.1, 0.022, 0.07));
            take!(d, 16);
            d = s_ell(x - 1.445, y - 2.2, z, 0.03, 0.058, 0.058);
            take!(d, 19);
            d = s_cone(x, y, z, 0.237, 1.36, 0.0, 0.67, 1.7, 0.0, 0.062, 0.062);
            take!(d, 54);
            d = s_cone(x, y, z, 0.67, 1.7, 0.0, 0.71, 1.73, 0.0, 0.04, 0.03);
            take!(d, 14);
            d = s_sph(x + 0.8, y - 2.42, z, 0.05);
            take!(d, 56);
            d = s_ell(
                x + 0.57,
                y - 2.63 + 0.03 * (x + 0.57) * (x + 0.57),
                z,
                0.31,
                0.065,
                0.13 - 0.06 * clamp(x + 0.4, 0.0, 0.3),
            );
            take!(d, 15);
            d = (((x - BBX) * (x - BBX) + (y - BBY) * (y - BBY)).sqrt() - 0.27).max((z - 0.13).abs() - 0.016);
            take!(d, 22);
        }
        // basket + fish
        bd = s_box(x - 1.8, y - 2.5, z, 0.36, 0.45, 0.32);
        if bd > 0.2 {
            take!(bd, 0);
        } else {
            let (bx, by) = (x - 1.8, y - 2.42);
            d = (s_box(bx, by, z, 0.3, 0.19, 0.26) - 0.015).max(-s_box(bx, by - 0.05, z, 0.27, 0.19, 0.23));
            take!(d, 17);
            let fx = x - 1.84 - self.fwag * 0.4;
            d = s_ell(fx, y - 2.56, z - 0.05, 0.065, 0.2, 0.05);
            let tx = x - 1.84 - self.fwag;
            d = d.min(s_ell(tx - 0.06, y - 2.8 - tx * 0.3, z - 0.05, 0.08, 0.035, 0.016));
            d = d.min(s_ell(tx + 0.06, y - 2.8 + tx * 0.3, z - 0.05, 0.08, 0.035, 0.016));
            take!(d, 18);
        }
        // pelican torso, wings, neck, scarf (bobbing)
        let yb = y - self.bob;
        bd = s_box(x + 0.2, yb - 3.7, z, 1.3, 1.0, 0.98);
        if bd > 0.2 {
            take!(bd, 0);
        } else {
            let (dx, dy) = (x + 0.25, yb - 3.2);
            let mut db = s_ell(dx * 0.989 + dy * 0.149, -dx * 0.149 + dy * 0.989, z, 0.82, 0.5, 0.5);
            db = smin(db, s_ell(x - 0.25, yb - 3.33, z, 0.42, 0.44, 0.4), 0.25);
            for i in -1..=1 {
                let tz = i as f64 * 0.13;
                let ux = x + 1.08;
                db = smin(
                    db,
                    s_ell(
                        ux,
                        yb - 3.17 - ux * (0.22 + self.tailf),
                        z - tz - ux * tz * (0.6 + self.tailf * 2.0),
                        0.33,
                        0.04,
                        0.075,
                    ),
                    0.08,
                );
            }
            take!(db, 1);
            d = s_ell(x + 0.35, yb - 3.36 + (x + 0.35) * 0.22, az - 0.44, 0.72, 0.28, 0.09);
            take!(d, 53);
            let near = z > 0.0;
            let (ex, ey, ez) = if near { (self.wex, self.wey, self.wez) } else { (0.6, 3.1, 0.56) };
            let (gx, gy, gz) = if near { (self.wgx, self.wgy, self.wgz) } else { (0.9, 2.9, 0.5) };
            d = s_cone(x, yb, az, 0.2, 3.42, 0.44, ex, ey, ez, 0.11, 0.08);
            d = d.min(s_cone(x, yb, az, ex, ey, ez, gx, gy, gz, 0.08, 0.055));
            take!(d, 1);
            d = s_ell(x + 0.98, yb - 3.2 + (x + 0.98) * 0.12, az - 0.4, 0.56, 0.1, 0.06);
            let (wtx, wty) = if near { (self.wtx, self.wty) } else { (0.09, -0.09) };
            d = d.min(s_cone(x, yb, az, gx, gy, gz, gx + wtx, gy + wty, gz, 0.05, 0.03));
            take!(d, 2);
            d = smin(
                s_cone(x, yb, z, 0.42, 3.55, 0.0, 0.98, 3.9, 0.0, 0.2, 0.16),
                s_cone(x, yb, z, 0.98, 3.9, 0.0, 0.58, 4.35, 0.0, 0.16, 0.14),
                0.1,
            );
            take!(d, 3);
            {
                let (cx, cy) = (x - 0.72, yb - 4.14);
                d = s_ell(cx * -0.559 + cy * 0.829, cx * 0.829 + cy * 0.559, z, 0.075, 0.23, 0.23);
            }
            for i in 0..6 {
                let (a, b) = (self.sc[i], self.sc[i + 1]);
                let fi = i as f64;
                d = d.min(s_cone(x, yb, z, a[0], a[1], a[2], b[0], b[1], b[2], 0.065 - 0.006 * fi, 0.059 - 0.006 * fi));
            }
            take!(d, 11);
        }
        // head group: rotated about the neck pivot
        {
            let (mut hx, mut hy, mut hz) = (x - NKX, yb - NKY, z);
            {
                let x1 = hx * self.hyc - hz * self.hys;
                let z1 = hx * self.hys + hz * self.hyc;
                hx = x1 * self.hpc + hy * self.hps;
                hy = -x1 * self.hps + hy * self.hpc;
                hz = z1;
            }
            let (ex, ey) = (hx - 0.8, hy - 0.3);
            bd = (ex * ex + ey * ey + hz * hz).sqrt() - 1.25;
            if bd > 0.2 {
                take!(bd, 0);
            } else {
                let ahz = hz.abs();
                d = s_cone(hx, hy, hz, 0.0, 0.0, 0.0, 0.05, 0.4, 0.0, 0.14, 0.13);
                take!(d, 3);
                d = smin(d, s_ell(hx - 0.17, hy - 0.5, hz, 0.28, 0.22, 0.2), 0.08);
                take!(d, 4);
                let cr = self.crest;
                d = s_cone(hx, hy, ahz, 0.0, 0.62, 0.05, -0.25 + cr, 0.72 + cr * 0.4, 0.08, 0.05, 0.012);
                take!(d, 48);
                d = s_sph(hx - 0.33, hy - 0.56, ahz - 0.16, 0.078);
                take!(d, 8);
                d = s_sph(hx - 0.37 - self.pupx, hy - 0.565 - self.pupy, ahz - 0.205, 0.04);
                take!(d, 9);
                // upper mandible, hinged
                let (mut ux, mut uy) = (hx - 0.38, hy - 0.56);
                {
                    let a = ux * self.boc + uy * self.bos;
                    let b = -ux * self.bos + uy * self.boc;
                    ux = a;
                    uy = b;
                }
                let u = ux * 0.952 - uy * 0.306;
                let v = ux * 0.306 + uy * 0.952;
                let l = 1.41;
                let f = 1.0 - 0.45 * clamp(u / l, 0.0, 1.0);
                d = s_ell(u - l * 0.5, v, hz, l * 0.5, 0.05 * f + 0.006, 0.1 * f) * 0.85;
                take!(d, 5);
                d = s_sph(u - l + 0.01, v + 0.02, hz, 0.05).min(s_cone(u, v, hz, l - 0.01, 0.0, 0.0, l + 0.03, -0.1, 0.0, 0.042, 0.018));
                take!(d, 6);
                // lower mandible + throat pouch
                let pu = (hx - 0.38) * 0.952 - (hy - 0.56) * 0.306;
                let pv = (hx - 0.38) * 0.306 + (hy - 0.56) * 0.952;
                let lm = s_ell(pu - 0.7, pv + 0.06, hz, 0.7, 0.025, 0.09);
                let pp = s_ell(
                    pu - 0.72,
                    pv + 0.17 + self.sag + self.puff * 0.12,
                    hz,
                    0.6,
                    0.12 + 0.15 * self.puff,
                    0.075 + 0.11 * self.puff,
                );
                take!(lm, 5);
                if pp < best {
                    best = smin(pp, lm, 0.05);
                    m = 7;
                }
            }
        }
        // legs + webbed feet
        bd = s_box(x - 0.07, y - 1.72, z, 0.72, 1.32, 0.46);
        if bd > 0.2 {
            take!(bd, 0);
        } else {
            let hy = 2.85 + self.bob;
            let (p1x, p1y, p2x, p2y) = (self.p1x, self.p1y, self.p2x, self.p2y);
            d = s_cone(x, y, z, -0.3, hy, 0.24, self.k1x, self.k1y, 0.29, 0.1, 0.065)
                .min(s_cone(x, y, z, -0.3, hy, -0.24, self.k2x, self.k2y, -0.29, 0.1, 0.065));
            take!(d, 1);
            d = s_cone(x, y, z, self.k1x, self.k1y, 0.29, p1x, p1y + 0.07, 0.32, 0.052, 0.04)
                .min(s_cone(x, y, z, self.k2x, self.k2y, -0.29, p2x, p2y + 0.07, -0.32, 0.052, 0.04));
            d = d.min(s_ell(x - p1x - 0.1, y - p1y - 0.045, z - 0.335, 0.2, 0.024, 0.1));
            d = d.min(s_ell(x - p2x - 0.1, y - p2y - 0.045, z + 0.335, 0.2, 0.024, 0.1));
            take!(d, 10);
        }
        (best, m)
    }

    // ------------------------------------------------------------ forward transforms (for overlays + picking)

    fn rig_x(&self, x: f64, y: f64, z: f64) -> V3 {
        let dx = x - RIGPX;
        let x1 = dx * self.rc - y * self.rs + RIGPX;
        let y1 = dx * self.rs + y * self.rc + self.hop;
        let y2 = y1 * self.rlc - z * self.rls;
        let z2 = y1 * self.rls + z * self.rlc;
        [x1 * self.ryc + z2 * self.rys, y2, -x1 * self.rys + z2 * self.ryc]
    }
    fn head_x(&self, lx: f64, ly: f64, lz: f64) -> V3 {
        let x1 = lx * self.hpc - ly * self.hps;
        let y1 = lx * self.hps + ly * self.hpc;
        let x2 = x1 * self.hyc + lz * self.hys;
        let z2 = -x1 * self.hys + lz * self.hyc;
        self.rig_x(x2 + NKX, y1 + NKY + self.bob, z2)
    }

    // ------------------------------------------------------------ camera

    fn set_camera(&mut self, t: f64) {
        const SH: [[f64; 4]; 5] =
            [[0.3, 0.09, 7.5, 2.9], [1.0, 0.15, 6.8, 3.0], [-0.42, 0.17, 9.6, 2.6], [0.62, 0.035, 6.4, 3.1], [0.12, 0.28, 9.6, 2.5]];
        const SL: f64 = 12.0;
        let n = SH.len() as i64;
        let si = (((t / SL).floor() as i64 % n) + n) % n;
        let sn = (si + 1) % n;
        let bl = smooth01(clamp(((t % SL) - (SL - 3.0)) / 3.0, 0.0, 1.0));
        let (a, b) = (SH[si as usize], SH[sn as usize]);
        let cam_dist = mix(a[2], b[2], bl) * self.cam_zoom;
        self.tgt[1] = mix(a[3], b[3], bl);
        let yaw = mix(a[0], b[0], bl) + 0.06 * (t * 0.21).sin() + self.user_yaw;
        let pitch = clamp(mix(a[1], b[1], bl) + 0.015 * (t * 0.13).sin() + self.user_pitch, -0.05, 1.1);
        let cp = pitch.cos();
        let tg = self.tgt;
        self.ro = [tg[0] + cam_dist * cp * yaw.sin(), tg[1] + cam_dist * pitch.sin(), tg[2] + cam_dist * cp * yaw.cos()];
        let f = nrm([tg[0] - self.ro[0], tg[1] - self.ro[1], tg[2] - self.ro[2]]);
        let r = nrm([-f[2], 0.0, f[0]]);
        let u = [r[1] * f[2] - r[2] * f[1], r[2] * f[0] - r[0] * f[2], r[0] * f[1] - r[1] * f[0]];
        self.fwd = f;
        self.rgt = r;
        self.upv = u;
    }
    fn proj(&self, x: f64, y: f64, z: f64) -> Option<V3> {
        let (dx, dy, dz) = (x - self.ro[0], y - self.ro[1], z - self.ro[2]);
        let zcam = dx * self.fwd[0] + dy * self.fwd[1] + dz * self.fwd[2];
        if zcam < 0.3 {
            return None;
        }
        let xs = (dx * self.rgt[0] + dy * self.rgt[1] + dz * self.rgt[2]) / zcam;
        let ys = (dx * self.upv[0] + dy * self.upv[1] + dz * self.upv[2]) / zcam;
        Some([
            ((xs / (TANF * self.asp)) + 1.0) * self.cols as f64 / 2.0 - 0.5,
            (1.0 - ys / TANF) * self.rows as f64 / 2.0 - 0.5,
            (dx * dx + dy * dy + dz * dz).sqrt(),
        ])
    }
    fn cell_ray(&self, c: f64, r: f64) -> V3 {
        let u = (2.0 * (c + 0.5) / self.cols as f64 - 1.0) * TANF * self.asp;
        let v = (1.0 - 2.0 * (r + 0.5) / self.rows as f64) * TANF;
        let (f, rg, up) = (self.fwd, self.rgt, self.upv);
        nrm([f[0] + rg[0] * u + up[0] * v, f[1] + rg[1] * u + up[1] * v, f[2] + rg[2] * u + up[2] * v])
    }

    // ------------------------------------------------------------ update

    fn update(&mut self, dt: f64) {
        let tt = self.t;
        let omega = self.st.cadence / 60.0 * TAU;
        self.st.psi += omega * dt;
        let wspd = omega * GEAR;
        self.st.wheel -= wspd * dt;
        let gs = wspd * WR;
        self.st.travel += gs * dt;
        self.st.dist += gs * dt * 0.35;
        let psi = self.st.psi;
        // follow the road: heading from its slope, lean from its curvature
        self.roadoff0 = zc(self.st.travel);
        self.head += (-zc_d(self.st.travel).atan() - self.head) * (dt * 3.0).min(1.0);
        let lean_t = clamp(zc_dd(self.st.travel) * gs * gs * 0.45, -0.24, 0.24) + 0.015 * psi.sin();
        self.lean += (lean_t - self.lean) * (dt * 2.5).min(1.0);
        self.ryc = self.head.cos();
        self.rys = self.head.sin();
        self.rlc = self.lean.cos();
        self.rls = self.lean.sin();
        self.bob = 0.022 * (2.0 * psi).sin() - 0.01;
        let (a1, a2) = (-psi, -psi + PI);
        self.p1x = BBX + CRANK * a1.cos();
        self.p1y = BBY + CRANK * a1.sin();
        self.p2x = BBX + CRANK * a2.cos();
        self.p2y = BBY + CRANK * a2.sin();
        (self.k1x, self.k1y) = ik(-0.3, 2.85 + self.bob, self.p1x, self.p1y + 0.07, 0.88, 0.92);
        (self.k2x, self.k2y) = ik(-0.3, 2.85 + self.bob, self.p2x, self.p2y + 0.07, 0.88, 0.92);

        // hop / wheelie
        let hu = (tt - self.st.hop_t) / 0.75;
        if hu > 0.0 && hu < 1.0 {
            self.hop = 0.5 * (PI * hu).sin();
            let pa = 0.22 * (PI * clamp(hu * 1.35, 0.0, 1.0)).sin();
            self.rc = pa.cos();
            self.rs = pa.sin();
        } else {
            self.hop = 0.0;
            self.rc = 1.0;
            self.rs = 0.0;
        }
        let land = tt - (self.st.hop_t + 0.75);

        // pouch secondary motion
        self.sag = 0.025 * (2.0 * psi - 0.9).sin()
            + if land > 0.0 && land < 1.5 { 0.07 * (-5.0 * land).exp() * (26.0 * land).sin() } else { 0.0 };
        let sq = tt - self.st.squawk_t;
        let g = tt - self.st.gulp_t;
        self.puff = if g > 0.0 && g < 3.0 {
            (if g < 0.25 { g / 0.25 } else { (-(g - 0.25) * 1.3).exp() }) * (1.0 + 0.12 * (g * 20.0).sin())
        } else {
            0.0
        };

        // head: follow the pointer, idle wander, glance at the viewer
        let mut ty = 0.22 * (tt * 0.37).sin() + 0.08 * (tt * 1.13).sin();
        let mut tp = 0.05 * (tt * 0.6).sin();
        if tt > self.st.glance_t && tt < self.st.glance_t + 1.4 {
            ty = -0.7;
            tp = 0.05;
        }
        if tt - self.st.glance_t > 9.0 + 4.0 * hash(tt.floor()) {
            self.st.glance_t = tt + 0.5;
        }
        if tt - self.st.last_move < 2.5 && self.st.mx >= 0 {
            let rd = self.cell_ray(self.st.mx as f64, self.st.my as f64);
            let p = self.head_x(0.2, 0.5, 0.0);
            let (ro, fw) = (self.ro, self.fwd);
            let den = rd[0] * fw[0] + rd[1] * fw[1] + rd[2] * fw[2];
            let t = ((p[0] - ro[0]) * fw[0] + (p[1] - ro[1]) * fw[1] + (p[2] - ro[2]) * fw[2]) / den;
            let dx = ro[0] + rd[0] * t - p[0];
            let dy = ro[1] + rd[1] * t - p[1];
            let dz = ro[2] + rd[2] * t - p[2];
            tp = clamp(dy.atan2(dx.abs().max(0.6)) * 0.8, -0.45, 0.45);
            ty = if dx > 0.0 { clamp((-dz).atan2(dx), -0.7, 0.7) } else { -0.75 * clamp(-dx / 1.5, 0.0, 1.0) };
        }
        if let Some(f) = &self.fish {
            let p = self.head_x(0.2, 0.5, 0.0);
            let (dx, dy, dz) = (f.x - p[0], f.y - p[1], f.z - p[2]);
            ty = clamp((-dz).atan2(dx.max(0.3)), -0.8, 0.8);
            tp = clamp(dy.atan2(dx.abs().max(0.4)), -0.5, 0.6);
        } else if let Some(gl) = self.gull.as_ref().filter(|g| g.x > -5.0 && g.x < 8.0 && tt - self.st.last_move > 2.5) {
            let p = self.head_x(0.2, 0.5, 0.0);
            let (dx, dy, dz) = (gl.x - p[0], gl.yy - p[1], gl.z - p[2]);
            ty = clamp((-dz).atan2(dx.abs().max(0.5)) * (if dx > 0.0 { 1.0 } else { 0.5 }), -0.8, 0.8)
                - if dx < 0.0 { 0.5 } else { 0.0 };
            tp = clamp(dy.atan2(dx.abs().max(0.6)) * 0.7, -0.3, 0.6);
        } else if self.fly.on && tt - self.st.last_move > 2.5 {
            tp = -0.12;
            ty = 0.1 * (tt * 3.0).sin();
        }
        if sq > 0.0 && sq < 0.7 {
            tp += 0.3 * (PI * sq / 0.7).sin();
        }
        self.st.yaw += (ty - self.st.yaw) * (dt * 5.0).min(1.0);
        self.st.pitch += (tp - self.st.pitch) * (dt * 6.0).min(1.0);
        self.hyc = self.st.yaw.cos();
        self.hys = self.st.yaw.sin();
        self.hpc = self.st.pitch.cos();
        self.hps = self.st.pitch.sin();

        // bill
        let mut open: f64 = 0.0;
        if sq > 0.0 && sq < 0.7 {
            open = open.max(0.42 * (PI * sq / 0.7).sin());
        }
        if self.fish.as_ref().is_some_and(|f| f.u > 0.55) {
            open = open.max(0.5);
        }
        if g > 0.0 && g < 0.35 {
            open = open.max(0.5 * (1.0 - g / 0.35));
        }
        let cl = tt - self.st.clack_t;
        if cl > 0.0 && cl < 0.3 {
            open = open.max(0.12 * (cl * PI * 4.0).sin().abs());
        }
        if tt - self.st.clack_t > 6.0 + 5.0 * hash((tt * 0.2).floor()) {
            self.st.clack_t = tt;
        }
        self.st.open += (open - self.st.open) * (dt * 18.0).min(1.0);
        self.boc = (-self.st.open).cos();
        self.bos = (-self.st.open).sin();

        // eyes
        if tt > self.st.blink_at {
            self.st.blink_t = tt;
            self.st.blink_at = tt + 2.2 + rnd() * 3.5;
        }
        self.blink = tt - self.st.blink_t < 0.13;
        if tt > self.st.pup_t {
            self.st.pup_t = tt + 0.6 + rnd() * 1.2;
            self.pupx = (rnd() - 0.3) * 0.02;
            self.pupy = (rnd() - 0.5) * 0.02;
        }

        // wind-driven bits
        let wind = 0.4 + self.st.cadence / 70.0;
        self.crest = 0.05 * (tt * 7.0 * wind).sin() + 0.03 * (tt * 13.1).sin();
        let ph = tt * (4.0 + wind * 4.0);
        self.sc[0] = [0.62, 4.1, 0.19];
        for i in 1..7 {
            let fi = i as f64;
            let amp = 0.035 * fi * (0.6 + 0.4 * wind);
            self.sc[i] = [
                0.62 - 0.2 * fi,
                4.1 - 0.025 * fi + amp * (ph - fi * 0.85).sin(),
                0.19 + 0.03 * fi + amp * 0.55 * (ph * 0.8 - fi * 0.9).cos(),
            ];
        }
        self.fwag = 0.03 * (tt * 11.0).sin() * (if (tt * 0.7).sin() > 0.4 { 1.6 } else { 0.25 });
        // wave at the viewer with the near wing (on glance, or on 'w')
        let wv = (tt - self.wave_t < 2.2) || (tt > self.st.glance_t && tt < self.st.glance_t + 1.4);
        self.wave += ((if wv { 1.0 } else { 0.0 }) - self.wave) * (dt * 5.0).min(1.0);
        let wg = 0.13 * (tt * 13.0).sin();
        let wa = self.wave;
        self.wex = mix(0.6, 0.42, wa);
        self.wey = mix(3.1, 3.8, wa);
        self.wez = mix(0.56, 0.8, wa);
        self.wgx = mix(0.9, 0.52 + wg, wa);
        self.wgy = mix(2.9, 4.3, wa);
        self.wgz = mix(0.5, 0.92, wa);
        self.wtx = mix(0.09, 0.02 + wg * 0.4, wa);
        self.wty = mix(-0.09, 0.13, wa);
        self.tailf = 0.05 * (tt * 2.3).sin()
            + 0.03 * (tt * 5.1).sin()
            + if sq > 0.0 && sq < 0.8 { 0.25 * (sq * 20.0).sin() * (1.0 - sq / 0.8) } else { 0.0 };
        self.rearon = fract(tt * 1.6) < 0.45;
        // fireflies drift by with the world
        for b in &mut self.bugs {
            b.x -= gs * dt * 0.92 + 0.1 * (tt * b.sp + b.ph).sin() * dt;
            b.y += 0.25 * (tt * b.sp * 1.3 + b.ph).sin() * dt;
            b.z += 0.2 * (tt * b.sp + b.ph).cos() * dt;
            if b.x < -10.0 {
                b.x = 12.0 + rnd() * 4.0;
                b.y = 0.2 + rnd() * 1.3;
                b.z = (if rnd() < 0.5 { -1.0 } else { 1.0 }) * (2.0 + rnd() * 3.0);
            }
        }
        // butterfly: loops round the head, now and then lands on the bill tip
        {
            let p = self.head_x(0.25, 0.95, 0.0);
            let mut tx = p[0] + 0.6 * (tt * 0.9).cos();
            let mut ty = p[1] + 0.3 * (tt * 1.7).sin();
            let mut tz = p[2] + 0.6 * (tt * 0.9).sin() + 0.2;
            if tt > self.fly.next_land {
                self.fly.land = tt;
                self.fly.next_land = tt + 14.0 + rnd() * 8.0;
            }
            let on_bill = tt - self.fly.land < 3.2;
            if on_bill {
                let q = self.head_x(1.62, 0.24, 0.0);
                tx = q[0];
                ty = q[1] + 0.07;
                tz = q[2];
            }
            let k = (dt * if on_bill { 6.0 } else { 2.2 }).min(1.0);
            let fl = &mut self.fly;
            fl.x += (tx - fl.x) * k + (if on_bill { 0.0 } else { 0.4 * (tt * 7.0).sin() }) * dt;
            fl.y += (ty - fl.y) * k + (if on_bill { 0.0 } else { 0.5 * (tt * 9.0).cos() }) * dt;
            fl.z += (tz - fl.z) * k;
            fl.on = on_bill;
        }
        // seagull fly-past
        if self.gull.is_none() && tt > self.gull_next {
            self.gull = Some(Gull { t0: tt, z: -1.5 + rnd() * 2.5, y: 5.6 + rnd() * 1.2, x: 10.0, yy: 0.0, cawed: false });
        }
        if let Some(gl) = &mut self.gull {
            let u = (tt - gl.t0) / 5.0;
            gl.x = 10.0 - 20.0 * u;
            gl.yy = gl.y + 0.35 * (u * TAU * 1.5).sin();
            if u > 1.0 {
                self.gull = None;
                self.gull_next = tt + 16.0 + rnd() * 12.0;
            } else if !gl.cawed && gl.x < 1.5 {
                gl.cawed = true;
                let (x, y, z) = (gl.x, gl.yy + 0.5, gl.z);
                self.pops.push(Pop { txt: "caw!", x, y, z, age: 0.0, life: 1.2, mat: 41 });
            }
        }
        let bw = tt - self.st.bell_t;
        self.bellw = if bw > 0.0 && bw < 1.2 { 0.014 * (45.0 * bw).sin() * (-4.0 * bw).exp() } else { 0.0 };
        // the bell's second ding (setTimeout 220 ms on the page)
        if self.bell2 >= 0.0 && tt >= self.bell2 {
            self.bell2 = -1.0;
            let p = self.rig_x(1.06, 3.0, 0.27);
            self.pops.push(Pop { txt: "ding!", x: p[0] + 0.35, y: p[1] + 0.05, z: p[2], age: 0.0, life: 1.1, mat: 25 });
        }

        // particles: dust off the rear tyre, wind streaks, the odd loose feather
        let n_dust = gs * dt * 2.2;
        let mut i = 0.0;
        while i < n_dust || (i == 0.0 && rnd() < n_dust) {
            self.parts.push(Part {
                kind: 0,
                x: RWX - 0.2 + rnd() * 0.25,
                y: 0.04,
                z: (rnd() - 0.5) * 0.25,
                vx: -gs * 0.55 - rnd() * 0.8,
                vy: 0.25 + rnd() * 0.55,
                vz: (rnd() - 0.5) * 0.7,
                age: 0.0,
                life: 0.7 + rnd() * 0.7,
                len: 0.0,
                ph: 0.0,
            });
            i += 1.0;
        }
        if rnd() < dt * gs * 0.9 {
            self.parts.push(Part {
                kind: 1,
                x: 7.0,
                y: 0.4 + rnd() * 5.0,
                z: (rnd() - 0.5) * 3.5,
                vx: -gs * 1.7 - 2.0,
                vy: 0.0,
                vz: 0.0,
                age: 0.0,
                life: 9.0,
                len: 0.3 + gs * 0.07,
                ph: 0.0,
            });
        }
        if rnd() < dt * 0.12 {
            self.parts.push(Part {
                kind: 2,
                x: -0.9,
                y: 3.25,
                z: (rnd() - 0.5) * 0.6,
                vx: -gs * 0.35,
                vy: 0.35,
                vz: (rnd() - 0.5) * 0.4,
                age: 0.0,
                life: 4.0,
                len: 0.0,
                ph: rnd() * TAU,
            });
        }
        for p in &mut self.parts {
            p.age += dt;
            if p.kind == 0 {
                p.vy -= 1.2 * dt;
                p.vx *= 1.0 - 0.6 * dt;
            }
            if p.kind == 2 {
                p.vy -= 0.15 * dt;
                p.vx -= gs * 0.25 * dt;
                p.vz += (tt * 3.0 + p.ph).sin() * dt * 0.5;
            }
            if p.kind == 3 {
                p.vy -= 0.6 * dt;
            }
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.z += p.vz * dt;
            if p.y < 0.02 && p.kind != 1 {
                p.y = 0.02;
                p.vy = 0.0;
            }
        }
        self.parts.retain(|p| !(p.age > p.life || p.x < -14.0));
        for p in &mut self.pops {
            p.age += dt;
            p.y += dt * 0.7;
        }
        self.pops.retain(|p| p.age <= p.life);

        // thrown fish
        if self.fish.is_some() {
            let hp = self.head_x(1.05, 0.32, 0.0);
            let f = self.fish.as_mut().unwrap();
            f.u += dt / f.dur;
            let u = f.u.min(1.0);
            f.x = mix(f.x0, hp[0], u);
            f.z = mix(f.z0, hp[2], u);
            f.y = mix(f.y0, hp[1], u) + 2.2 * (PI * u).sin();
            if f.u >= 1.0 {
                self.fish = None;
                self.st.gulp_t = tt;
                self.st.fish_eaten += 1;
                log::info!("fish eaten, {} so far", self.st.fish_eaten);
                self.pops.push(Pop { txt: "gulp!", x: hp[0] + 0.2, y: hp[1] + 0.3, z: hp[2], age: 0.0, life: 1.6, mat: 25 });
                for _ in 0..10 {
                    self.parts.push(Part {
                        kind: 3,
                        x: hp[0],
                        y: hp[1],
                        z: hp[2],
                        vx: (rnd() - 0.5) * 2.5,
                        vy: rnd() * 2.0,
                        vz: (rnd() - 0.5) * 2.0,
                        age: 0.0,
                        life: 0.8 + rnd() * 0.5,
                        len: 0.0,
                        ph: 0.0,
                    });
                }
            }
        }
        for b in &mut self.birds {
            b.az += b.sp * dt * 3.0;
            if b.az > -0.6 {
                b.az = -2.9;
            }
        }
    }

    // ------------------------------------------------------------ actions

    fn squawk(&mut self) {
        self.st.squawk_t = self.t;
        let p = self.head_x(0.2, 0.9, 0.0);
        self.pops.push(Pop { txt: "SQUAWK!", x: p[0] - 0.3, y: p[1] + 0.2, z: p[2], age: 0.0, life: 1.4, mat: 46 });
        for _ in 0..9 {
            let q = self.head_x(-0.1, 0.5, 0.0);
            self.parts.push(Part {
                kind: 2,
                x: q[0],
                y: q[1],
                z: q[2],
                vx: (rnd() - 0.7) * 1.8,
                vy: rnd() * 1.2,
                vz: (rnd() - 0.5) * 1.5,
                age: 0.0,
                life: 3.0 + rnd() * 1.5,
                len: 0.0,
                ph: rnd() * TAU,
            });
        }
    }
    fn bell(&mut self) {
        self.st.bell_t = self.t;
        let p = self.rig_x(1.06, 3.0, 0.27);
        self.pops.push(Pop { txt: "ding!", x: p[0] + 0.1, y: p[1] + 0.1, z: p[2], age: 0.0, life: 1.2, mat: 25 });
        self.bell2 = self.t + 0.22;
    }
    fn throw_fish(&mut self, from_basket: bool) {
        if self.fish.is_some() {
            return;
        }
        let (x0, y0, z0, dur) = if from_basket {
            let p = self.rig_x(1.84, 2.8, 0.05);
            (p[0], p[1], p[2], 0.8)
        } else {
            (6.5, 1.2, 2.5 + rnd() * 1.5, 1.3)
        };
        self.fish = Some(Fish { x0, y0, z0, u: 0.0, dur, x: x0, y: y0, z: z0 });
    }
    fn hop_now(&mut self) {
        if self.t - self.st.hop_t > 0.9 {
            self.st.hop_t = self.t;
        }
    }

    /// A click (press and release without a drag) on cell c, r.
    fn click(&mut self, c: i32, r: i32) {
        let (cols, rows) = (self.cols as i32, self.rows as i32);
        if !(c >= 0 && r >= 0 && c < cols && r < rows) {
            return;
        }
        let mut m = 0u8;
        'find: for dr in -1..=1 {
            for dc in -1..=1 {
                let (cc, rr) = (c + dc, r + dr);
                if cc >= 0 && rr >= 0 && cc < cols && rr < rows {
                    m = self.pk[(rr * cols + cc) as usize];
                    if m != 0 {
                        break 'find;
                    }
                }
            }
        }
        let b = self.rig_x(1.06, 2.885, 0.27);
        let pb = self.proj(b[0], b[1], b[2]);
        if pb.is_some_and(|pb| (pb[0] - c as f64).abs() <= 2.5 && (pb[1] - r as f64).abs() <= 1.5) {
            self.bell();
        } else if [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 48, 49, 53].contains(&m) {
            self.squawk();
        } else if m == 17 || m == 18 {
            self.throw_fish(true);
        } else if m == 14 || m == 16 {
            self.bell();
        } else {
            self.throw_fish(false);
        }
    }

    // ------------------------------------------------------------ shading

    #[allow(clippy::too_many_arguments)]
    fn shade_rig(&self, px: f64, py: f64, pz: f64, nx: f64, ny: f64, nz: f64, mat: u8, rd: V3) -> (u8, u8, f64) {
        let (lk, sun) = (self.lk, self.sun);
        let (rdx, rdy, rdz) = (rd[0], rd[1], rd[2]);
        let diff = (nx * lk[0] + ny * lk[1] + nz * lk[2]).max(0.0);
        let back = (nx * sun[0] + ny * sun[1] + nz * sun[2]).max(0.0);
        let ndv = (-(nx * rdx + ny * rdy + nz * rdz)).max(0.0);
        let fres = (1.0 - ndv) * (1.0 - ndv) * (1.0 - ndv);
        let (hx, hy, hz) = (lk[0] - rdx, lk[1] - rdy, lk[2] - rdz);
        let hl = (hx * hx + hy * hy + hz * hz).sqrt();
        let sp = ((nx * hx + ny * hy + nz * hz) / hl).max(0.0).powi(28);
        let mut lum = 0.1 + 0.66 * diff + 0.12 * (0.5 + 0.5 * ny);
        let rim = fres * back * 1.5;
        let mut m = mat;
        let mut ch = match mat {
            1 => {
                lum *= 0.95;
                let v = py * 9.0;
                let u = px * 7.0 + ((v.floor() as i64) & 1) as f64 * 0.5;
                if fract(v) < 0.22 && fract(u) < 0.75 && lum > 0.25 {
                    if lum > 0.6 {
                        b'w'
                    } else {
                        b'v'
                    }
                } else {
                    ramp_ch(RAMP, lum)
                }
            }
            2 => ramp_ch(WING, lum),
            53 => {
                let v = py * 11.0 + px * 2.5;
                if fract(v) < 0.3 {
                    if lum > 0.45 {
                        b'='
                    } else {
                        b'-'
                    }
                } else if fract(px * 6.0) < 0.18 {
                    b'/'
                } else {
                    ramp_ch(WING, lum)
                }
            }
            3 => {
                let front = (px - NKX) * 0.8 > -0.1 && nx > -0.15;
                if !front || nx < -0.2 {
                    m = 48;
                }
                let mut c = ramp_ch(RAMP, lum);
                if m == 48 && fract(py * 14.0) < 0.3 && lum > 0.2 {
                    c = b'|';
                }
                c
            }
            4 => {
                let p = self.head_x(0.17, 0.62, 0.0);
                if py > p[1] - 0.02 {
                    m = 49;
                }
                ramp_ch(RAMP, lum)
            }
            5 => {
                lum += sp * 0.6;
                ramp_ch(BILLR, lum)
            }
            6 => {
                lum += sp * 0.5;
                ramp_ch(RAMP, lum * 0.9 + 0.1)
            }
            7 => {
                if fract(px * 9.0 + (py * 25.0).sin() * 0.3) < 0.17 {
                    b'~'
                } else {
                    ramp_ch(POUCH, lum)
                }
            }
            8 => {
                if self.blink {
                    m = 4;
                    lum = 0.8;
                    b'-'
                } else {
                    lum = 0.75 + sp;
                    b'O'
                }
            }
            9 => {
                if self.blink {
                    m = 4;
                    lum = 0.8;
                    b'-'
                } else {
                    lum = 0.5;
                    b'@'
                }
            }
            10 => {
                lum += sp * 0.3;
                ramp_ch(RAMP, lum)
            }
            11 => {
                if ((px * 5.0 + py * 2.2).floor() as i64) & 1 != 0 {
                    m = 50;
                }
                ramp_ch(SCARF, lum)
            }
            12 => {
                lum += sp * 1.1;
                if sp > 0.55 {
                    b'*'
                } else {
                    ramp_ch(RAMP, lum)
                }
            }
            13 => {
                let wx = if px < 0.0 { RWX } else { FWX };
                let a = (py - WY - self.hop).atan2(px - wx) - self.st.wheel;
                let c = if fract(a * 16.0 / TAU) < 0.35 {
                    b'#'
                } else if lum > 0.35 {
                    b'@'
                } else {
                    b'%'
                };
                lum *= 0.8;
                c
            }
            14 => {
                lum = lum * 0.8 + sp * 1.3;
                if sp > 0.5 {
                    b'*'
                } else {
                    ramp_ch(RAMP, lum)
                }
            }
            15 => {
                let mut c = ramp_ch(RAMP, lum);
                if pz.abs() > 0.08 && fract(px * 14.0) < 0.4 {
                    c = b'+';
                }
                c
            }
            16 => {
                lum *= 0.7;
                b'#'
            }
            17 => {
                let odd = (((px * 16.0).floor() + (py * 16.0).floor() + (pz * 16.0).floor()) as i64) & 1 != 0;
                match (odd, lum > 0.3) {
                    (true, true) => b'X',
                    (true, false) => b'x',
                    (false, true) => b'#',
                    (false, false) => b'+',
                }
            }
            18 => {
                lum += sp * 0.6;
                if fract(py * 18.0) < 0.35 {
                    b')'
                } else {
                    ramp_ch(RAMP, lum)
                }
            }
            19 => {
                lum = 1.0;
                b'@'
            }
            54 => {
                lum += sp * 0.8;
                if fract(px * 9.0 + py * 7.0) < 0.3 {
                    b'='
                } else {
                    ramp_ch(RAMP, lum)
                }
            }
            56 => {
                lum = if self.rearon { 1.0 } else { 0.3 };
                if self.rearon {
                    b'@'
                } else {
                    b'o'
                }
            }
            22 => {
                lum *= 0.85;
                if fract((py - BBY).atan2(px - BBX) * 12.0 / TAU + self.st.psi * 12.0 / TAU) < 0.4 {
                    b'*'
                } else {
                    b'o'
                }
            }
            _ => ramp_ch(RAMP, lum),
        };
        if rim > 0.32 && mat != 9 && mat != 56 && !(self.blink && mat == 8) {
            m = 47;
            lum = clamp(lum * 0.4 + rim, 0.0, 1.0);
            if ch == b' ' || ch == b'.' {
                ch = b':';
            }
        }
        (ch, m, clamp(lum, 0.0, 1.0))
    }

    fn soft_shadow(&self, x: f64, y: f64, z: f64) -> f64 {
        // quick reject against the rig's bounding sphere along the sun ray
        let lsh = self.lsh;
        let p = self.rig_x(-0.1, 2.65, 0.0);
        let (cx, cy, cz) = (p[0] - x, p[1] - y, p[2] - z);
        let b = cx * lsh[0] + cy * lsh[1] + cz * lsh[2];
        let c2 = cx * cx + cy * cy + cz * cz - 3.4 * 3.4;
        if b < 0.0 || b * b - c2 < 0.0 {
            return 1.0;
        }
        let mut res: f64 = 1.0;
        let mut t = (b - (b * b - c2).sqrt()).max(0.05);
        for _ in 0..30 {
            let (h, _) = self.map(x + lsh[0] * t, y + lsh[1] * t, z + lsh[2] * t);
            if h < 0.003 {
                return 0.0;
            }
            res = res.min(6.0 * h / t);
            t += clamp(h, 0.05, 0.6);
            if t > b + 3.6 {
                break;
            }
        }
        clamp(res, 0.0, 1.0)
    }

    fn shade_bg(&mut self, k: usize, c: usize, r: usize, rd: V3) {
        let (rdx, rdy, rdz) = (rd[0], rd[1], rd[2]);
        let (cf, rf) = (c as f64, r as f64);
        let tt = self.t;
        if rdy < -0.0004 {
            let t = -self.ro[1] / rdy;
            let gx = self.ro[0] + rdx * t;
            let gz = self.ro[2] + rdz * t;
            let x = gx + self.st.travel;
            let fog = clamp(t / 48.0, 0.0, 1.0);
            self.dep[k] = t;
            let mut ch = b' ';
            let mut m = 35u8;
            let mut l = 0.5;
            let rz = gz - (zc(x) - self.roadoff0);
            let az = rz.abs();
            if az < 1.25 {
                if az < 0.07 && fract(x / 1.7) < 0.5 {
                    ch = b'=';
                    m = 36;
                    l = 0.85;
                } else if az > 1.1 && az < 1.2 {
                    ch = if t < 14.0 { b'-' } else { b'.' };
                    m = 37;
                    l = 0.75;
                } else {
                    let h = hash2((x * 6.0).floor(), (gz * 6.0).floor());
                    if h > 0.86 {
                        ch = if h > 0.97 { b':' } else { b'.' };
                        l = 0.35 + 0.3 * h;
                    } else if h < 0.012 {
                        ch = b',';
                        l = 0.5;
                    }
                }
            } else if az < 1.6 {
                let h = hash2((x * 7.0).floor(), (gz * 7.0).floor());
                m = 24;
                if h > 0.6 {
                    ch = if h > 0.95 {
                        b'o'
                    } else if h > 0.8 {
                        b','
                    } else {
                        b'.'
                    };
                    l = 0.3 + 0.4 * h;
                }
            } else {
                let n = vnoise(x * 1.1, gz * 1.1);
                let h = hash2((x * 5.0).floor(), (gz * 5.0).floor());
                m = 38;
                if h > 0.987 && t < 26.0 {
                    ch = b'*';
                    m = 39 + (hash2((x * 5.0).floor() + 7.0, (gz * 5.0).floor()) * 3.0).floor() as u8;
                    l = 0.9;
                } else if n > 0.6 && h > 0.25 {
                    let hh = ((h * 5.0).floor() as usize).min(4);
                    ch = [b'"', b'\'', b',', b'w', b';'][hh];
                    if ch == b'"' && (tt * 3.2 + x * 0.8 + gz).sin() > 0.55 {
                        ch = b'\'';
                    }
                    if ch == b'w' && (tt * 2.6 + x).sin() > 0.7 {
                        ch = b'v';
                    }
                    l = 0.15 + 0.45 * (n - 0.6) * 2.5 * (0.6 + 0.4 * h);
                } else if h > 0.85 {
                    ch = b'.';
                    l = 0.18;
                }
            }
            // street-lamp pools on the far verge
            {
                let li = jround((x - 3.0) / 11.0);
                let dx = x - (li * 11.0 + 3.0);
                let dz = rz + 2.1;
                let d2 = dx * dx + dz * dz * 1.6;
                if d2 < 2.6 {
                    let s = 1.0 - d2 / 2.6;
                    l = (l + 0.45 * s).min(1.0);
                    if ch == b' ' && hash2(cf * 7.0, rf * 3.0) > 0.55 - 0.3 * s {
                        ch = if s > 0.6 { b':' } else { b'.' };
                        m = 27;
                        l = 0.25 + 0.5 * s;
                    }
                }
            }
            // headlamp pool
            let hp = self.rig_x(1.45, 0.0, 0.0);
            let lx = gx - hp[0];
            if lx > 0.1 && lx < 5.0 && gz.abs() < 0.12 + 0.3 * lx {
                let s = 1.0 - lx / 5.0;
                l = (l + 0.35 * s).min(1.0);
                if ch == b' ' && hash2(cf, rf) > 0.45 {
                    ch = b'.';
                    m = 27;
                    l = 0.5 * s + 0.2;
                }
            }
            // cast shadow (half-res cache)
            if gx > -7.0 && gx < 3.2 && gz > -1.4 && gz < 8.5 {
                let ck = (r >> 1) * ((self.cols + 1) >> 1) + (c >> 1);
                let sh = if self.shc[ck] < 0.0 {
                    let s = self.soft_shadow(gx, 0.0, gz);
                    self.shc[ck] = s;
                    s
                } else {
                    self.shc[ck]
                };
                if sh < 0.98 {
                    l *= 0.25 + 0.75 * sh;
                    if sh < 0.5 {
                        if ch == b' ' || ch == b'.' {
                            ch = if hash2(cf, rf) > 0.5 { b'.' } else { b' ' };
                        }
                        if ch != b' ' {
                            m = 42;
                        }
                    }
                }
            }
            if fog > 0.35 {
                l *= 1.0 - (fog - 0.35) * 1.3;
                if hash2(cf, rf * 3.0) < fog * 0.8 && m != 36 {
                    ch = b' ';
                }
            }
            self.fch[k] = ch;
            self.fm[k] = m;
            self.fl[k] = clamp(l, 0.0, 1.0);
            self.pk[k] = 0;
            return;
        }
        // sky
        self.dep[k] = 1e6;
        self.pk[k] = 0;
        let sun = self.sun;
        let e = rdy;
        let az = rdz.atan2(rdx);
        let mut ch = b' ';
        let mut m = 30u8;
        let mut l = 0.4;
        let h_n = 0.022 + 0.03 * (az * 3.1 + 0.7).sin() + 0.018 * (az * 7.3 + 1.3).sin() + 0.008 * (az * 17.0 + 2.0).sin();
        let h_f = 0.05 + 0.035 * (az * 2.2 + 2.1).sin() + 0.02 * (az * 5.7).sin() + 0.01 * (az * 13.3).sin();
        let sd = rdx * sun[0] + rdy * sun[1] + rdz * sun[2];
        if e < h_n {
            m = 33;
            let dh = 0.03 * 3.1 * (az * 3.1 + 0.7).cos() + 0.018 * 7.3 * (az * 7.3 + 1.3).cos() + 0.008 * 17.0 * (az * 17.0 + 2.0).cos();
            if e > h_n - 0.012 {
                ch = if dh.abs() < 0.05 {
                    b'_'
                } else if dh > 0.0 {
                    b'\\'
                } else {
                    b'/'
                };
                l = 0.55 + 0.4 * sd.max(0.0);
            } else {
                ch = if hash2(cf, rf) > 0.88 { b'.' } else { b' ' };
                l = 0.3;
            }
        } else if e < h_f {
            m = 32;
            if e > h_f - 0.01 {
                ch = b'^';
                l = 0.6 + 0.3 * sd.max(0.0);
            } else {
                ch = if hash2(cf * 3.0, rf) > 0.8 { b'.' } else { b' ' };
                l = 0.4;
            }
        }
        if ch == b' ' {
            if sd > 0.9998 {
                ch = b'@';
                m = 31;
                l = 1.0;
            } else if sd > 0.99935 {
                ch = b'O';
                m = 31;
                l = 0.85;
            } else if sd > 0.9984 && hash2(cf, rf) > 0.35 {
                ch = if hash2(cf, rf) > 0.7 { b'o' } else { b'*' };
                m = 31;
                l = 0.5;
            } else if sd > 0.93 {
                let (ux, uz) = (-sun[2], sun[0]);
                let px = rdx * ux + rdz * uz;
                let py = rdy - sun[1] * sd;
                let ang = py.atan2(px) + tt * 0.03;
                let f = fract(ang * 10.0 / TAU);
                if f < 0.035 && hash2(cf, rf) > 0.5 {
                    let mut a = (ang * 57.3) % 180.0;
                    if a < 0.0 {
                        a += 180.0;
                    }
                    ch = slope_glyph(a);
                    m = 31;
                    l = 0.12 + 0.3 * (sd - 0.93) / 0.07;
                }
            }
        }
        if ch == b' ' && e < 0.11 && e >= h_n && sd > 0.55 && hash2(cf * 5.0, rf * 11.0) > 1.15 - 0.35 * sd {
            ch = b'-';
            m = 51;
            l = 0.1 + 0.35 * (1.0 - e / 0.11) + 0.3 * sd.max(0.0);
        }
        if ch == b' ' && e > 0.1 && e < 0.3 {
            let n = fbm(az * 3.2 + tt * 0.006, e * 11.0);
            if n > 0.68 && hash2(cf, rf * 7.0) > 0.25 {
                ch = if n > 0.72 {
                    b'('
                } else if n > 0.66 {
                    b'~'
                } else {
                    b'-'
                };
                if n > 0.69 && hash2(cf, rf) > 0.5 {
                    ch = b')';
                }
                m = 34;
                l = 0.15 + 0.7 * (n - 0.68) * 4.0 * (0.6 + 0.4 * sd.max(0.0));
            }
        }
        if ch == b' ' && e > 0.14 {
            let h = hash2((az * 95.0).floor(), (e * 95.0).floor());
            if h > 0.991 {
                let tw = 0.5 + 0.5 * (tt * (2.0 + h * 30.0) + h * 100.0).sin();
                ch = if tw > 0.85 { b'+' } else { b'.' };
                m = 30;
                l = 0.3 + 0.6 * tw;
            }
        }
        self.fch[k] = ch;
        self.fm[k] = m;
        self.fl[k] = l;
    }

    // ------------------------------------------------------------ overlays

    #[allow(clippy::too_many_arguments)]
    fn put_cell(&mut self, c: f64, r: f64, dep: f64, ch: u8, m: u8, l: f64, pick: u8) {
        let (c, r) = (jround(c), jround(r));
        if c < 0.0 || r < 0.0 || c >= self.cols as f64 || r >= self.rows as f64 {
            return;
        }
        let k = r as usize * self.cols + c as usize;
        if dep < self.dep[k] - 0.025 {
            self.dep[k] = dep;
            self.fch[k] = ch;
            self.fm[k] = m;
            self.fl[k] = l;
            self.isr[k] = false;
            if pick != 0 {
                self.pk[k] = pick;
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn line3(&mut self, a: V3, b: V3, m: u8, l: f64, chf: Option<&dyn Fn(f64) -> u8>, pick: u8) {
        let (Some(p), Some(q)) = (self.proj(a[0], a[1], a[2]), self.proj(b[0], b[1], b[2])) else {
            return;
        };
        let (dc, dr) = (q[0] - p[0], q[1] - p[1]);
        let n = (dc.abs().max(dr.abs()) * 1.25).ceil() + 1.0;
        if n > 500.0 {
            return;
        }
        // a cell is about twice as tall as it is wide
        let mut a = (-dr * 2.0).atan2(dc) * 57.2958;
        if a < 0.0 {
            a += 180.0;
        }
        if a >= 180.0 {
            a -= 180.0;
        }
        let g = slope_glyph(a);
        let n = n as usize;
        for i in 0..=n {
            let f = i as f64 / n as f64;
            let ch = match chf {
                Some(cf) => cf(f),
                None => g,
            };
            if ch != 0 {
                self.put_cell(p[0] + dc * f, p[1] + dr * f, mix(p[2], q[2], f), ch, m, l, pick);
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn rig_line(&mut self, a: V3, b: V3, m: u8, l: f64, chf: Option<&dyn Fn(f64) -> u8>, pick: u8) {
        let aa = self.rig_x(a[0], a[1], a[2]);
        let bb = self.rig_x(b[0], b[1], b[2]);
        self.line3(aa, bb, m, l, chf, pick);
    }
    fn text3(&mut self, txt: &str, x: f64, y: f64, z: f64, m: u8, l: f64) {
        let Some(p) = self.proj(x, y, z) else { return };
        let c0 = jround(p[0] - txt.len() as f64 / 2.0);
        for (i, ch) in txt.bytes().enumerate() {
            if ch != b' ' {
                self.put_cell(c0 + i as f64, p[1], 0.01, ch, m, l, 0);
            }
        }
    }
    fn sprite3(&mut self, lines: &[&str], x: f64, y: f64, z: f64, m: u8, l: f64) {
        let Some(p) = self.proj(x, y, z) else { return };
        let h = lines.len();
        for (j, s) in lines.iter().enumerate() {
            let c0 = jround(p[0] - s.len() as f64 / 2.0);
            for (i, ch) in s.bytes().enumerate() {
                if ch != b' ' {
                    self.put_cell(c0 + i as f64, p[1] - (h - 1 - j) as f64, p[2], ch, m, l, 0);
                }
            }
        }
    }

    // roadside: fence, street lamps, signs, bushes (all scroll past with the road)
    fn roadside(&mut self) {
        let x0 = self.st.travel;
        let off0 = self.roadoff0;
        let off = |x: f64| zc(x) - off0;
        let tt = self.t;
        let mut prev: Option<(f64, f64)> = None;
        let mut i = ((x0 - 12.0) / 1.6).ceil();
        while i <= ((x0 + 30.0) / 1.6).floor() {
            let xx = i * 1.6;
            let x = xx - x0;
            let z = off(xx) - 2.35;
            let lean = (hash(i) - 0.5) * 0.1;
            let w = 0.5 + 0.3 * hash(i * 3.0);
            self.line3([x, 0.0, z], [x + lean, 0.78, z], 55, w, None, 0);
            if let Some((px, pz)) = prev {
                self.line3([px, 0.62, pz], [x + lean * 0.8, 0.62, z], 55, 0.5, None, 0);
                self.line3([px, 0.33, pz], [x + lean * 0.4, 0.33, z], 55, 0.42, None, 0);
            }
            prev = Some((x + lean * 0.8, z));
            i += 1.0;
        }
        let mut i = ((x0 - 12.0 - 3.0) / 11.0).ceil();
        while i <= ((x0 + 34.0 - 3.0) / 11.0).floor() {
            let xx = i * 11.0 + 3.0;
            let x = xx - x0;
            let z = off(xx) - 2.9;
            let fl = if hash(i * 13.0 + (tt * 9.0).floor()) > 0.04 { 1.0 } else { 0.3 };
            self.line3([x, 0.0, z], [x, 3.35, z], 22, 0.7, None, 0);
            self.line3([x, 3.35, z], [x + 0.05, 3.45, z + 0.8], 22, 0.7, None, 0);
            if let Some(p) = self.proj(x + 0.05, 3.38, z + 0.8) {
                self.put_cell(p[0], p[1], p[2], b'@', 27, fl, 0);
                self.put_cell(p[0] - 1.0, p[1], p[2] + 0.01, b'(', 27, 0.6 * fl, 0);
                self.put_cell(p[0] + 1.0, p[1], p[2] + 0.01, b')', 27, 0.6 * fl, 0);
            }
            for k in [-1.0, 1.0] {
                let beam = |f: f64| if fract(f * 9.0 - tt * 0.7) < 0.25 { b'.' } else { 0 };
                self.line3([x + 0.05, 3.3, z + 0.8], [x + 0.05 + k * 0.5, 0.05, z + 0.8 + 0.4], 27, 0.3 * fl, Some(&beam), 0);
            }
            i += 1.0;
        }
        let mut i = ((x0 - 12.0 - 18.0) / 37.0).ceil();
        while i <= ((x0 + 40.0 - 18.0) / 37.0).floor() {
            let xx = i * 37.0 + 18.0;
            let x = xx - x0;
            let z = off(xx) + 2.7;
            self.line3([x, 0.0, z], [x, 1.45, z], 55, 0.7, None, 0);
            let n = SIGNS.len() as i64;
            let t = SIGNS[(((i as i64) % n + n) % n) as usize];
            let edge = format!("+{}+", "-".repeat(t.len() - 2));
            self.sprite3(&[&edge, t, &edge], x, 1.55 + 0.25, z, 41, 0.85);
            i += 1.0;
        }
        let mut i = ((x0 - 12.0) / 4.3).ceil();
        while i <= ((x0 + 28.0) / 4.3).floor() {
            if hash(i * 31.0 + 7.0) < 0.45 {
                i += 1.0;
                continue;
            }
            let xx = i * 4.3 + hash(i) * 2.0;
            let side = if hash(i * 5.0) < 0.5 { -1.0 } else { 1.0 };
            let x = xx - x0;
            let z = off(xx) + side * (2.1 + hash(i * 9.0) * 2.2);
            let Some(p) = self.proj(x, 0.0, z) else {
                i += 1.0;
                continue;
            };
            let big = p[2] < 11.0;
            let l = 0.35 + 0.4 * hash(i * 2.0);
            if big {
                self.sprite3(&[" ,%%%, ", "%%&%%%%", "'%%%%%'"], x, 0.05, z, 38, l);
            } else {
                self.sprite3(&["%%"], x, 0.05, z, 38, l);
            }
            if hash(i * 17.0) > 0.7 {
                if let Some(q) = self.proj(x + 0.2, 0.35, z) {
                    self.put_cell(q[0], q[1] - 1.0, q[2] - 0.05, b'*', 39 + (hash(i) * 3.0).floor() as u8, 0.9, 0);
                }
            }
            i += 1.0;
        }
    }

    fn draw_overlays(&mut self) {
        self.roadside();
        let tt = self.t;
        let wheel = self.st.wheel;
        // rims, spokes, valve stems
        for wx in [RWX, FWX] {
            for i in 0..48 {
                let a0 = i as f64 / 48.0 * TAU;
                let a1 = (i + 1) as f64 / 48.0 * TAU;
                self.rig_line([wx + 0.9 * a0.cos(), WY + 0.9 * a0.sin(), 0.0], [wx + 0.9 * a1.cos(), WY + 0.9 * a1.sin(), 0.0], 21, 0.75, None, 14);
            }
            for i in 0..16 {
                let a = wheel + i as f64 * TAU / 16.0;
                let s = if i & 1 != 0 { 0.06 } else { -0.06 };
                self.rig_line(
                    [wx + 0.07 * a.cos(), WY + 0.07 * a.sin(), s],
                    [wx + 0.88 * a.cos(), WY + 0.88 * a.sin(), 0.0],
                    21,
                    0.5 + 0.3 * (i & 1) as f64,
                    None,
                    14,
                );
            }
            let va = wheel + 0.4;
            self.rig_line([wx + 0.9 * va.cos(), WY + 0.9 * va.sin(), 0.0], [wx + 0.8 * va.cos(), WY + 0.8 * va.sin(), 0.0], 14, 0.9, None, 14);
            let ra = wheel + 2.2;
            let a = self.rig_x(wx + 0.55 * ra.cos(), WY + 0.55 * ra.sin(), 0.05);
            if let Some(p) = self.proj(a[0], a[1], a[2]) {
                self.put_cell(p[0], p[1], p[2] - 0.05, b'@', 46, 0.95, 14);
            }
        }
        // chain with moving links
        let lp = self.st.psi * 1.3;
        let top = |f: f64| if ((f * 22.0 + lp).floor() as i64) & 1 != 0 { b'o' } else { b'-' };
        let bottom = |f: f64| if ((f * 22.0 - lp).floor() as i64) & 1 != 0 { b'o' } else { b'-' };
        self.rig_line([BBX, BBY + 0.29, 0.13], [RWX, WY + 0.12, 0.13], 22, 0.7, Some(&top), 14);
        self.rig_line([BBX, BBY - 0.29, 0.13], [RWX, WY - 0.12, 0.13], 22, 0.6, Some(&bottom), 14);
        // brake cable, sweeping along the top tube
        let mut prev = [1.0, 2.82, 0.38];
        for i in 1..=12 {
            let t = i as f64 / 12.0;
            let u = 1.0 - t;
            let x = u * u * u * 1.0 + 3.0 * u * u * t * 0.75 + 3.0 * u * t * t * 0.2 + t * t * t * -0.42;
            let y = u * u * u * 2.82 + 3.0 * u * u * t * 2.95 + 3.0 * u * t * t * 2.47 + t * t * t * 2.36;
            let z = u * u * u * 0.38 + 3.0 * u * u * t * 0.25 + 3.0 * u * t * t * 0.06;
            self.rig_line(prev, [x, y, z], 22, 0.55, None, 14);
            prev = [x, y, z];
        }
        // headlamp beam
        for i in -2..=2 {
            let fi = i as f64;
            let beam = |f: f64| if fract(f * 14.0 - tt * 3.0 + fi * 0.3) < 0.18 && f > 0.05 { b'.' } else { 0 };
            self.rig_line([1.47, 2.2, 0.0], [4.2, 0.05, fi * 0.35], 27, 0.45, Some(&beam), 0);
        }
        // scarf fringe
        {
            let e = self.sc[6];
            let bob = self.bob;
            for j in -1..=1 {
                let fj = j as f64;
                let g = if j == 0 { b'~' } else { b'-' };
                let fringe = move |_f: f64| g;
                self.rig_line(
                    [e[0], e[1] + bob, e[2]],
                    [e[0] - 0.18, e[1] + bob + fj * 0.06 + 0.03 * (tt * 14.0 + fj).sin(), e[2] + 0.03 * fj],
                    11,
                    0.8,
                    Some(&fringe),
                    11,
                );
            }
        }
        // the culmen ridge along the bill
        {
            let a = self.head_x(0.45, 0.66, 0.0);
            let b = self.head_x(1.6, 0.2, 0.0);
            self.line3(a, b, 5, 0.95, None, 5);
        }
        // bell rings
        let bw = tt - self.st.bell_t;
        if bw > 0.0 && bw < 0.6 {
            let a = self.rig_x(1.06, 2.89, 0.27);
            if let Some(p) = self.proj(a[0], a[1], a[2]) {
                let rr = 1.0 + bw * 6.0;
                self.put_cell(p[0] - rr, p[1], 0.02, b'(', 25, 1.0 - bw, 0);
                self.put_cell(p[0] + rr, p[1], 0.02, b')', 25, 1.0 - bw, 0);
            }
        }
        // particles
        let parts = std::mem::take(&mut self.parts);
        for p in &parts {
            let f = p.age / p.life;
            match p.kind {
                0 => {
                    if let Some(q) = self.proj(p.x, p.y, p.z) {
                        let g = b"o*.,'`"[((f * 6.0).floor() as usize).min(5)];
                        self.put_cell(q[0], q[1], q[2], g, 24, 0.8 - 0.6 * f, 0);
                    }
                }
                1 => {
                    let streak = |fr: f64| if fr < 0.12 { b'~' } else { b'-' };
                    self.line3([p.x, p.y, p.z], [p.x + p.len, p.y, p.z], 23, 0.55 * (1.0 - f * 0.5), Some(&streak), 0);
                }
                2 => {
                    if let Some(q) = self.proj(p.x, p.y, p.z) {
                        let g = if (tt * 5.0 + p.ph).sin() > 0.0 { b'~' } else { b'`' };
                        self.put_cell(q[0], q[1], q[2], g, 26, 0.9 - 0.5 * f, 0);
                    }
                }
                _ => {
                    if let Some(q) = self.proj(p.x, p.y, p.z) {
                        self.put_cell(q[0], q[1], q[2], if f < 0.5 { b'*' } else { b'+' }, 25, 1.0 - f, 0);
                    }
                }
            }
        }
        self.parts = parts;
        for i in 0..self.bugs.len() {
            let b = &self.bugs[i];
            let on = (tt * b.sp * 2.2 + b.ph).sin();
            if on < 0.1 {
                continue;
            }
            if let Some(q) = self.proj(b.x, b.y, b.z) {
                self.put_cell(q[0], q[1], q[2], if on > 0.75 { b'*' } else { b'.' }, 52, 0.4 + 0.6 * on, 0);
            }
        }
        if let Some(q) = self.proj(self.fly.x, self.fly.y, self.fly.z) {
            let op = (tt * if self.fly.on { 6.0 } else { 28.0 }).sin() > 0.0;
            let s: &[u8] = if op { b"}{" } else { b")(" };
            self.put_cell(q[0], q[1], q[2] - 0.05, s[0], 39, 0.95, 0);
            self.put_cell(q[0] + 1.0, q[1], q[2] - 0.05, s[1], 39, 0.95, 0);
        }
        if let Some(g) = &self.gull {
            let fr = ((tt - g.t0) * 9.0).sin() > 0.0;
            let (x, y, z) = (g.x, g.yy, g.z);
            self.sprite3(&[if fr { "\\_v_/" } else { "_/-v-\\_" }], x, y, z, 41, 0.9);
        }
        if let Some(f) = &self.fish {
            if let Some(p) = self.proj(f.x, f.y, f.z) {
                let s: &[u8] = if f.x0 > f.x { b"<><" } else { b"><>" };
                let flip = ((tt * 12.0).floor() as i64) & 1 != 0;
                for i in 0..3 {
                    let ch = if flip && i == 1 { b'>' } else { s[i] };
                    self.put_cell(p[0] - 1.0 + i as f64, p[1], 0.05, ch, 18, 0.95, 18);
                }
            }
        }
        let pops = std::mem::take(&mut self.pops);
        for p in &pops {
            self.text3(p.txt, p.x, p.y, p.z, p.mat, 1.0 - 0.6 * (p.age / p.life));
        }
        self.pops = pops;
        // birds over the sunset
        for i in 0..self.birds.len() {
            let b = &self.birds[i];
            let (x, z, y) = (b.az.cos() * 80.0, b.az.sin() * 80.0, b.e * 80.0 + self.ro[1]);
            let fl = (tt * 7.0 + b.ph).sin() > 0.0;
            if let Some(p) = self.proj(self.ro[0] + x, y, self.ro[2] + z) {
                self.put_cell(p[0], p[1], 5e5, if fl { b'v' } else { b'-' }, 33, 0.8, 0);
            }
        }
    }

    // ------------------------------------------------------------ HUD

    fn hud_text(&mut self) {
        self.hud.clear();
        let kmh = (self.st.cadence / 60.0 * TAU * GEAR * WR) * 0.35 * 3.6;
        let ft = self.t - self.form0;
        if ft < 7.5 {
            let lines = [
                "> pelican --ride --render=ascii --colour=on",
                "  preening feathers ........ ok",
                "  truing 32 spokes ......... ok",
                "  inflating pouch .......... ok",
                "  oiling chain ............. ok",
                "  rendering 1 pelican, 1 bicycle, 0 regrets",
            ];
            let mut budget = ft * 58.0;
            for (i, line) in lines.iter().enumerate() {
                let n = (budget.floor().max(0.0) as usize).min(line.len());
                let s = &line[..n];
                budget -= line.len() as f64 + 6.0;
                if !s.is_empty() {
                    let caret = budget < 0.0 && budget > -6.0 && ((self.t * 3.0).floor() as i64) % 2 != 0;
                    let txt = format!("{s}{}", if caret { "_" } else { "" });
                    self.hud.push((1 + i as i32, 2, txt, if i == 0 { 46 } else { 45 }, if ft > 6.0 { (7.5 - ft) / 1.5 } else { 1.0 }));
                }
            }
        } else {
            let s = format!(
                " pelican.ride  |  cadence {:03} rpm  |  {:>4.1} km/h  |  {:>5.0} m  |  fish eaten: {}",
                jround(self.st.cadence) as i64,
                kmh,
                self.st.dist,
                self.st.fish_eaten
            );
            self.hud.push((0, 1, s, 45, 0.9));
            self.hud.push((0, 2, "pelican.ride".into(), 46, 1.0));
        }
        let (mx, my) = (self.st.mx, self.st.my);
        if mx >= 0 && my >= 0 && (mx as usize) < self.cols && (my as usize) < self.rows && self.t - self.st.last_move < 6.0 {
            let ov = self.pk[my as usize * self.cols + mx as usize];
            self.hud.push((my, mx, if ov != 0 { "*" } else { "+" }.into(), 46, 1.0));
        }
        let col = ((self.cols as i32 - HELP.len() as i32) / 2).max(0);
        self.hud.push((self.rows as i32 - 1, col, HELP.into(), 45, 0.55));
    }

    // ------------------------------------------------------------ frame

    fn frame(&mut self, dt: f64) {
        let dt = clamp(dt, 0.0, 0.05);
        self.t += dt;
        if self.t - self.last_drag > 4.0 && self.down.is_none() {
            let k = 1.0 - (dt * 0.8).min(1.0);
            self.user_yaw *= k;
            self.user_pitch *= k;
        }
        self.update(dt);
        self.set_camera(self.t);
        self.render();
    }

    /// screen-space box of the rig, to skip marching most sky/ground cells
    fn rig_screen_box(&self) -> [usize; 4] {
        let (mut c0, mut c1, mut r0, mut r1) = (1e9f64, -1e9f64, 1e9f64, -1e9f64);
        for x in [-2.9, 2.7] {
            for y in [-0.1, 5.6] {
                for z in [-1.0, 1.0] {
                    let p = self.rig_x(x, y, z);
                    let Some(p) = self.proj(p[0], p[1], p[2]) else {
                        return [0, 0, self.cols - 1, self.rows - 1];
                    };
                    c0 = c0.min(p[0]);
                    c1 = c1.max(p[0]);
                    r0 = r0.min(p[1]);
                    r1 = r1.max(p[1]);
                }
            }
        }
        let lo = |v: f64| (v.floor() - 1.0).max(0.0) as usize;
        [
            lo(c0),
            lo(r0),
            ((c1.ceil() + 1.0).max(0.0) as usize).min(self.cols - 1),
            ((r1.ceil() + 1.0).max(0.0) as usize).min(self.rows - 1),
        ]
    }

    fn render(&mut self) {
        self.shc.fill(-1.0);
        let bx = self.rig_screen_box();
        let bc = self.rig_x(-0.1, 2.65, 0.0);
        let br2 = 3.5 * 3.5;
        let (cols, rows) = (self.cols, self.rows);
        let ro = self.ro;
        for r in 0..rows {
            for c in 0..cols {
                let k = r * cols + c;
                let rd = self.cell_ray(c as f64, r as f64);
                self.isr[k] = false;
                let mut hit = false;
                if c >= bx[0] && c <= bx[2] && r >= bx[1] && r <= bx[3] {
                    let (ox, oy, oz) = (ro[0] - bc[0], ro[1] - bc[1], ro[2] - bc[2]);
                    let b = ox * rd[0] + oy * rd[1] + oz * rd[2];
                    let cc = ox * ox + oy * oy + oz * oz - br2;
                    let disc = b * b - cc;
                    if disc > 0.0 {
                        let mut t = (-b - disc.sqrt()).max(0.0);
                        let tmax = -b + disc.sqrt();
                        let mut s = 0;
                        while s < 64 && t < tmax {
                            let (d, _) = self.map(ro[0] + rd[0] * t, ro[1] + rd[1] * t, ro[2] + rd[2] * t);
                            if d < 0.0016 * t {
                                hit = true;
                                break;
                            }
                            t += d * 0.92;
                            s += 1;
                        }
                        if hit {
                            let (px, py, pz) = (ro[0] + rd[0] * t, ro[1] + rd[1] * t, ro[2] + rd[2] * t);
                            let (_, mat) = self.map(px, py, pz);
                            let e = 0.003;
                            let a1 = self.map(px + e, py - e, pz - e).0;
                            let a2 = self.map(px - e, py - e, pz + e).0;
                            let a3 = self.map(px - e, py + e, pz - e).0;
                            let a4 = self.map(px + e, py + e, pz + e).0;
                            let (mut nx, mut ny, mut nz) = (a1 - a2 - a3 + a4, -a1 - a2 + a3 + a4, -a1 + a2 - a3 + a4);
                            let len = (nx * nx + ny * ny + nz * nz).sqrt();
                            let nl = if len > 0.0 { 1.0 / len } else { 1.0 };
                            nx *= nl;
                            ny *= nl;
                            nz *= nl;
                            let (ch, m, l) = self.shade_rig(px, py, pz, nx, ny, nz, mat, rd);
                            self.fch[k] = ch;
                            self.fm[k] = m;
                            self.fl[k] = l;
                            self.dep[k] = t;
                            self.isr[k] = true;
                            self.pk[k] = mat;
                            self.snx[k] = nx * self.rgt[0] + ny * self.rgt[1] + nz * self.rgt[2];
                            self.sny[k] = nx * self.upv[0] + ny * self.upv[1] + nz * self.upv[2];
                        }
                    }
                }
                if !hit {
                    self.shade_bg(k, c, r, rd);
                }
            }
        }
        // silhouette pass
        for r in 0..rows {
            for c in 0..cols {
                let k = r * cols + c;
                if !self.isr[k] {
                    continue;
                }
                let m = self.pk[k];
                if m == 8 || m == 9 || m == 19 {
                    continue;
                }
                let d = self.dep[k] + 0.45;
                let open = |j: usize| !self.isr[j] || self.dep[j] > d;
                let edge = (c > 0 && open(k - 1))
                    || (c < cols - 1 && open(k + 1))
                    || (r > 0 && open(k - cols))
                    || (r < rows - 1 && open(k + cols));
                if edge {
                    self.fch[k] = edge_glyph(self.snx[k], self.sny[k]);
                    self.fl[k] = self.fl[k].max(0.55) * 0.95 + 0.05;
                }
            }
        }
        self.draw_overlays();
        self.hud_text();
    }

    /// The finished frame: one glyph and one palette entry per cell (None for a blank).
    fn compose(&self, pal: &[[u8; 3]], out: &mut Vec<(u8, Option<[u8; 3]>)>) {
        let ft = self.t - self.form0;
        let forming = ft < 7.2;
        let (cols, rows) = (self.cols, self.rows);
        let mut hud: Vec<Option<(u8, u8, f64)>> = vec![None; cols * rows];
        for (row, col, s, m, l) in &self.hud {
            for (i, ch) in s.bytes().enumerate() {
                let c = col + i as i32;
                if c >= 0 && (c as usize) < cols && *row >= 0 && (*row as usize) < rows {
                    hud[*row as usize * cols + c as usize] = Some((ch, *m, *l));
                }
            }
        }
        out.clear();
        let tt = self.t;
        for k in 0..cols * rows {
            let (mut ch, mut m, mut l) = (self.fch[k], self.fm[k], self.fl[k]);
            if let Some(h) = hud[k] {
                (ch, m, l) = h;
            } else if forming {
                let rv = self.rev[k] + if self.isr[k] { 0.0 } else { 0.6 };
                if ft < rv - 0.35 {
                    ch = b' ';
                } else if ft < rv {
                    ch = GL[(hash(k as f64 + (tt * 30.0).floor() * 977.0) * GL.len() as f64).floor() as usize % GL.len()];
                    m = 43;
                    l = 0.6 + 0.4 * hash(k as f64 + 3.0);
                } else if ft < rv + 0.5 {
                    if !(self.isr[k] && b"|/\\-_".contains(&ch)) {
                        ch = if self.isr[k] && hash(k as f64) > 0.7 { b'.' } else { b' ' };
                    }
                    m = 43;
                    l = 0.9;
                } else if ft < rv + 1.1 {
                    m = 44;
                }
            }
            if !(32..=126).contains(&ch) {
                ch = b'?';
            }
            if ch == b' ' {
                out.push((b' ', None));
                continue;
            }
            let cls = m as usize * NSH + clamp((l * NSH as f64).floor(), 0.0, (NSH - 1) as f64) as usize;
            out.push((ch, Some(pal[cls.min(pal.len() - 1)])));
        }
    }
}

fn edge_glyph(sx: f64, sy: f64) -> u8 {
    let (ax, ay) = (sx.abs(), sy.abs());
    if ay < 0.38 * ax {
        return b'|';
    }
    if ax < 0.38 * ay {
        return if sy > 0.0 { b'-' } else { b'_' };
    }
    if sx * sy > 0.0 {
        b'\\'
    } else {
        b'/'
    }
}

// ---------------------------------------------------------------- terminal

fn ansi256(c: [u8; 3]) -> u8 {
    let [r, g, b] = c;
    if r.abs_diff(g) < 10 && g.abs_diff(b) < 10 {
        let v = (r as u16 + g as u16 + b as u16) / 3;
        if v < 8 {
            return 16;
        }
        if v > 238 {
            return 231;
        }
        return 232 + ((v - 8) / 10).min(23) as u8;
    }
    let s = |v: u8| if v < 48 { 0 } else if v < 115 { 1 } else { (v - 35) / 40 };
    16 + 36 * s(r) + 6 * s(g) + s(b)
}

struct Screen {
    out: BufWriter<io::Stdout>,
    prev: Vec<(u8, Option<[u8; 3]>)>,
    truecolor: bool,
}

impl Screen {
    fn color(&self, c: [u8; 3]) -> Color {
        if self.truecolor {
            Color::Rgb { r: c[0], g: c[1], b: c[2] }
        } else {
            Color::AnsiValue(ansi256(c))
        }
    }
    fn black(&self) -> Color {
        self.color([0, 0, 0])
    }

    fn draw(&mut self, cells: &[(u8, Option<[u8; 3]>)], cols: usize) -> io::Result<()> {
        let same_size = self.prev.len() == cells.len();
        let mut cur_fg = None;
        let mut at: Option<usize> = None;
        let mut line = String::new();
        for (k, &cell) in cells.iter().enumerate() {
            if same_size && self.prev[k] == cell {
                continue;
            }
            if at != Some(k) {
                queue!(self.out, cursor::MoveTo((k % cols) as u16, (k / cols) as u16))?;
            }
            if let Some(fg) = cell.1 {
                if cur_fg != Some(fg) {
                    let c = self.color(fg);
                    queue!(self.out, SetForegroundColor(c))?;
                    cur_fg = Some(fg);
                }
            }
            line.clear();
            line.push(cell.0 as char);
            queue!(self.out, Print(&line))?;
            at = if (k + 1) % cols == 0 { None } else { Some(k + 1) };
        }
        self.out.flush()?;
        self.prev.clear();
        self.prev.extend_from_slice(cells);
        Ok(())
    }
}

fn usage() {
    println!("pelican.ride: a pelican on a bicycle, raymarched in ASCII\n");
    println!("usage: pelican-ride [--bench [COLSxROWS]]\n");
    println!("  --bench [WxH]  render 300 frames off screen (default 100x30) and print the speed");
    println!("  -h, --help     this text\n");
    println!("Keys: space hop, w wave, s squawk, f toss a fish, b bell, r replay the boot,");
    println!("up/down pedal faster or slower, left/right orbit, +/- zoom, q or Esc quits.");
    println!("Mouse: drag to orbit, wheel for cadence (shift+wheel zooms), click the pelican");
    println!("to squawk, the bell or bars to ring, the basket or sky for a fish.");
}

fn bench(size: Option<String>) {
    let (w, h) = size
        .and_then(|s| {
            let (a, b) = s.split_once('x')?;
            Some((a.parse().ok()?, b.parse().ok()?))
        })
        .unwrap_or((100usize, 30usize));
    let pal = build_palette();
    let mut world = World::new(w, h);
    let mut cells = Vec::new();
    let start = Instant::now();
    let n = 300;
    for _ in 0..n {
        world.frame(1.0 / FPS);
        world.compose(&pal, &mut cells);
    }
    let el = start.elapsed().as_secs_f64();
    println!("{w}x{h}: {n} frames in {el:.2} s, {:.1} ms a frame, {:.0} fps", el * 1000.0 / n as f64, n as f64 / el);
}

fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--bench" => {
                bench(args.next());
                return Ok(());
            }
            "-h" | "--help" => {
                usage();
                return Ok(());
            }
            other => {
                eprintln!("pelican-ride: unknown option {other}");
                usage();
                std::process::exit(2);
            }
        }
    }
    // Only writes when RUST_LOG is set: RUST_LOG=debug pelican-ride 2>pelican-ride.log
    env_logger::init();

    let stop = Arc::new(AtomicBool::new(false));
    // A signal asks the loop to stop. If the terminal is gone (SIGHUP when
    // its window closes) crossterm's input poll can spin without returning,
    // so the loop never sees the flag: after a moment this thread restores
    // what it can and ends the process itself, so no orphan keeps a core busy.
    #[cfg(unix)]
    {
        use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
        let mut signals = signal_hook::iterator::Signals::new([SIGTERM, SIGHUP, SIGINT])?;
        let stop = Arc::clone(&stop);
        std::thread::spawn(move || {
            if let Some(sig) = signals.forever().next() {
                stop.store(true, Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(300));
                log::info!("signal {sig}, the loop did not stop: exiting");
                let mut out = io::stdout();
                let _ = crossterm::execute!(
                    out,
                    event::DisableMouseCapture,
                    crossterm::style::ResetColor,
                    cursor::Show,
                    terminal::LeaveAlternateScreen
                );
                let _ = terminal::disable_raw_mode();
                std::process::exit(0);
            }
        });
    }

    let truecolor = std::env::var("COLORTERM").map(|v| v.contains("truecolor") || v.contains("24bit")).unwrap_or(false)
        || std::env::var_os("WT_SESSION").is_some()
        || cfg!(windows);

    // Give the terminal back even if something panics.
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let mut out = io::stdout();
        let _ = crossterm::execute!(
            out,
            event::DisableMouseCapture,
            crossterm::style::ResetColor,
            cursor::Show,
            terminal::LeaveAlternateScreen
        );
        let _ = terminal::disable_raw_mode();
        hook(info);
    }));

    terminal::enable_raw_mode()?;
    let mut screen = Screen { out: BufWriter::with_capacity(1 << 16, io::stdout()), prev: vec![], truecolor };
    let black = screen.black();
    queue!(
        screen.out,
        terminal::EnterAlternateScreen,
        cursor::Hide,
        event::EnableMouseCapture,
        SetBackgroundColor(black),
        terminal::Clear(terminal::ClearType::All)
    )?;
    screen.out.flush()?;

    let result = run(&mut screen, &stop);

    queue!(
        screen.out,
        event::DisableMouseCapture,
        crossterm::style::ResetColor,
        cursor::Show,
        terminal::LeaveAlternateScreen
    )?;
    screen.out.flush()?;
    terminal::disable_raw_mode()?;
    result
}

fn run(screen: &mut Screen, stop: &AtomicBool) -> io::Result<()> {
    let (w, h) = terminal::size()?;
    log::info!("start {w}x{h} truecolor {}", screen.truecolor);
    let pal = build_palette();
    let mut world = World::new(w as usize, h as usize);
    let mut cells = Vec::new();
    let frame_time = Duration::from_secs_f64(1.0 / FPS);
    let mut last = Instant::now();
    let mut next_snapshot = 0.5;
    loop {
        if stop.load(Ordering::Relaxed) {
            log::info!("signal, quitting");
            return Ok(());
        }
        let now = Instant::now();
        let dt = (now - last).as_secs_f64();
        last = now;
        world.frame(dt);
        world.compose(&pal, &mut cells);
        screen.draw(&cells, world.cols)?;
        if world.t >= next_snapshot {
            next_snapshot = world.t + 0.5;
            log::debug!(
                "t {:.1} cadence {:.0} travel {:.1} fish {} eaten {} gull {} parts {} cam yaw {:.2} pitch {:.2} zoom {:.2} took {:.1} ms",
                world.t,
                world.st.cadence,
                world.st.travel,
                world.fish.is_some(),
                world.st.fish_eaten,
                world.gull.is_some(),
                world.parts.len(),
                world.user_yaw,
                world.user_pitch,
                world.cam_zoom,
                now.elapsed().as_secs_f64() * 1000.0
            );
        }

        let deadline = now + frame_time;
        while let Some(left) = deadline.checked_duration_since(Instant::now()) {
            if !event::poll(left)? {
                break;
            }
            let ev = event::read()?;
            log::debug!("event {ev:?}");
            if !handle(&mut world, screen, ev)? {
                log::info!("quit");
                return Ok(());
            }
        }
    }
}

/// One input event; false to quit.
fn handle(world: &mut World, screen: &mut Screen, ev: Event) -> io::Result<bool> {
    let t = world.t;
    match ev {
        Event::Key(k) if k.kind != KeyEventKind::Release => {
            let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
            match k.code {
                KeyCode::Char('c') if ctrl => return Ok(false),
                KeyCode::Char('q') | KeyCode::Char('Q') | KeyCode::Esc => return Ok(false),
                KeyCode::Char(' ') => world.hop_now(),
                KeyCode::Char('b') => world.bell(),
                KeyCode::Char('f') => world.throw_fish(false),
                KeyCode::Char('s') => world.squawk(),
                KeyCode::Char('r') => world.form0 = t,
                KeyCode::Char('w') => world.wave_t = t,
                KeyCode::Up => world.st.cadence = clamp(world.st.cadence + 6.0, 12.0, 120.0),
                KeyCode::Down => world.st.cadence = clamp(world.st.cadence - 6.0, 12.0, 120.0),
                KeyCode::Left | KeyCode::Right => {
                    let s = if k.code == KeyCode::Left { 1.0 } else { -1.0 };
                    world.user_yaw += 0.15 * s;
                    world.last_drag = t;
                }
                KeyCode::PageUp | KeyCode::PageDown => {
                    let s = if k.code == KeyCode::PageUp { 1.0 } else { -1.0 };
                    world.user_pitch = clamp(world.user_pitch + 0.08 * s, -0.15, 0.95);
                    world.last_drag = t;
                }
                KeyCode::Char('+') | KeyCode::Char('=') => world.cam_zoom = clamp(world.cam_zoom / 1.1, 0.6, 1.8),
                KeyCode::Char('-') | KeyCode::Char('_') => world.cam_zoom = clamp(world.cam_zoom * 1.1, 0.6, 1.8),
                _ => {}
            }
        }
        Event::Mouse(me) => {
            let (c, r) = (me.column as i32, me.row as i32);
            match me.kind {
                MouseEventKind::Down(MouseButton::Left) => {
                    world.down = Some(Down { c, r, yaw: world.user_yaw, pitch: world.user_pitch, moved: false });
                }
                MouseEventKind::Drag(MouseButton::Left) | MouseEventKind::Moved => {
                    world.st.mx = c;
                    world.st.my = r;
                    world.st.last_move = t;
                    if let Some(d) = &mut world.down {
                        let (dc, dr) = ((c - d.c) as f64, (r - d.r) as f64);
                        if dc.abs() + dr.abs() >= 1.0 {
                            d.moved = true;
                        }
                        if d.moved {
                            world.user_yaw = d.yaw - dc * 0.06;
                            world.user_pitch = clamp(d.pitch + dr * 0.07, -0.15, 0.95);
                            world.last_drag = t;
                        }
                    }
                }
                MouseEventKind::Up(MouseButton::Left) => {
                    if let Some(d) = world.down.take() {
                        if !d.moved {
                            world.click(c, r);
                        }
                    }
                }
                MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                    // one notch is deltaY 100 on the page
                    let dy = if me.kind == MouseEventKind::ScrollUp { -100.0 } else { 100.0 };
                    if me.modifiers.contains(KeyModifiers::SHIFT) {
                        world.cam_zoom = clamp(world.cam_zoom * (1.0 + dy * 0.001), 0.6, 1.8);
                    } else {
                        world.st.cadence = clamp(world.st.cadence - dy * 0.04, 12.0, 120.0);
                    }
                }
                _ => {}
            }
        }
        Event::Resize(nw, nh) => {
            log::info!("resize {nw}x{nh}");
            world.layout(nw as usize, nh as usize);
            world.st.mx = -1;
            screen.prev.clear();
            let black = screen.black();
            queue!(screen.out, SetBackgroundColor(black), terminal::Clear(terminal::ClearType::All))?;
        }
        _ => {}
    }
    Ok(true)
}
