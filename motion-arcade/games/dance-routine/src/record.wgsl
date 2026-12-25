// A stage that is a giant record player, with the camera picture on the big
// screen behind it. The dancers who ride the record, the label that turns
// under them and the ring that they stop in are put on it as it is drawn: see
// `look.rs`, which has to agree with this on where everything is.

const GROOVE = 1.0;
const LABEL = 2.0;
const PLATTER = 3.0;
const DECK = 4.0;
const CHROME = 5.0;
const SHELL = 6.0;
const TUBE = 7.0;
const SCREEN = 8.0;
const BEZEL = 9.0;
const CONE_ = 10.0;
const CABINET = 11.0;
const HOLDER = 13.0;
const CURTAIN = 18.0;

const SPIN = vec3f(0.0, 0.0, -0.75);
const ORBIT = 2.2;
// The middle of the big screen, half its size, and how far it leans forward,
// which is enough to face the camera squarely.
const BIG = vec3f(0.0, 2.116, -4.473);
const HALF = vec2f(3.164, 1.977);
const LEAN = -0.1538;

fn map(cell: i32, p: vec3f) -> vec2f {
    let d = p - SPIN;
    let r = length(d.xz);
    var hit = vec2f(max(abs(p.y - 0.045) - 0.02, r - 3.0) * 0.9, GROOVE);
    hit = nearer(hit, vec2f(max(abs(p.y - 0.05) - 0.022, r - 0.95), LABEL));
    hit = nearer(hit, vec2f(limb(d, vec3f(0.0), vec3f(0.0, 0.2, 0.0), 0.05, 0.045), CHROME));
    hit = nearer(hit, vec2f(max(abs(p.y + 0.03) - 0.07, r - 3.1), PLATTER));
    hit = nearer(hit, vec2f(block(p - vec3f(0.0, -0.32, -0.6), vec3f(4.6, 0.2, 3.35), 0.12), DECK));
    // The arm, with its needle in the first groove, outside the dancers.
    let hinge = vec3f(3.75, 0.42, -1.6);
    let elbow = vec3f(3.6, 0.46, 0.15);
    let tip = vec3f(2.36, 0.2, 0.82);
    var arm = join(limb(p, hinge, elbow, 0.05, 0.045), limb(p, elbow, tip, 0.045, 0.04), 0.06);
    hit = nearer(hit, vec2f(arm, CHROME));
    hit = nearer(hit, vec2f(min(drum(p - vec3f(3.75, 0.2, -1.6), 0.3, 0.24, 0.05), drum(turn_x(p - vec3f(3.8, 0.42, -1.96), 1.5708), 0.17, 0.12, 0.03)), CHROME));
    let along = normalize(tip - elbow);
    let t = p - tip;
    let u = vec3f(dot(t, vec3f(along.x, 0.0, along.z)), t.y, dot(t, vec3f(-along.z, 0.0, along.x)));
    hit = nearer(hit, vec2f(block(u - vec3f(0.06, -0.02, 0.0), vec3f(0.17, 0.05, 0.08), 0.025), HOLDER));
    hit = nearer(hit, vec2f(limb(u, vec3f(0.18, -0.05, 0.0), vec3f(0.24, -0.13, 0.0), 0.03, 0.006), CHROME));
    // The big screen, with a tube of light round it, and speakers.
    let s = turn_x(p - BIG, LEAN);
    hit = nearer(hit, vec2f(block(s, vec3f(HALF + 0.1, 0.08), 0.03), BEZEL));
    hit = nearer(hit, vec2f(block(s - vec3f(0.0, 0.0, 0.03), vec3f(HALF, 0.07), 0.0), SCREEN));
    let o = abs(s.xy) - HALF - 0.17;
    hit = nearer(hit, vec2f(length(vec2f(length(max(o, vec2f(-0.12)) + 0.12) - 0.12 + min(max(o.x, o.y), 0.0), s.z - 0.05)) - 0.03, TUBE));
    for (var i = 0; i < 2; i++) {
        let side = f32(i) * 2.0 - 1.0;
        let c = turn_y(p - vec3f(4.55 * side, 1.45, -3.7), 0.4 * side);
        hit = nearer(hit, vec2f(block(c, vec3f(0.78, 1.85, 0.5), 0.06), CABINET));
        for (var k = 0; k < 2; k++) {
            let q = c - vec3f(0.0, array(-0.75, 0.85)[k], 0.5);
            let big = array(0.62, 0.46)[k];
            let w = length(q.xy);
            hit = nearer(hit, vec2f((length(vec2f(w - big, q.z)) - 0.05), CHROME));
            hit = nearer(hit, vec2f(max(abs(q.z + 0.12 - 0.22 * w / big + 0.13 * smoothstep(0.24, 0.0, w)) - 0.02, w - big) * 0.8, CONE_));
        }
    }
    // Folds of curtain behind everything.
    return nearer(hit, vec2f((p.z + 5.3 + 0.14 * sin(p.x * 5.0) + 0.05 * sin(p.x * 13.0)) * 0.7, CURTAIN));
}

fn paint(cell: i32, what: f32, p: vec3f, n: vec3f) -> Paint {
    switch i32(what) {
        case 1: {
            // Fine rings, and the fans of light a record throws back.
            let q = p.xz - SPIN.xz;
            let r = length(q);
            let a = atan2(q.x, q.y);
            let rings = 0.6 + 0.4 * sin(r * 190.0);
            let track = smoothstep(0.02, 0.0, abs(r - ORBIT + 0.46)) + smoothstep(0.02, 0.0, abs(r - ORBIT - 0.46));
            let fan = pow(abs(cos(a - 0.7)), 26.0) + pow(abs(cos(a + 0.95)), 34.0) * 0.8;
            let sheen = film(0.7 * r + 0.4 * a) * fan * 0.42 * rings;
            // The path the dancers ride glows a little.
            let ride = smoothstep(0.44, 0.38, abs(r - ORBIT)) * (0.35 + 0.65 * smoothstep(2.4, 0.0, abs(a - 0.6)));
            let c = vec3f(0.022) * rings + sheen + ride * hex(0xB03AFFu) * 0.12;
            return Paint(c + track * hex(0xFF9AE0u) * 0.5, 0.95, 0.16);
        }
        case 2: {
            let q = p.xz - SPIN.xz;
            let r = length(q);
            // The darker stripes turn, so they are drawn over this.
            var c = hex(0xFFC23Au);
            c = mix(c, hex(0xFFF3DAu), step(r, 0.62));
            c = mix(c, hex(0xE8347Au), step(r, 0.52) - step(r, 0.45));
            return plain(c, 0.35);
        }
        case 3: {
            let q = p - SPIN;
            let a = atan2(q.x, q.z) / 6.2831853 * 120.0;
            let dot_ = smoothstep(0.38, 0.3, length(vec2f(fract(a) - 0.5, (p.y + 0.03) * 7.6)));
            return Paint(mix(hex(0x8E949Eu), hex(0x1C1E24u), dot_), 0.9, 0.25);
        }
        case 4: {
            return plain(wood(vec2f(p.z * 1.0 + p.y * 2.0, p.x * 0.35), hex(0x4A2412u), hex(0xA85E2Eu)), 0.8);
        }
        case 5: {
            return Paint(hex(0xA8B0BCu), 0.95, 0.5);
        }
        case 7: {
            return plain(hex(0xFF4FA8u), 4.0);
        }
        case 9, 11: {
            return plain(hex(0x17151Fu), 0.6);
        }
        case 10: {
            return plain(hex(0x2A2A34u), 0.35);
        }
        case 13: {
            return plain(hex(0xE8342Eu), 0.9);
        }
        case 18: {
            return plain(mix(hex(0x2A0E4Au), hex(0x5A1E8Au), 0.5 + 0.5 * n.x), 0.2);
        }
        default: {
            return plain(hex(0x5A1020u), 0.5);
        }
    }
}

fn lamps(cell: i32, p: vec3f, n: vec3f, eye: vec3f, color: vec3f, gloss: f32) -> vec3f {
    let at = SPIN + vec3f(0.0, 0.09, ORBIT);
    var c = lamp(p, n, eye, color, gloss, at + vec3f(-0.7, 2.6, 1.3), hex(0xFFF0CCu) * 2.6, 1.2);
    c += lamp(p, n, eye, color, gloss, vec3f(-3.4, 2.2, 0.4), hex(0xFF3FA0u) * 2.2, 1.7);
    c += lamp(p, n, eye, color, gloss, vec3f(3.6, 2.6, 0.2), hex(0x35B8FFu) * 2.2, 1.7);
    c += lamp(p, n, eye, color, gloss, vec3f(0.0, 3.0, -3.6), hex(0xC48AFFu) * 1.4, 1.5);
    return c + lamp(p, n, eye, color, gloss, at + vec3f(0.0, 0.12, 0.62), hex(0xFFC84Au) * 0.9, 0.4);
}

fn behind(cell: i32, way: vec3f, at: vec2f) -> vec4f {
    return vec4f(hex(0x1A0A2Eu) + hex(0xFF4FA8u) * 0.8 * exp(-pow((way.y - 0.5) * 5.0, 2.0)), 1.0);
}

fn picture(cell: i32, at: vec2f, aspect: f32) -> vec4f {
    var s = Stage(vec3f(0.0, 2.25, 6.0), vec3f(0.0, 1.32, 0.0), 0.42, vec3f(-0.3, 1.0, 0.7), hex(0xFFE9D6u) * 0.35, hex(0x6A5AC0u) * 0.4, hex(0x5A2A6Au) * 0.35, 6.0, 20.0, vec3f(0.0), 0.0);
    let card = aspect > 2.0;
    if card {
        // The library card is wider, and nearer to the record.
        s.at = vec3f(0.0, 0.62, 0.0);
        s.wide = 0.25;
    }
    let hit = march(cell, s.eye, look_along(s, at), s.far);
    if hit.y == SCREEN {
        if card {
            return vec4f(mix(hex(0x7A2AC0u), hex(0x1E6AB8u), 0.5 + 0.5 * at.x / aspect) * 0.6, 1.0);
        }
        // Rows of lamps, faintly, and the camera picture through them.
        let q = fract(at * 190.0) - 0.5;
        return vec4f(vec3f(0.05, 0.0, 0.1), 0.05 + 0.1 * smoothstep(0.3, 0.5, max(abs(q.x), abs(q.y))));
    }
    return seen(cell, s, at);
}
