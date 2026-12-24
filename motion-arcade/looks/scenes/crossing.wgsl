// Red Light Green Light: a street crossing in the rain, and a traffic light
// that has its eye on you.

const ROAD = 1.0;
const HOUSING = 2.0;
const VISOR = 3.0;
const RED = 4.0;
const DARK_AMBER = 5.0;
const DARK_GREEN = 6.0;
const EYEBALL = 7.0;
const PUPIL = 8.0;
const GLOVE = 9.0;
const SLEEVE = 10.0;
const POLE = 11.0;
const KERB = 12.0;
const WHISTLE = 13.0;
const CONE_ = 14.0;
const CONE_BAND = 15.0;
const LID = 16.0;
const CAP = 17.0;
const PIGEON = 18.0;
const BEAK = 19.0;
const BUTTON = 20.0;
const BOLLARD = 21.0;

const POST = vec3f(1.2, 0.0, 0.82);

fn glove(p: vec3f) -> f32 {
    // A big white glove, palm out: stop.
    var d = block(p, vec3f(0.095, 0.1, 0.035), 0.035);
    for (var i = 0; i < 4; i++) {
        let x = -0.075 + 0.05 * f32(i);
        let tall = array(0.12, 0.155, 0.15, 0.115)[i];
        d = join(d, limb(p, vec3f(x, 0.08, 0.0), vec3f(x * 1.25, 0.1 + tall, 0.0), 0.027, 0.026), 0.014);
    }
    d = join(d, limb(p, vec3f(0.07, -0.05, 0.0), vec3f(0.175, 0.05, 0.01), 0.032, 0.029), 0.02);
    return min(d, ring(p - vec3f(0.0, -0.115, 0.0), 0.07, 0.03));
}

fn map(cell: i32, p: vec3f) -> vec2f {
    // Wet road along the front, with a kerb behind it.
    var hit = vec2f(max(p.y - 0.1 - 0.0007 * bumps2(p.xz * vec2f(7.0, 16.0)), 0.72 - p.z), ROAD);
    hit = nearer(hit, vec2f(block(p - vec3f(0.0, 0.11, 0.72), vec3f(3.0, 0.055, 0.07), 0.02), KERB));
    // The traffic light.
    let t = turn_z(p - POST, 0.035);
    hit = nearer(hit, vec2f(limb(t, vec3f(0.0, 0.0, 0.0), vec3f(0.0, 0.75, 0.0), 0.05, 0.05), POLE));
    hit = nearer(hit, vec2f(cone(t - vec3f(0.0, 0.16, 0.0), 0.1, 0.055, 0.07, 0.02), POLE));
    let b = t - vec3f(0.0, 1.16, 0.0);
    hit = nearer(hit, vec2f(block(b, vec3f(0.235, 0.5, 0.13), 0.09), HOUSING));
    hit = nearer(hit, vec2f(block(b + vec3f(0.0, 0.0, 0.1), vec3f(0.3, 0.56, 0.02), 0.06), VISOR));
    for (var i = 0; i < 3; i++) {
        let l = b - vec3f(0.0, 0.31 - 0.31 * f32(i), 0.12);
        hit = nearer(hit, vec2f(egg(l, vec3f(0.128, 0.128, 0.055)), RED + f32(i)));
        // A hood over each lamp.
        let r = length(l.xy);
        hit = nearer(hit, vec2f(max(max(abs(r - 0.146) - 0.008, abs(l.z - 0.06) - 0.1 + 0.4 * max(-l.y, 0.0)), -l.y - 0.05) * 0.8, VISOR));
    }
    // It has eyes in its red lamp, and they are on somebody.
    let e = b - vec3f(0.0, 0.32, 0.165);
    let s = vec3f(abs(e.x), e.y, e.z);
    hit = nearer(hit, vec2f(egg(s - vec3f(0.052, 0.0, 0.0), vec3f(0.047, 0.058, 0.032)), EYEBALL));
    hit = nearer(hit, vec2f(ball(e - vec3f(0.052 * sign(e.x) - 0.02, -0.012, 0.025), 0.019), PUPIL));
    hit = nearer(hit, vec2f(max(egg(s - vec3f(0.052, 0.0, 0.0), vec3f(0.052, 0.064, 0.037)), 0.022 - e.y + 0.5 * (s.x - 0.05)), LID));
    // A whistle in the amber one, a cap on top, and arms in striped sleeves.
    let w = b - vec3f(0.0, 0.0, 0.215);
    hit = nearer(hit, vec2f(min(drum(turn_z(w, 1.5708), 0.045, 0.028, 0.01), block(w - vec3f(-0.0, 0.028, 0.04), vec3f(0.028, 0.016, 0.05), 0.006)), WHISTLE));
    let c = turn_z(b - vec3f(0.0, 0.57, 0.0), -0.09);
    hit = nearer(hit, vec2f(drum(c, 0.17, 0.05, 0.02), CAP));
    hit = nearer(hit, vec2f(egg(c - vec3f(0.0, 0.085, 0.0), vec3f(0.24, 0.065, 0.22)), CAP));
    hit = nearer(hit, vec2f(egg(c - vec3f(0.0, -0.045, 0.16), vec3f(0.15, 0.018, 0.12)), PUPIL));
    hit = nearer(hit, vec2f(ball(c - vec3f(0.0, 0.015, 0.175), 0.032), WHISTLE));
    let hand = vec3f(-0.52, 0.06, 0.3);
    hit = nearer(hit, vec2f(join(limb(b, vec3f(-0.23, -0.12, 0.0), vec3f(-0.44, -0.34, 0.14), 0.05, 0.048), limb(b, vec3f(-0.44, -0.34, 0.14), hand - vec3f(0.0, 0.14, 0.0), 0.048, 0.055), 0.03), SLEEVE));
    hit = nearer(hit, vec2f(glove(turn_z((b - hand) / 1.12, 0.12)) * 1.12, GLOVE));
    hit = nearer(hit, vec2f(join(limb(b, vec3f(0.23, -0.12, 0.0), vec3f(0.36, -0.36, 0.1), 0.05, 0.048), limb(b, vec3f(0.36, -0.36, 0.1), vec3f(0.22, -0.46, 0.17), 0.048, 0.05), 0.03), SLEEVE));
    hit = nearer(hit, vec2f(ball(b - vec3f(0.2, -0.47, 0.19), 0.075), GLOVE));
    // Cones, a button to press, and a pigeon stopped in its tracks.
    for (var i = 0; i < 3; i++) {
        let at = array(vec3f(-1.22, 0.1, 1.3), vec3f(-1.36, 0.1, 0.95), vec3f(0.74, 0.1, 1.62))[i];
        let q = p - at;
        hit = nearer(hit, vec2f(min(cone(q - vec3f(0.0, 0.17, 0.0), 0.085, 0.022, 0.15, 0.01), block(q - vec3f(0.0, 0.014, 0.0), vec3f(0.12, 0.014, 0.12), 0.012)), CONE_));
    }
    let g = turn_y(p - vec3f(-0.62, 0.11, 1.55), 0.5);
    let k = vec3f(g.x, g.y, abs(g.z));
    var bird = join(egg(turn_z(g - vec3f(0.0, 0.12, 0.0), 0.15), vec3f(0.1, 0.065, 0.06)), ball(g - vec3f(0.085, 0.22, 0.0), 0.038), 0.05);
    bird = join(bird, egg(g - vec3f(-0.13, 0.11, 0.0), vec3f(0.07, 0.014, 0.03)), 0.02);
    hit = nearer(hit, vec2f(bird, PIGEON));
    hit = nearer(hit, vec2f(limb(g, vec3f(0.115, 0.215, 0.0), vec3f(0.155, 0.208, 0.0), 0.009, 0.003), BEAK));
    hit = nearer(hit, vec2f(min(limb(g, vec3f(0.02, 0.07, 0.02), vec3f(0.02, 0.0, 0.02), 0.006, 0.006), limb(g, vec3f(0.02, 0.07, -0.02), vec3f(0.08, 0.05, -0.02), 0.006, 0.006)), BEAK));
    return nearer(hit, vec2f(ball(k - vec3f(0.096, 0.232, 0.028), 0.0125), EYEBALL));
}

fn paint(cell: i32, what: f32, p: vec3f, n: vec3f) -> Paint {
    switch i32(what) {
        case 1: {
            let puddle = smoothstep(0.42, 0.6, cloud2(p.xz * 1.7 + 2.0));
            let stripe = step(0.5, fract(p.x * 1.55 + 0.25)) * step(0.86, p.z) * smoothstep(0.2, 0.4, bumps2(p.xz * 34.0) + 0.25);
            let c = mix(hex(0x20222Cu) * (0.8 + 0.35 * bumps2(p.xz * 70.0)), hex(0xE6E8EEu), stripe);
            return Paint(c, 0.95, mix(0.3, 0.62, puddle) * mix(1.0, 0.45, stripe));
        }
        case 2: {
            return plain(hex(0xF2B61Eu) * (0.92 + 0.1 * bumps3(p * 26.0)), 0.75);
        }
        case 3: {
            return plain(hex(0x14161Cu), 0.6);
        }
        case 4: {
            let q = abs(fract(p.xy * 34.0) - 0.5);
            return plain(hex(0xFF2A1Eu) * (0.8 + 0.5 * step(max(q.x, q.y), 0.4)), 5.0);
        }
        case 5: {
            return plain(hex(0x5A3A08u), 0.9);
        }
        case 6: {
            return plain(hex(0x0C3E22u), 0.9);
        }
        case 7: {
            return plain(vec3f(1.0), 1.7);
        }
        case 8: {
            return plain(vec3f(0.012), 0.9);
        }
        case 16: {
            return plain(hex(0x9A1410u), 1.6);
        }
        case 9: {
            return plain(vec3f(0.95), 0.35);
        }
        case 10: {
            return plain(mix(hex(0x1C2A5Au), hex(0xF7F3E6u), step(0.62, fract((p.y - 0.4 * p.x) * 11.0))), 0.2);
        }
        case 11, 21: {
            return plain(hex(0x343A46u), 0.8);
        }
        case 12: {
            return Paint(hex(0x8E929Cu) * (0.8 + 0.3 * bumps3(p * 40.0)), 0.6, 0.1);
        }
        case 13: {
            return plain(hex(0xF4C84Au), 0.95);
        }
        case 14: {
            let y = p.y - 0.1;
            return plain(mix(hex(0xF2561Eu), vec3f(0.95), step(abs(abs(y - 0.18) - 0.045), 0.024)), 0.6);
        }
        case 17: {
            return plain(mix(hex(0x1C2A5Au), hex(0xE8342Eu), step(abs(p.y - POST.y - 1.73), 0.022)), 0.3);
        }
        case 18: {
            return plain(mix(hex(0x767F92u), mix(hex(0x3FA08Au), hex(0x9A5AB0u), bumps3(p * 26.0)), smoothstep(0.26, 0.3, p.y) * smoothstep(0.36, 0.32, p.y)), 0.4);
        }
        default: {
            return plain(hex(0xF2934Au), 0.4);
        }
    }
}

fn lamps(cell: i32, p: vec3f, n: vec3f, eye: vec3f, color: vec3f, gloss: f32) -> vec3f {
    let red = POST + vec3f(-0.02, 1.4, 0.55);
    return lamp(p, n, eye, color, gloss, red, hex(0xFF2A20u) * 2.4, 0.5) + lamp(p, n, eye, color, gloss, vec3f(-1.9, 1.3, 1.6), hex(0x3FA8FFu) * 1.7, 0.8) + lamp(p, n, eye, color, gloss, vec3f(0.2, 1.4, 2.8), hex(0xFFE0C8u) * 1.6, 0.9);
}

fn behind(cell: i32, way: vec3f, at: vec2f) -> vec4f {
    if at.x < 8.0 {
        return vec4f(0.0);
    }
    // Signs and windows, smeared by the wet.
    let round_ = atan2(way.x, -way.z);
    var c = hex(0x1A1430u);
    let id = floor(round_ * 13.0);
    let h = hash1(id + 3.0);
    let sign_ = array(hex(0xFF3F7Au), hex(0x35C8F0u), hex(0xFFB44Au), hex(0xB05AFFu))[i32(hash1(id) * 3.99)];
    c += sign_ * 1.1 * smoothstep(0.5, 0.1, abs(fract(round_ * 13.0) - 0.5)) * step(0.35, h) * smoothstep(0.7, 0.2, way.y);
    c += hex(0xFF2A20u) * 2.2 * exp(-pow((round_ - 0.36) * 9.0, 2.0)) * smoothstep(0.9, 0.2, way.y);
    return vec4f(c, 1.0);
}

fn picture(cell: i32, at: vec2f, aspect: f32) -> vec4f {
    return seen(cell, Stage(vec3f(0.0, 1.25, 3.3), vec3f(0.0, 0.86, 0.0), 0.44, vec3f(-0.5, 0.9, 0.8), hex(0xC8D4FFu) * 0.5, hex(0x5A6AB8u) * 0.5, hex(0x4A2A4Au) * 0.35, 6.0, 8.0, vec3f(0.0), 0.0), at);
}
