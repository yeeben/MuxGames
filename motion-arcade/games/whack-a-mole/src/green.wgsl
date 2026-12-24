// Whack-a-Mole: moles have dug up the eighteenth green, and mean to finish
// their round. Picture 1 is the croquet mallet; 2 and 3 a mole, looking up
// and just bopped; 4 and 5 the golden one; 6 and 7 the far and near sides of
// the earth round a hole; and 8 a paw on its edge.

const TURF = 1.0;
const SOIL = 2.0;
const FUR = 3.0;
const NOSE = 4.0;
const CLAW = 5.0;
const FANG = 6.0;
const LENS = 7.0;
const RIM = 8.0;
const VISOR = 9.0;
const FLAG = 10.0;
const POLE = 11.0;
const DIMPLE = 12.0;
const PETAL = 13.0;
const HEDGE = 14.0;
const GOLD = 15.0;
const SMOCK = 16.0;
const MALLET = 17.0;
const BAND = 18.0;
const TONGUE = 19.0;
const PUPIL = 20.0;
const HOLLOW = 21.0;

fn lawn(p: vec2f) -> f32 {
    return 0.33 + 0.03 * sin(p.x * 1.7 + 1.0) + 0.03 * bumps2(p * 2.0);
}

// A mole's picture is three times as tall as it is wide, with the face near
// the top: `look.rs` counts on where, and on how wide the mole is. Its body
// goes on down for as far as it comes out of the ground.
const MOLE_SCALE = 0.3;

fn in_mole(p: vec3f) -> vec3f {
    return turn_y(p * MOLE_SCALE - vec3f(0.0, 0.34, 0.0), 0.14);
}

fn mole(p0: vec3f, bopped: bool, golden: bool) -> vec2f {
    let p = in_mole(p0);
    let q = vec3f(abs(p.x), p.y, p.z);
    let trunk = min(egg(p - vec3f(0.0, 0.02, 0.0), vec3f(0.21, 0.4, 0.19)), limb(p, vec3f(0.0, 0.0, 0.0), vec3f(0.0, -2.0, 0.0), 0.2, 0.2));
    var hit = vec2f(join(trunk, egg(p - vec3f(0.0, 0.27, 0.03), vec3f(0.17, 0.165, 0.17)), 0.08) + 0.004 * bumps3(p * vec3f(60.0, 20.0, 60.0)), FUR);
    // A long snout with a pink nose, and cheeks.
    hit = nearer(hit, vec2f(join(hit.x, egg(p - vec3f(0.0, 0.2, 0.17), vec3f(0.085, 0.07, 0.1)), 0.05), FUR));
    hit = nearer(hit, vec2f(egg(p - vec3f(0.0, 0.225, 0.275), vec3f(0.05, 0.04, 0.035)), NOSE));
    hit = nearer(hit, vec2f(block(q - vec3f(0.017, 0.125, 0.235), vec3f(0.015, 0.03, 0.008), 0.006), FANG));
    if bopped {
        // Eyes shut tight, tongue out.
        hit = nearer(hit, vec2f(limb(q, vec3f(0.045, 0.33, 0.19), vec3f(0.105, 0.36, 0.165), 0.01, 0.01), PUPIL));
        hit = nearer(hit, vec2f(limb(q, vec3f(0.045, 0.33, 0.19), vec3f(0.105, 0.305, 0.17), 0.01, 0.01), PUPIL));
        hit = nearer(hit, vec2f(egg(p - vec3f(0.03, 0.09, 0.24), vec3f(0.03, 0.05, 0.02)), TONGUE));
    } else {
        // Spectacles, thick ones.
        let g = q - vec3f(0.075, 0.32, 0.195);
        hit = nearer(hit, vec2f(egg(g, vec3f(0.058, 0.058, 0.02)), LENS));
        hit = nearer(hit, vec2f(ring(turn_x(g, 1.5708), 0.06, 0.01), RIM));
        hit = nearer(hit, vec2f(egg(g - vec3f(-0.012, 0.005, 0.02), vec3f(0.02, 0.024, 0.008)), PUPIL));
        hit = nearer(hit, vec2f(limb(q, vec3f(0.0, 0.33, 0.21), vec3f(0.02, 0.33, 0.21), 0.009, 0.009), RIM));
    }
    // What it wears on its head slips when it is bopped.
    let h = turn_z(turn_x(p - vec3f(0.0, 0.4, 0.02), -0.12), select(0.0, 0.3, bopped));
    if golden {
        // A crown, on the one worth most.
        let a = atan2(h.z, h.x);
        let tall = 0.045 + 0.05 * abs(fract(a / 6.2831853 * 7.0) - 0.5) * 2.0;
        hit = nearer(hit, vec2f(max(abs(length(h.xz) - 0.125 - 0.15 * h.y) - 0.01, max(h.y - tall, -h.y - 0.02)) * 0.6, GOLD));
        hit = nearer(hit, vec2f(ball(vec3f(h.x, h.y - 0.02, h.z - 0.13), 0.02), NOSE));
    } else {
        // A sun visor.
        hit = nearer(hit, vec2f(max(abs(length(h.xz) - 0.155) - 0.012, abs(h.y) - 0.035), VISOR));
        let b = h - vec3f(0.0, -0.02 - 0.35 * max(h.z - 0.14, 0.0), 0.14);
        hit = nearer(hit, vec2f(max(length(b.xz * vec2f(0.95, 0.8)) - 0.135, abs(b.y) - 0.008) * 0.8, VISOR));
    }
    // A knitted jumper, as long as it needs to be.
    let wool = min(egg(p, vec3f(0.222, 0.41, 0.203)), limb(p, vec3f(0.0, 0.0, 0.0), vec3f(0.0, -2.0, 0.0), 0.213, 0.213));
    let jumper = max(wool, p.y - 0.12 + 0.5 * max(0.09 - q.x, 0.0) * step(0.0, p.z));
    hit = nearer(hit, vec2f(jumper, SMOCK));
    return vec2f(hit.x * 0.85 / MOLE_SCALE, hit.y);
}

// The earth thrown up round a hole, tipped towards you.
fn mound(p: vec3f, front: bool) -> vec2f {
    let q = turn_x(p, 0.5);
    let lump = 0.17 + 0.13 * bumps3(q * 4.3 + 7.0) + 0.05 * bumps3(q * 13.0);
    let heap_of = length(vec2f(length(q.xz) - 0.68, q.y * 1.1)) - lump;
    if front {
        return vec2f(max(heap_of, -q.z) * 0.7, SOIL);
    }
    return nearer(vec2f(max(heap_of, q.z - 0.02) * 0.7, SOIL), vec2f(drum(q + vec3f(0.0, 0.06, 0.0), 0.64, 0.02, 0.0), HOLLOW));
}

fn paw(p: vec3f) -> vec2f {
    let q = p / 8.6;
    var hit = vec2f(egg(q - vec3f(0.0, 0.03, 0.0), vec3f(0.075, 0.055, 0.065)), NOSE);
    for (var k = 0; k < 4; k++) {
        let a = -0.045 + 0.03 * f32(k);
        hit = nearer(hit, vec2f(limb(q, vec3f(a, 0.02, 0.05), vec3f(a * 1.4, -0.06, 0.08), 0.014, 0.005), CLAW));
    }
    return vec2f(hit.x * 8.6 * 0.9, hit.y);
}

fn map(cell: i32, p: vec3f) -> vec2f {
    switch cell {
        case 1: {
            // Seen from the side, handle down to the right.
            let q = turn_z(p, 0.55);
            var hit = vec2f(drum(turn_z(q - vec3f(0.0, 0.42, 0.0), 1.5708), 0.27, 0.5, 0.03), MALLET);
            let b = q - vec3f(0.0, 0.42, 0.0);
            hit = nearer(hit, vec2f(drum(turn_z(vec3f(abs(b.x) - 0.38, b.yz), 1.5708), 0.28, 0.035, 0.012), BAND));
            hit = nearer(hit, vec2f(limb(q, vec3f(0.0, 0.3, 0.0), vec3f(0.0, -0.92, 0.0), 0.06, 0.055), POLE));
            return nearer(hit, vec2f(limb(q, vec3f(0.0, -0.6, 0.0), vec3f(0.0, -0.93, 0.0), 0.075, 0.08) + 0.006 * sin(q.y * 60.0 + 2.0 * atan2(q.z, q.x)), RIM));
        }
        case 2, 3, 4, 5: {
            return mole(p, cell % 2 == 1, cell > 3);
        }
        case 6, 7: {
            return mound(p, cell == 7);
        }
        case 8: {
            return paw(p);
        }
        default: {}
    }
    var hit = vec2f(max((p.y - lawn(p.xz) - 0.004 * bumps2(p.xz * 90.0)) * 0.8, 0.75 - p.z), TURF);
    // A clipped hedge at each side, the flag, a ball, and daisies.
    let h = vec3f(abs(p.x) - 1.86, p.y - 0.62, p.z - 0.92);
    hit = nearer(hit, vec2f((block(h, vec3f(0.24, 0.5, 0.26), 0.08) + 0.05 * bumps3(p * 16.0)) * 0.7, HEDGE));
    hit = nearer(hit, vec2f((ball(h - vec3f(0.0, 0.66, 0.0), 0.24) + 0.05 * bumps3(p * 16.0)) * 0.7, HEDGE));
    let f = p - vec3f(0.36, 0.3, 0.95);
    hit = nearer(hit, vec2f(limb(f, vec3f(0.0), vec3f(0.0, 1.1, 0.0), 0.011, 0.01), POLE));
    let wave = f - vec3f(0.17, 0.96, 0.03 * sin(f.x * 19.0));
    hit = nearer(hit, vec2f(max(block(wave, vec3f(0.17, 0.12, 0.006), 0.003), abs(wave.y) - 0.12 + 0.25 * (wave.x + 0.17)) * 0.8, FLAG));
    hit = nearer(hit, vec2f(ball(p - vec3f(0.33, 0.42, 1.62), 0.055), DIMPLE));
    hit = nearer(hit, vec2f(ball(p - vec3f(-0.55, 0.43, 1.7), 0.055), DIMPLE));
    let c = floor(p.xz / 0.2);
    if hash2(c) > 0.72 && p.y < 0.6 && p.z > 0.9 {
        let at = (c + 0.3 + 0.4 * vec2f(hash2(c + 3.0), hash2(c + 7.0))) * 0.2;
        let d = p - vec3f(at.x, lawn(at) + 0.045, at.y);
        let a = atan2(d.z, d.x);
        hit = nearer(hit, vec2f(length(vec2f(max(length(d.xz) - 0.02 - 0.012 * abs(sin(a * 4.0)), 0.0), d.y)) * 0.6 - 0.004, PETAL));
    }
    return vec2f(select(hit.x, min(hit.x, 0.12), p.y < 0.55), hit.y);
}

fn paint(cell: i32, what: f32, p: vec3f, n: vec3f) -> Paint {
    switch i32(what) {
        case 1: {
            let mown = step(0.5, fract((p.x + p.z * 0.5) * 1.6));
            let blades = bumps2(p.xz * vec2f(140.0, 60.0));
            return plain(mix(hex(0x3B8A2Au), hex(0x63B53Au), 0.45 * mown + 0.55 * blades), 0.15);
        }
        case 2: {
            return plain(mix(hex(0x3A2214u), hex(0x8A5A34u), bumps3(p * select(24.0, 8.0, cell > 5))), 0.05);
        }
        case 3: {
            let c = select(hex(0x80563Au), hex(0xE0A02Cu), cell > 3);
            return plain(c * (0.65 + 0.75 * bumps3(p * vec3f(27.0, 7.8, 27.0))), 0.35);
        }
        case 4: {
            return plain(hex(0xF08A92u), 0.7);
        }
        case 5, 6: {
            return plain(hex(0xF7EEDCu), 0.6);
        }
        case 7: {
            return plain(hex(0xF2FAFFu), 0.95);
        }
        case 8: {
            return plain(hex(0x23262Eu), 0.75);
        }
        case 9: {
            // A visor to match its jumper.
            return Paint(vec3f(0.95), 0.3, 1.0);
        }
        case 10: {
            return plain(hex(0xE8342Eu), 0.15);
        }
        case 11: {
            return plain(select(hex(0xF6F2E6u), wood(p.yx * vec2f(1.2, 2.0), hex(0x9A6230u), hex(0xE0AE70u)), cell == 1), 0.45);
        }
        case 12: {
            let c = cells2(vec2f(atan2(p.x - 0.33, p.z - 1.62), p.y * 18.0) * 3.0);
            return plain(vec3f(0.92) * (0.8 + 0.2 * smoothstep(0.1, 0.4, c.x)), 0.7);
        }
        case 13: {
            let at = (floor(p.xz / 0.2) + 0.3 + 0.4 * vec2f(hash2(floor(p.xz / 0.2) + 3.0), hash2(floor(p.xz / 0.2) + 7.0))) * 0.2;
            return plain(mix(hex(0xF7B51Eu), vec3f(0.96), step(0.012, length(p.xz - at))), 0.1);
        }
        case 14: {
            return plain(mix(hex(0x1F5A24u), hex(0x5C9E3Au), bumps3(p * 26.0)), 0.15);
        }
        case 15: {
            return plain(hex(0xF4BC32u), 0.95);
        }
        case 16: {
            // Argyle: cream, and diamonds in the colour the mole is drawn with.
            let q = in_mole(p);
            let u = vec2f(atan2(q.x, q.z) * 2.2, q.y * 6.5);
            let k = step(1.0, abs(fract(u.x) - 0.5) * 2.0 + abs(fract(u.y) - 0.5) * 2.0);
            let knit = 0.86 + 0.14 * sin(q.y * 170.0);
            return Paint(mix(vec3f(0.95), hex(0xF7EFDCu), k) * knit, 0.0, 1.0 - k);
        }
        case 17: {
            return plain(wood(p.xy * 1.4, hex(0x8E2A1Eu), hex(0xD9583Eu)), 0.75);
        }
        case 18: {
            return plain(hex(0xF4C64Au), 0.95);
        }
        case 21: {
            // Darker the deeper it is.
            return plain(hex(0x140A05u), 0.0);
        }
        case 19: {
            return plain(hex(0xE8506Au), 0.7);
        }
        default: {
            return plain(vec3f(0.015), 0.9);
        }
    }
}

fn lamps(cell: i32, p: vec3f, n: vec3f, eye: vec3f, color: vec3f, gloss: f32) -> vec3f {
    return vec3f(0.0);
}

fn behind(cell: i32, way: vec3f, at: vec2f) -> vec4f {
    return vec4f(0.0);
}

fn picture(cell: i32, at: vec2f, aspect: f32) -> vec4f {
    return seen(cell, Stage(vec3f(0.0, 1.25, 3.3), vec3f(0.0, 0.86, 0.0), 0.44, vec3f(-0.25, 0.75, 1.0), hex(0xFFEBC4u) * 2.0, hex(0xA9CBEFu) * 1.05, hex(0x9AAA6Au) * 0.6, 6.0, 8.0, vec3f(0.0), 0.0), at);
}
