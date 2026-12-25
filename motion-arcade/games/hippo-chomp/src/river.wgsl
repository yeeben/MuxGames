// A watering hole. Picture 0 is the water and what grows round it, with
// nothing where the camera picture shows. 1 and 2 are the top and the bottom
// of a hippo's head, which follow a player's two hands. The hide takes a
// little of the colour it is drawn in, and the bathing cap takes all of it.

const WATER = 1.0;
const PAD = 2.0;
const PETAL = 3.0;
const HEART = 4.0;
const REED = 5.0;
const PLUME = 6.0;
const HIPPO = 7.0;
const EYEBALL = 8.0;
const PUPIL = 9.0;
const TUSK = 10.0;
const GUM = 11.0;
const NOSTRIL = 12.0;
const BIRD = 13.0;
const BEAK = 14.0;
const LEG = 15.0;
const MUD = 16.0;
const TONGUE = 17.0;
const CAP = 18.0;

fn upper(p: vec3f) -> vec2f {
    let s = vec3f(abs(p.x), p.y, p.z);
    // A great square muzzle below, and a small brow with ears above it.
    var d = join(egg(p - vec3f(0.0, 0.28, -0.1), vec3f(0.44, 0.38, 0.4)), block(p - vec3f(0.0, -0.16, 0.12), vec3f(0.62, 0.2, 0.3), 0.18), 0.2);
    d = join(d, ball(s - vec3f(0.36, -0.12, 0.26), 0.27), 0.12);
    d = join(d, ball(s - vec3f(0.27, 0.44, 0.08), 0.13), 0.06);
    d = join(d, egg(turn_z(s - vec3f(0.42, 0.62, -0.1), -0.6), vec3f(0.1, 0.14, 0.05)), 0.03);
    var hit = vec2f(d + 0.008 * bumps3(p * 13.0), HIPPO);
    hit = nearer(hit, vec2f(egg(turn_z(s - vec3f(0.42, 0.63, -0.06), -0.6), vec3f(0.055, 0.085, 0.03)), GUM));
    hit = nearer(hit, vec2f(egg(turn_z(s - vec3f(0.24, 0.0, 0.47), 0.5), vec3f(0.05, 0.085, 0.05)), NOSTRIL));
    hit = nearer(hit, vec2f(ball(s - vec3f(0.27, 0.47, 0.15), 0.105), EYEBALL));
    hit = nearer(hit, vec2f(ball(s - vec3f(0.25, 0.445, 0.235), 0.045), PUPIL));
    // Heavy lids.
    hit = nearer(hit, vec2f(max(ball(s - vec3f(0.27, 0.47, 0.15), 0.122), 0.5 - p.y + 0.12 * (s.x - 0.27)), HIPPO));
    // A bathing cap of the hippo's own.
    hit = nearer(hit, vec2f(max(egg(p - vec3f(0.0, 0.5, -0.1), vec3f(0.36, 0.3, 0.3)), 0.6 - p.y), CAP));
    // Top teeth, hanging from a strip of gum.
    hit = nearer(hit, vec2f(block(p - vec3f(0.0, -0.36, 0.2), vec3f(0.47, 0.05, 0.18), 0.05), GUM));
    hit = nearer(hit, vec2f(limb(s, vec3f(0.42, -0.34, 0.3), vec3f(0.43, -0.53, 0.3), 0.075, 0.055), TUSK));
    return nearer(hit, vec2f(block(s - vec3f(0.12, -0.42, 0.32), vec3f(0.065, 0.075, 0.04), 0.03), TUSK));
}

fn lower(p: vec3f) -> vec2f {
    let s = vec3f(abs(p.x), p.y, p.z);
    var d = join(block(p - vec3f(0.0, -0.18, 0.05), vec3f(0.6, 0.18, 0.36), 0.17), egg(p - vec3f(0.0, -0.4, 0.0), vec3f(0.46, 0.2, 0.34)), 0.1);
    var hit = vec2f(d + 0.008 * bumps3(p * 13.0), HIPPO);
    hit = nearer(hit, vec2f(block(p - vec3f(0.0, 0.0, 0.08), vec3f(0.5, 0.055, 0.3), 0.05), GUM));
    hit = nearer(hit, vec2f(join(egg(p - vec3f(0.0, 0.07, 0.1), vec3f(0.27, 0.075, 0.3)), egg(p - vec3f(0.0, 0.05, 0.34), vec3f(0.22, 0.06, 0.1)), 0.04), TONGUE));
    hit = nearer(hit, vec2f(limb(s, vec3f(0.43, 0.02, 0.3), vec3f(0.46, 0.33, 0.33), 0.085, 0.05), TUSK));
    return nearer(hit, vec2f(limb(s, vec3f(0.29, 0.02, 0.36), vec3f(0.3, 0.13, 0.38), 0.05, 0.035), TUSK));
}

fn flower(p: vec3f) -> vec2f {
    var d = 9.0;
    for (var ringed = 0; ringed < 2; ringed++) {
        let n = array(9.0, 6.0)[ringed];
        let a = atan2(p.z, p.x) + 0.3 * f32(ringed);
        let id = round(a / 6.2831853 * n) / n * 6.2831853 - 0.3 * f32(ringed);
        let q = turn_z(turn_y(p, id), array(-0.45, -0.95)[ringed]);
        d = min(d, egg(q - vec3f(0.085, 0.0, 0.0), vec3f(0.085, 0.014, 0.036)));
    }
    return nearer(vec2f(d * 0.7, PETAL), vec2f(ball(p - vec3f(0.0, 0.03, 0.0), 0.034) + 0.005 * bumps3(p * 90.0), HEART));
}

fn ripples(p: vec2f) -> f32 {
    return 0.006 * sin(p.x * 13.0 + 4.0 * bumps2(p * 3.0)) + 0.012 * bumps2(p * vec2f(5.0, 13.0));
}

fn map(cell: i32, p: vec3f) -> vec2f {
    if cell == 1 {
        return upper(p);
    }
    if cell == 2 {
        return lower(p);
    }
    var hit = vec2f(max((p.y - 0.17 - ripples(p.xz)) * 0.8, 0.98 - p.z), WATER);
    for (var i = 0; i < 6; i++) {
        let at = array(vec3f(-0.5, 0.185, 1.32), vec3f(-0.2, 0.185, 1.5), vec3f(0.36, 0.185, 1.36), vec3f(0.6, 0.185, 1.18), vec3f(-0.84, 0.185, 1.16), vec3f(0.16, 0.185, 1.5))[i];
        let r = array(0.17, 0.12, 0.18, 0.13, 0.13, 0.1)[i];
        let q = turn_y(p - at, f32(i) * 1.9);
        let a = atan2(q.z, q.x);
        let d = length(q.xz);
        let leaf = max(max(d - r, abs(q.y - 0.018 * smoothstep(r * 0.75, r, d)) - 0.005), 0.012 - abs(q.z) - 0.4 * max(-q.x, 0.0) + 0.0 - 0.25 * max(q.x - 0.0, 0.0) * step(abs(a), 0.0));
        let notch = max(leaf, -(max(abs(q.z) - 0.35 * q.x, -q.x)));
        hit = nearer(hit, vec2f(notch * 0.8, PAD));
    }
    hit = nearer(hit, flower(p - vec3f(-0.5, 0.215, 1.32)));
    hit = nearer(hit, flower((p - vec3f(0.38, 0.21, 1.35)) / 0.8) * vec2f(0.8, 1.0));
    // Reeds at each side, with bulrushes.
    if abs(p.x) > 0.7 {
        for (var i = 0; i < 9; i++) {
            let h = f32(i);
            let side = sign(p.x);
            let x = 1.02 + 0.055 * h;
            let q = vec3f(abs(p.x) - x, p.y, p.z - 1.3 - 0.2 * hash1(h + 3.0));
            let tall = 0.65 + 0.75 * hash1(h + 7.0 + side);
            let y = clamp(q.y / tall, 0.0, 1.0);
            let sway = (hash1(h + 2.0 * side) - 0.55) * 0.32 * y * y;
            hit = nearer(hit, vec2f((length(vec3f(q.x - sway, q.y - clamp(q.y, 0.0, tall), q.z)) - 0.013 * (1.1 - 0.8 * y)) * 0.7, REED));
            if i % 3 == 0 {
                hit = nearer(hit, vec2f((length(vec3f(q.x - sway, q.y - clamp(q.y, tall * 0.74, tall * 0.92), q.z)) - 0.027) * 0.7, PLUME));
            }
        }
    }
    // A hippo with only its eyes and nose out, and an egret standing on it.
    let h = p - vec3f(0.02, 0.17, 1.12);
    let s = vec3f(abs(h.x), h.y, h.z);
    var back = join(egg(h, vec3f(0.16, 0.05, 0.12)), ball(s - vec3f(0.085, 0.045, 0.02), 0.038), 0.03);
    back = join(back, egg(turn_z(s - vec3f(0.12, 0.07, -0.05), -0.5), vec3f(0.022, 0.035, 0.012)), 0.01);
    hit = nearer(hit, vec2f(back, HIPPO));
    hit = nearer(hit, vec2f(ball(s - vec3f(0.085, 0.056, 0.045), 0.022), EYEBALL));
    hit = nearer(hit, vec2f(ball(s - vec3f(0.083, 0.054, 0.061), 0.011), PUPIL));
    let e = turn_y(p - vec3f(0.8, 0.17, 1.42), -0.5);
    if length(e - vec3f(0.0, 0.3, 0.0)) < 0.7 {
        var body = egg(turn_z(e - vec3f(0.0, 0.3, 0.0), 0.35), vec3f(0.13, 0.06, 0.055));
        body = join(body, limb(e, vec3f(-0.09, 0.34, 0.0), vec3f(-0.15, 0.45, 0.0), 0.026, 0.018), 0.03);
        body = join(body, limb(e, vec3f(-0.15, 0.45, 0.0), vec3f(-0.1, 0.56, 0.0), 0.018, 0.018), 0.02);
        body = join(body, egg(e - vec3f(-0.12, 0.58, 0.0), vec3f(0.04, 0.027, 0.025)), 0.01);
        hit = nearer(hit, vec2f(body, BIRD));
        hit = nearer(hit, vec2f(limb(e, vec3f(-0.15, 0.578, 0.0), vec3f(-0.25, 0.555, 0.0), 0.01, 0.003), BEAK));
        hit = nearer(hit, vec2f(ball(vec3f(e.x, e.y, abs(e.z)) - vec3f(-0.135, 0.587, 0.022), 0.007), PUPIL));
        hit = nearer(hit, vec2f(min(limb(e, vec3f(0.0, 0.26, 0.015), vec3f(0.0, 0.0, 0.02), 0.007, 0.006), limb(e, vec3f(0.01, 0.26, -0.015), vec3f(0.03, 0.13, -0.02), 0.007, 0.006)), LEG));
    }
    return hit;
}

fn paint(cell: i32, what: f32, p: vec3f, n: vec3f) -> Paint {
    switch i32(what) {
        case 1: {
            return Paint(mix(hex(0x1F6A5Au), hex(0x3FA58Eu), bumps2(p.xz * vec2f(3.0, 9.0))), 0.95, 0.45);
        }
        case 2: {
            let q = p.xz;
            return plain(mix(hex(0x2F8A3Au), hex(0x8FCB4Au), bumps2(q * 26.0)), 0.6);
        }
        case 3: {
            return plain(mix(hex(0xFF7AB0u), hex(0xFFE6F0u), smoothstep(0.0, 0.1, p.y - 0.21)), 0.4);
        }
        case 4: {
            return plain(hex(0xFFC82Au), 0.3);
        }
        case 5: {
            return plain(mix(hex(0x3F7A2Au), hex(0xA8C84Au), clamp(p.y, 0.0, 1.0)), 0.35);
        }
        case 6: {
            return plain(hex(0x7A4320u) * (0.8 + 0.4 * bumps3(p * 90.0)), 0.05);
        }
        case 7: {
            let pink = select(0.0, 1.0, cell > 0) * smoothstep(0.55, 0.2, length(vec2f(p.x, p.y + 0.2)));
            let c = mix(hex(0x8F86A0u), hex(0xE0A6A8u), 0.25 + 0.55 * pink);
            let spots = smoothstep(0.62, 0.75, bumps3(p * 5.0 + 2.0));
            return Paint(mix(c, hex(0x6A6078u), spots * 0.35) * (0.94 + 0.2 * bumps3(p * 26.0)), 0.6, select(0.0, 0.3, cell > 0));
        }
        case 8: {
            return plain(vec3f(0.95), 0.95);
        }
        case 9: {
            return plain(vec3f(0.012), 0.95);
        }
        case 10: {
            return plain(mix(hex(0xFFF9E6u), hex(0xE6CF9Au), bumps3(p * 9.0)), 0.8);
        }
        case 11: {
            return plain(hex(0xD8566Au), 0.75);
        }
        case 12: {
            return plain(hex(0x3A2436u), 0.5);
        }
        case 13: {
            return plain(vec3f(0.96), 0.2);
        }
        case 14: {
            return plain(hex(0xF7A62Au), 0.6);
        }
        case 17: {
            return plain(mix(hex(0xF27A8Cu), hex(0xD84A66u), smoothstep(0.03, 0.0, abs(p.x))), 0.8);
        }
        case 18: {
            // White spots on the player's own colour.
            let q = cells2(vec2f(atan2(p.x, p.z + 0.1) * 3.0, p.y * 9.0));
            return Paint(vec3f(0.97), 0.85, 1.0 - smoothstep(0.3, 0.24, q.x));
        }
        default: {
            return plain(hex(0x2A2020u), 0.4);
        }
    }
}

fn lamps(cell: i32, p: vec3f, n: vec3f, eye: vec3f, color: vec3f, gloss: f32) -> vec3f {
    return lamp(p, n, eye, color, gloss, vec3f(0.4, 1.0, 2.6), hex(0xFFE6B8u) * 0.7, 0.9);
}

fn behind(cell: i32, way: vec3f, at: vec2f) -> vec4f {
    if at.x < 8.0 {
        return vec4f(0.0);
    }
    // The sky and trees that the water shows.
    let up = way.y;
    let trees = smoothstep(0.05, 0.0, up - 0.32 - 0.12 * bumps2(vec2f(way.x * 9.0, 1.0)));
    return vec4f(mix(mix(hex(0xFFF0C8u), hex(0x8CC8F0u), smoothstep(0.2, 0.9, up)), hex(0x2F6A3Au), trees * 0.8), 1.0);
}

fn picture(cell: i32, at: vec2f, aspect: f32) -> vec4f {
    // The library card is wider, and nearer to the water.
    let card = aspect > 2.0;
    let wide = select(0.44, 0.26, card);
    let look = select(0.86, 0.5, card);
    return seen(cell, Stage(vec3f(0.0, 1.25, 3.3), vec3f(0.0, look, 0.0), wide, vec3f(-0.5, 0.85, 0.7), hex(0xFFEEC8u) * 1.8, hex(0xA9D4E8u) * 0.75, hex(0x5A8A5Au) * 0.4, 8.0, 8.0, vec3f(0.0), 0.0), at);
}
