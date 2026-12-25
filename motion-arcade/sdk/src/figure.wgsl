// The parts of a jointed figure (see `figure.rs`), each lying on its side with
// its joint at the origin and the rest of it along x. The neck of a figure is
// 1.0 above its hips. Each part ends in a ball, and the next one starts square
// across the middle of that ball and as thick as it, so that no seam shows
// whichever way it is turned.
//
// `MARBLE` is put before this: whether it is cut from marble or cast in vinyl.

const HEAD = 0;
const TORSO = 1;
const UPPER_ARM = 2;
const FOREARM = 3;
const THIGH = 4;
const SHIN = 5;
const HAIR = 6;
const SHADED = 7;

// Half of what a cell shows across its shorter side, and what is in its middle.
fn shows(cell: i32) -> vec3f {
    switch cell {
        case TORSO: { return vec3f(0.6, 0.0, -0.55); }
        case UPPER_ARM: { return vec3f(0.2, 0.3, 0.0); }
        case FOREARM: { return vec3f(0.225, 0.35, 0.0); }
        case THIGH: { return vec3f(0.25, 0.25, 0.0); }
        case SHIN: { return vec3f(0.25, 0.3, 0.0); }
        default: { return vec3f(0.5, 0.0, 0.0); }
    }
}

const SKIN = 1.0;
const CLOTH = 2.0;
const PALE = 3.0;
const EYE = 4.0;
const LIPS = 5.0;
const LOCKS = 6.0;
const GOLD = 7.0;
const DARK = 8.0;
const SHOE = 9.0;

// What is in both of two shapes, with the edge between them rounded.
fn within(a: f32, b: f32, k: f32) -> f32 {
    return -join(-a, -b, k);
}

fn skull(p: vec3f) -> f32 {
    let side = vec3f(abs(p.x), p.y, p.z);
    var d = join(egg(p, vec3f(0.285, 0.31, 0.28)), egg(p - vec3f(0.0, -0.14, 0.05), vec3f(0.205, 0.17, 0.19)), 0.1);
    d = min(d, egg(side - vec3f(0.29, -0.04, 0.0), vec3f(0.05, 0.08, 0.045)));
    return join(d, egg(p - vec3f(0.0, -0.06, 0.29), vec3f(0.036, 0.04, 0.04)), 0.035);
}

fn head(p: vec3f) -> vec2f {
    let side = vec3f(abs(p.x), p.y, p.z);
    let face = skull(p);
    // A smile, cut in: closed on a statue, and open on a toy.
    let wide = select(0.085, 0.075, MARBLE);
    let open = select(0.045, 0.012, MARBLE);
    let lips = egg(p - vec3f(0.0, -0.165 + 1.7 * p.x * p.x, 0.25), vec3f(wide, open, 0.09));
    var hit = vec2f(max(face, -lips), SKIN);
    hit = nearer(hit, vec2f(max(face + 0.022, lips - 0.02), LIPS));
    if MARBLE {
        // Blank eyes with lids, as a statue has.
        let eye = side - vec3f(0.108, 0.02, 0.245);
        hit.x = min(hit.x, egg(eye, vec3f(0.042, 0.036, 0.03)));
        hit.x = join(hit.x, limb(side, vec3f(0.055, 0.082, 0.268), vec3f(0.16, 0.085, 0.235), 0.014, 0.01), 0.03);
    } else {
        hit = nearer(hit, vec2f(egg(side - vec3f(0.105, 0.02, 0.255), vec3f(0.03, 0.043, 0.024)), EYE));
    }
    return hit;
}

fn hair(cell: i32, p: vec3f) -> vec2f {
    let side = vec3f(abs(p.x), p.y, p.z);
    if MARBLE {
        // Curls, and a wreath slipped a little over one ear.
        let q = p - vec3f(0.0, 0.05, -0.03);
        let line = 0.12 + 0.03 * sin(p.x * 17.0 + 1.0) - 0.7 * max(abs(p.x) - 0.2, 0.0);
        let curl = 0.013 * sin(p.x * 34.0 + 3.0 * sin(p.y * 13.0)) + 0.01 * sin(p.y * 30.0 + p.x * 11.0);
        var locks = max(egg(q, vec3f(0.315, 0.33, 0.31)) + curl, line - p.y);
        locks = join(locks, limb(p, vec3f(-0.05, 0.35, 0.05), vec3f(0.09, 0.41, 0.1), 0.055, 0.02), 0.05);
        var hit = vec2f(locks * 0.8, LOCKS);
        let tip = turn_z(turn_x(p - vec3f(0.0, 0.17, -0.01), -0.22), 0.13);
        let a = atan2(tip.z, tip.x);
        let leaf = 0.036 * pow(abs(sin(a * 11.0)), 0.7);
        let wreath = (length(vec2f(length(tip.xz) - 0.3, tip.y * 0.8)) - 0.012 - leaf) * 0.6;
        // Only the half in front, as there is no head here to hide the rest.
        return nearer(hit, vec2f(max(wreath, -0.02 - p.z), GOLD));
    }
    // A smooth helmet of hair with a quiff, and headphones over it.
    var cap = max(egg(p - vec3f(0.0, 0.05, -0.03), vec3f(0.33, 0.345, 0.32)), 0.1 - p.y - 0.5 * max(abs(p.x) - 0.24, 0.0));
    cap = join(cap, limb(p, vec3f(-0.1, 0.34, 0.16), vec3f(0.13, 0.39, 0.2), 0.075, 0.03), 0.07);
    var hit = vec2f(cap, LOCKS);
    hit = nearer(hit, vec2f(drum(turn_z(side - vec3f(0.355, -0.03, 0.02), 1.5708), 0.125, 0.055, 0.035), DARK));
    hit = nearer(hit, vec2f(max(abs(length(p.xy) - 0.4) - 0.022, max(abs(p.z) - 0.04, 0.02 - p.y)) * 0.9, DARK));
    if cell == SHADED {
        hit = nearer(hit, vec2f(egg(side - vec3f(0.115, 0.025, 0.265), vec3f(0.098, 0.064, 0.034)), EYE));
        hit = nearer(hit, vec2f(limb(side, vec3f(0.0, 0.035, 0.285), vec3f(0.31, 0.04, 0.12), 0.013, 0.013), EYE));
    }
    return hit;
}

fn torso(p: vec3f) -> vec2f {
    let side = vec3f(abs(p.x), p.y, p.z);
    // The hips, in shorts, then a shirt over them and the neck.
    let hips = join(limb(p, vec3f(-0.17, -1.0, 0.0), vec3f(0.17, -1.0, 0.0), 0.195, 0.195), egg(p - vec3f(0.0, -0.85, 0.0), vec3f(0.33, 0.2, 0.2)), 0.05);
    var hit = vec2f(hips, CLOTH);
    var shirt = join(egg(p - vec3f(0.0, -0.32, 0.0), vec3f(0.37, 0.4, 0.235)), egg(p - vec3f(0.0, -0.68, 0.0), vec3f(0.335, 0.3, 0.23)), 0.25);
    shirt = join(shirt, limb(side, vec3f(0.0, -0.1, 0.0), vec3f(0.36, -0.04, 0.0), 0.15, 0.15), 0.12);
    if MARBLE {
        // Folds, deepest towards the hem.
        shirt += 0.007 * sin(p.x * 26.0 + 5.0 * sin(p.y * 3.0)) * smoothstep(-0.35, -0.85, p.y);
    }
    hit = nearer(hit, vec2f(max(shirt, -0.9 + 0.02 * sin(p.x * 9.0) - p.y), CLOTH));
    if !MARBLE {
        hit = nearer(hit, vec2f(max(abs(shirt) - 0.012, abs(p.y + 0.85) - 0.045), PALE));
    }
    let neck = limb(p, vec3f(0.0, -0.05, 0.0), vec3f(0.0, 0.2, 0.0), 0.115, 0.105);
    return nearer(hit, vec2f(max(neck, -shirt - 0.02), SKIN));
}

// A sleeve, or a leg of the shorts: a tube to `to`, a little wider than the
// limb in it.
fn sleeve(p: vec3f, to: f32, ra: f32, rb: f32) -> f32 {
    return max(within(limb(p, vec3f(-0.2, 0.0, 0.0), vec3f(to + 0.2, 0.0, 0.0), ra, rb), p.x - to, 0.05), -p.x);
}

fn map(cell: i32, at: vec3f) -> vec2f {
    let s = shows(cell);
    let p = at * s.x + vec3f(s.y, s.z, 0.0);
    var hit = vec2f(9.0, 0.0);
    switch cell {
        case TORSO: { hit = torso(p); }
        case UPPER_ARM: {
            hit = vec2f(max(limb(p, vec3f(0.0), vec3f(0.6, 0.0, 0.0), 0.11, 0.095), -p.x), SKIN);
            hit = nearer(hit, vec2f(sleeve(p, 0.35, 0.151, 0.144), CLOTH));
        }
        case FOREARM: {
            var d = limb(p, vec3f(0.0), vec3f(0.52, 0.0, 0.0), 0.095, 0.07);
            // A mitten of a hand, with a thumb.
            let palm = egg(p - vec3f(0.6, 0.0, 0.0), vec3f(0.125, 0.09, 0.075));
            let fingers = egg(p - vec3f(0.69, -0.012, 0.0), vec3f(0.09, 0.074, 0.06));
            d = join(d, join(palm, fingers, 0.04), 0.05);
            d = join(d, limb(p, vec3f(0.56, 0.05, 0.03), vec3f(0.655, 0.125, 0.045), 0.04, 0.032), 0.025);
            hit = vec2f(max(d, -p.x), SKIN);
        }
        case THIGH: {
            hit = vec2f(max(limb(p, vec3f(0.0), vec3f(0.56, 0.0, 0.0), 0.145, 0.115), -p.x), SKIN);
            hit = nearer(hit, vec2f(sleeve(p, 0.38, 0.198, 0.186), CLOTH));
        }
        case SHIN: {
            hit = vec2f(max(limb(p, vec3f(0.0), vec3f(0.5, 0.0, 0.0), 0.115, 0.075), -p.x), SKIN);
            let shoe = join(egg(p - vec3f(0.56, 0.045, 0.06), vec3f(0.095, 0.15, 0.16)), limb(p, vec3f(0.46, 0.0, 0.0), vec3f(0.54, 0.0, 0.0), 0.088, 0.1), 0.05);
            hit = nearer(hit, vec2f(max(shoe, p.x - 0.625), SHOE));
        }
        case HAIR, SHADED: { hit = hair(cell, p); }
        default: { hit = head(p); }
    }
    return vec2f(hit.x / s.x, hit.y);
}

fn paint(cell: i32, what: f32, at: vec3f, n: vec3f) -> Paint {
    let s = shows(cell);
    let p = at * s.x + vec3f(s.y, s.z, 0.0);
    if MARBLE {
        if what == GOLD {
            return plain(hex(0xD79A2Eu) * (0.8 + 0.4 * bumps3(p * 40.0)), 0.95);
        }
        // Thin grey veins that wander, on stone that is never quite white.
        let q = p + vec3f(f32(cell) * 3.7, f32(cell) * 1.9, 0.0);
        let w = cloud3(q * 2.6) * 3.0;
        let vein = pow(1.0 - abs(sin((q.x * 1.3 + q.y * 1.9 + q.z) * 2.6 + w * 2.6)), 9.0);
        let stone = mix(hex(0xB9B7B2u), hex(0xA6A5A3u), cloud3(q * 7.0));
        // Fewer of them in the face, where they would look like dirt.
        let much = select(0.45, 0.14, cell == HEAD || cell == HAIR);
        return plain(mix(stone, hex(0x565E6Au), vein * much) * select(1.0, 0.45, what == LIPS), 0.55);
    }
    switch i32(what) {
        case 3, 9: { return plain(hex(0xF6F2E8u), 0.85); }
        case 4: { return plain(vec3f(0.012), 1.0); }
        case 5: { return plain(hex(0x4A0A18u), 0.5); }
        case 8: { return plain(hex(0x23252Fu), 0.9); }
        // Hair takes a tint too, but a game gives it one of its own.
        default: {}
    }
    // Cast in one piece, with a white sash moulded in.
    let sash = step(abs(p.x * 0.75 + p.y + 0.42), 0.065);
    if cell == TORSO && what == CLOTH && p.y > -0.8 && p.y < -0.02 && sash > 0.5 && n.z > 0.0 {
        return plain(hex(0xF6F2E8u), 0.9);
    }
    return Paint(vec3f(1.0), 0.95, 1.0);
}

fn picture(cell: i32, at: vec2f, aspect: f32) -> vec4f {
    return vec4f(0.0);
}
