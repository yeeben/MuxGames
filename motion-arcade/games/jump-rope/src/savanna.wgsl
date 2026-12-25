// Two giraffes have come to turn the rope, and the meerkats have come to
// watch. Picture 0 is all of them, with nothing where the camera picture
// shows; 1 is a meerkat who could not keep still.

const HIDE = 1.0;
const MANE = 2.0;
const HORN = 3.0;
const EYEBALL = 4.0;
const NOSTRIL = 5.0;
const BAND = 6.0;
const GRASS = 7.0;
const EARTH = 8.0;
const FUR = 9.0;
const PUPIL = 10.0;
const LID = 11.0;
const ROCK = 12.0;
const LIP = 13.0;
const POPCORN = 14.0;
const CUP = 15.0;

// Where the vine is held.
const BITE = vec3f(1.26, 1.2, 0.5);

fn giraffe(p0: vec3f) -> vec2f {
    let left = p0.x < 0.0;
    let p = vec3f(abs(p0.x), p0.y, p0.z) - BITE;
    // The head, long, looking in and a little towards us.
    let h = turn_y(turn_z(p - vec3f(0.17, 0.09, -0.02), select(-0.3, -0.22, left)), -0.45);
    let s = vec3f(h.x, h.y, abs(h.z));
    var d = join(egg(h - vec3f(0.1, 0.06, 0.0), vec3f(0.17, 0.125, 0.115)), egg(h - vec3f(-0.12, -0.02, 0.0), vec3f(0.155, 0.078, 0.082)), 0.09);
    d = join(d, limb(p, vec3f(0.3, 0.16, -0.06), vec3f(0.5, -0.8, -0.1), 0.1, 0.16), 0.08);
    d = join(d, egg(p - vec3f(0.74, -1.12, -0.2), vec3f(0.42, 0.34, 0.32)), 0.18);
    var hit = vec2f(d, HIDE);
    // The mouth, shut on the vine.
    hit = nearer(hit, vec2f(join(egg(h - vec3f(-0.2, -0.04, 0.0), vec3f(0.09, 0.062, 0.079)), egg(h - vec3f(-0.17, -0.085, 0.0), vec3f(0.08, 0.032, 0.06)), 0.01), LIP));
    hit = nearer(hit, vec2f(egg(s - vec3f(-0.235, 0.0, 0.052), vec3f(0.02, 0.011, 0.012)), NOSTRIL));
    // Horns, ears, a mane.
    hit = nearer(hit, vec2f(limb(s, vec3f(0.14, 0.15, 0.045), vec3f(0.17, 0.29, 0.06), 0.022, 0.018), HIDE));
    hit = nearer(hit, vec2f(ball(s - vec3f(0.17, 0.3, 0.06), 0.034), HORN));
    let e = turn_x(s - vec3f(0.19, 0.12, 0.16), -0.95);
    hit = nearer(hit, vec2f(max(egg(e, vec3f(0.05, 0.11, 0.028)), -egg(e - vec3f(-0.03, 0.0, 0.0), vec3f(0.034, 0.085, 0.03))), HIDE));
    let m = p - vec3f(0.62, -0.25, -0.17);
    hit = nearer(hit, vec2f((limb(p, vec3f(0.4, 0.16, -0.1), vec3f(0.66, -0.78, -0.12), 0.05, 0.06) + 0.02 * bumps3(p * 50.0)) * 0.7, MANE));
    // Eyes with long lashes, half shut: this is easy.
    hit = nearer(hit, vec2f(ball(s - vec3f(0.045, 0.085, 0.092), 0.042), EYEBALL));
    hit = nearer(hit, vec2f(egg(s - vec3f(0.025, 0.08, 0.122), vec3f(0.021, 0.023, 0.014)), PUPIL));
    hit = nearer(hit, vec2f(max(ball(s - vec3f(0.045, 0.085, 0.092), 0.047), -(s.y - 0.098) + 0.12 * (s.x - 0.045)), LID));
    for (var i = 0; i < 4; i++) {
        let a = -0.03 + 0.02 * f32(i);
        hit = nearer(hit, vec2f(limb(s, vec3f(0.045 + a, 0.098, 0.132), vec3f(0.035 + a * 1.5, 0.108, 0.165), 0.004, 0.002), NOSTRIL));
    }
    // A sweatband each.
    let b = h - vec3f(0.115, 0.13, 0.0);
    return nearer(hit, vec2f(max(abs(egg(h - vec3f(0.1, 0.06, 0.0), vec3f(0.186, 0.14, 0.13))) - 0.012, abs(turn_z(b, 0.3).x) - 0.032), BAND));
}

fn meerkat(p: vec3f, look: f32) -> vec2f {
    let far = length(p - vec3f(0.0, 0.2, 0.0)) - 0.36;
    if far > 0.2 {
        return vec2f(far, FUR);
    }
    var d = join(egg(p - vec3f(0.0, 0.12, 0.0), vec3f(0.075, 0.17, 0.065)), limb(p, vec3f(0.0, 0.2, 0.0), vec3f(0.0, 0.32, 0.0), 0.05, 0.045), 0.04);
    let h = turn_x(turn_y(p - vec3f(0.0, 0.365, 0.0), look), 0.35);
    let s = vec3f(abs(h.x), h.y, h.z);
    d = join(d, join(egg(h, vec3f(0.068, 0.062, 0.066)), egg(h - vec3f(0.0, -0.014, -0.065), vec3f(0.032, 0.027, 0.045)), 0.02), 0.03);
    d = min(d, ball(s - vec3f(0.062, 0.025, 0.012), 0.022));
    let q = vec3f(abs(p.x), p.y, p.z);
    d = min(d, min(limb(q, vec3f(0.06, 0.2, 0.0), vec3f(0.075, 0.11, -0.05), 0.02, 0.017), limb(q, vec3f(0.075, 0.11, -0.05), vec3f(0.03, 0.12, -0.09), 0.017, 0.014)));
    var hit = vec2f(d, FUR);
    hit = nearer(hit, vec2f(egg(s - vec3f(0.031, 0.012, -0.045), vec3f(0.021, 0.018, 0.022)), HORN));
    hit = nearer(hit, vec2f(ball(s - vec3f(0.031, 0.015, -0.062), 0.0095), PUPIL));
    return nearer(hit, vec2f(ball(h - vec3f(0.0, -0.008, -0.108), 0.012), HORN));
}

// How much smaller than its own picture a meerkat is.
const SMALL = 0.27;

fn map(cell: i32, p: vec3f) -> vec2f {
    if cell == 1 {
        let hit = meerkat(turn_y(p * SMALL + vec3f(0.0, 0.215, 0.0), 2.9), 0.1);
        return vec2f(hit.x / SMALL, hit.y);
    }
    var hit = giraffe(p);
    // Dry ground along the front, with grass.
    let rise = 0.1 + 0.05 * bumps2(p.xz * 2.5) + 0.16 * smoothstep(0.7, 1.5, abs(p.x));
    hit = nearer(hit, vec2f(max((p.y - rise) * 0.7, 1.18 - p.z), EARTH));
    let c = floor(p.xz / vec2f(0.055, 0.075));
    if p.y < 0.6 && p.z > 1.1 && p.z < 1.9 {
        var blades = 0.12;
        for (var i = 0; i < 3; i++) {
            let id = c + vec2f(f32(i) - 1.0, 0.0);
            let at = (id + 0.2 + 0.6 * vec2f(hash2(id), hash2(id + 5.0))) * vec2f(0.055, 0.075);
            let thick = smoothstep(0.25, 1.1, abs(at.x)) * 0.8 + 0.2;
            let tall = (0.1 + 0.3 * hash2(id + 9.0)) * thick;
            if at.y > 1.25 && at.y < 1.75 && hash2(id + 2.0) < 0.35 + 0.6 * thick {
                let y = clamp((p.y - rise) / tall, 0.0, 1.0);
                let lean = (hash2(id + 4.0) - 0.5) * 0.16 * y * y;
                blades = min(blades, length(vec3f(p.x - at.x - lean, p.y - clamp(p.y, 0.0, rise + tall), p.z - at.y)) - 0.0065 * (1.05 - y));
            }
        }
        hit = nearer(hit, vec2f(blades * 0.55, GRASS));
    }
    for (var i = 0; i < 3; i++) {
        let at = array(vec3f(-0.34, 0.1, 1.42), vec3f(-0.13, 0.08, 1.5), vec3f(0.42, 0.1, 1.42))[i];
        // The last has turned round to see who is making that noise.
        hit = nearer(hit, meerkat(turn_y(p - at, array(0.0, 0.0, 2.75)[i]), array(-0.35, 0.3, 0.0)[i]));
    }
    // One of them has brought popcorn.
    let u = p - vec3f(0.4, 0.215, 1.515);
    let bag = cone(u, 0.036, 0.05, 0.05, 0.004);
    hit = nearer(hit, vec2f(bag, CUP));
    return nearer(hit, vec2f(length(u - vec3f(0.0, 0.055, 0.0)) - 0.034 - 0.014 * bumps3(p * 60.0), POPCORN));
}

fn paint(cell: i32, what: f32, at: vec3f, n: vec3f) -> Paint {
    let p = at * select(1.0, SMALL, cell == 1);
    switch i32(what) {
        case 1: {
            // Patches with pale lines between them, smaller up at the head.
            let q = vec3f(abs(p.x), p.y, p.z);
            let near = smoothstep(0.6, 0.1, length(q - BITE - vec3f(0.17, 0.09, 0.0)));
            let u = vec2f(q.x * 0.9 + q.z * 0.8, q.y) * mix(7.0, 11.0, near);
            let cell_of = cells2(u + sign(p.x) * 3.7);
            var gap = 1.0;
            // The line between two patches is where two middles are as near.
            let c0 = floor(u + sign(p.x) * 3.7);
            let e = cells2(u + sign(p.x) * 3.7 + 0.12);
            gap = step(0.001, abs(e.y - cell_of.y));
            let e2 = cells2(u + sign(p.x) * 3.7 - 0.12);
            gap = max(gap, step(0.001, abs(e2.y - cell_of.y)));
            let e3 = cells2(u + sign(p.x) * 3.7 + vec2f(0.12, -0.12));
            gap = max(gap, step(0.001, abs(e3.y - cell_of.y)));
            let brown = mix(hex(0x9A4E1Cu), hex(0xC6762Eu), bumps3(p * 26.0));
            let pale = hex(0xF6DDA8u);
            let face = smoothstep(0.17, 0.1, length(q - BITE - vec3f(0.02, 0.05, 0.05)));
            return plain(mix(brown, pale, max(gap, face)) * (0.88 + 0.2 * bumps3(p * 90.0)), 0.25);
        }
        case 2: {
            return plain(mix(hex(0x6A2F12u), hex(0xA8571Fu), bumps3(p * 60.0)), 0.1);
        }
        case 3: {
            return plain(hex(0x3A2418u), 0.2);
        }
        case 4: {
            return plain(vec3f(0.92), 0.95);
        }
        case 5: {
            return plain(hex(0x2A1712u), 0.4);
        }
        case 6: {
            return plain(mix(select(hex(0x2E7BE8u), hex(0xE8342Eu), p.x < 0.0), vec3f(0.95), step(0.35, abs(fract(p.y * 9.0 + 2.0 * abs(p.x)) - 0.5))) * (0.8 + 0.2 * bumps3(p * 120.0)), 0.0);
        }
        case 7: {
            return plain(mix(hex(0xB5822Eu), hex(0xF2D880u), bumps3(p * vec3f(30.0, 3.0, 30.0))), 0.2);
        }
        case 8: {
            return plain(mix(hex(0xA8622Cu), hex(0xDDA05Au), bumps3(p * 13.0)), 0.05);
        }
        case 9: {
            return plain(mix(hex(0x9A6B3Cu), hex(0xDDB57Eu), bumps3(p * 60.0)), 0.15);
        }
        case 10: {
            return plain(vec3f(0.012), 0.95);
        }
        case 11: {
            return plain(hex(0xD79A52u), 0.2);
        }
        case 13: {
            return plain(mix(hex(0xE8C79Au), hex(0x9A6A50u), smoothstep(0.0, -0.06, p.y - BITE.y - 0.02)), 0.45);
        }
        case 14: {
            return plain(hex(0xFFF3CCu), 0.1);
        }
        case 15: {
            return plain(mix(hex(0xF6F0E4u), hex(0xE23A3Au), step(0.5, fract(atan2(p.x - 0.4, p.z - 1.515) * 1.9))), 0.2);
        }
        default: {
            return plain(hex(0x9A8A78u), 0.1);
        }
    }
}

fn lamps(cell: i32, p: vec3f, n: vec3f, eye: vec3f, color: vec3f, gloss: f32) -> vec3f {
    // The low sun, from behind.
    return lamp(p, n, eye, color, gloss, vec3f(0.0, 0.9, 2.7), hex(0xFFD9A0u) * 1.5, 0.9) + lamp(p, n, eye, color, gloss, vec3f(1.4, 1.9, -0.9), hex(0xFFAA50u) * 1.4, 1.0) + lamp(p, n, eye, color, gloss, vec3f(-1.4, 1.9, -0.9), hex(0xFFAA50u) * 0.8, 1.0);
}

fn behind(cell: i32, way: vec3f, at: vec2f) -> vec4f {
    return vec4f(0.0);
}

fn picture(cell: i32, at: vec2f, aspect: f32) -> vec4f {
    if aspect > 2.0 {
        // On the library card: nearer, on the giraffes' faces.
        return seen(cell, Stage(vec3f(0.0, 1.25, 3.3), vec3f(0.0, 0.98, 0.0), 0.27, vec3f(-0.5, 0.75, 0.9), hex(0xFFDDA8u) * 1.7, hex(0xC6BCE0u) * 0.7, hex(0xC08A50u) * 0.5, 7.0, 8.0, vec3f(0.0), 0.0), at);
    }
    return seen(cell, Stage(vec3f(0.0, 1.25, 3.3), vec3f(0.0, 0.86, 0.0), 0.44, vec3f(-0.5, 0.75, 0.9), hex(0xFFDDA8u) * 1.7, hex(0xC6BCE0u) * 0.7, hex(0xC08A50u) * 0.5, 7.0, 8.0, vec3f(0.0), 0.0), at);
}
