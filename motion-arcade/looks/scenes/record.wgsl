// Dance Routine: a stage that is a giant record player. Toy dancers, each
// holding a pose, ride the groove round to the needle, and reach it on the
// beat. The camera picture is on the big screen behind them.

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
const MARK = 12.0;
const HOLDER = 13.0;
const PHONES = 14.0;
const SHADES = 15.0;
const KNOB = 16.0;
const STAND = 17.0;
const CURTAIN = 18.0;
const TUBE_TWO = 19.0;
// And 90 on for the dancers.
const TOY = 90.0;

const SPIN = vec3f(0.0, 0.0, -0.75);
const ORBIT = 2.05;

fn toy_at(i: i32) -> vec4f {
    // How far round from the needle, and which way they face.
    let a = array(0.0, 0.6, 1.22, -2.45)[i];
    return vec4f(SPIN + vec3f(sin(a) * ORBIT, 0.09, cos(a) * ORBIT), -a * 0.55);
}

fn toy(i: i32) -> Kid {
    let at = toy_at(i);
    let size = array(0.8, 0.68, 0.62, 0.6)[i];
    var k = standing(at.xyz + vec3f(0.0, 0.93 * size, 0.0), size, 0);
    k.turn = at.w;
    k.mouth = 0.2;
    if i == 0 {
        k.lean = 0.14;
        k.tilt = 0.1;
        k.hand_l = vec3f(-0.62, 0.12, 0.12);
        k.elbow_l = vec3f(-0.48, 0.3, 0.0);
        k.hand_r = vec3f(0.5, 1.02, 0.1);
        k.elbow_r = vec3f(0.47, 0.66, 0.0);
        k.foot_l = vec3f(-0.42, -0.84, 0.05);
        k.knee_l = vec3f(-0.3, -0.43, 0.08);
        k.foot_r = vec3f(0.24, -0.86, 0.05);
        k.knee_r = vec3f(0.23, -0.42, 0.14);
    } else if i == 1 {
        k.hand_l = vec3f(-0.42, 0.98, 0.08);
        k.elbow_l = vec3f(-0.46, 0.64, 0.0);
        k.hand_r = vec3f(0.42, 0.98, 0.08);
        k.elbow_r = vec3f(0.46, 0.64, 0.0);
        k.foot_r = vec3f(0.36, -0.82, 0.05);
        k.knee_r = vec3f(0.27, -0.43, 0.08);
    } else if i == 2 {
        k.hand_l = vec3f(-0.74, 0.46, 0.05);
        k.elbow_l = vec3f(-0.49, 0.45, 0.0);
        k.hand_r = vec3f(0.46, 0.76, 0.12);
        k.elbow_r = vec3f(0.52, 0.42, 0.0);
        k.lean = -0.12;
    } else {
        k.hand_l = vec3f(-0.32, 0.06, 0.22);
        k.elbow_l = vec3f(-0.52, 0.2, 0.0);
        k.hand_r = vec3f(0.32, 0.06, 0.22);
        k.elbow_r = vec3f(0.52, 0.2, 0.0);
    }
    return k;
}

fn dancer(p: vec3f, i: i32) -> vec2f {
    let k = toy(i);
    let far = length((p - k.at) / k.size - vec3f(0.0, 0.1, 0.0)) - 1.75;
    if far > 0.4 {
        return vec2f(far * k.size, TOY);
    }
    let base = TOY + f32(i);
    let body = kid(p, k);
    // One piece of shiny vinyl, but for the shoes, the eyes and the mouth.
    var hit = vec2f(body.x, base);
    if body.y == SHOE || body.y == KID_EYE || body.y == MOUTH || body.y == TOOTH {
        hit.y = body.y;
    }
    let q0 = turn_y((p - k.at) / k.size, k.turn);
    let q = turn_z(q0, k.lean * smoothstep(-0.2, 0.35, q0.y));
    let h = turn_z(q - vec3f(0.0, 0.92, 0.0), k.tilt);
    // A smooth helmet of hair, headphones, and dark glasses.
    let s = vec3f(abs(h.x), h.y, h.z);
    var cap = max(egg(h - vec3f(0.0, 0.03, -0.03), vec3f(0.315, 0.325, 0.31)), 0.06 - h.y - 0.3 * max(-h.z, 0.0));
    hit = nearer(hit, vec2f(cap * k.size, base + 0.5));
    hit = nearer(hit, vec2f(drum(turn_z(s - vec3f(0.31, -0.02, 0.0), 1.5708), 0.12, 0.05, 0.035) * k.size, PHONES));
    hit = nearer(hit, vec2f(max(abs(length(h.xy) - 0.35) - 0.022, max(abs(h.z) - 0.035, 0.03 - h.y)) * k.size * 0.9, PHONES));
    if i % 2 == 0 {
        hit = nearer(hit, vec2f(egg(s - vec3f(0.105, 0.035, 0.24), vec3f(0.09, 0.06, 0.03)) * k.size, SHADES));
        hit = nearer(hit, vec2f(limb(s, vec3f(0.0, 0.045, 0.255), vec3f(0.27, 0.045, 0.12), 0.012, 0.012) * k.size, SHADES));
    }
    // The round stand it was sold on.
    let f = p - toy_at(i).xyz;
    return nearer(hit, vec2f(drum(f - vec3f(0.0, 0.02, 0.0), 0.36, 0.022, 0.012), STAND));
}

fn map(cell: i32, p: vec3f) -> vec2f {
    let d = p - SPIN;
    let r = length(d.xz);
    var hit = vec2f(max(abs(p.y - 0.045) - 0.02, r - 2.92) * 0.9, GROOVE);
    hit = nearer(hit, vec2f(max(abs(p.y - 0.05) - 0.022, r - 0.95), LABEL));
    hit = nearer(hit, vec2f(limb(d, vec3f(0.0), vec3f(0.0, 0.2, 0.0), 0.05, 0.045), CHROME));
    // The platter's edge has a row of dots, as they do.
    let a = atan2(d.x, d.z);
    hit = nearer(hit, vec2f(max(abs(p.y + 0.03) - 0.07, r - 3.02), PLATTER));
    hit = nearer(hit, vec2f(block(p - vec3f(0.0, -0.32, -0.6), vec3f(4.6, 0.2, 3.35), 0.12), DECK));
    // The arm comes over from the right, to a needle just past the mark.
    let hinge = vec3f(3.55, 0.42, -1.5);
    let elbow = vec3f(2.65, 0.44, 0.85);
    let tip = vec3f(0.72, 0.2, 1.42);
    var arm = join(limb(p, hinge, elbow, 0.05, 0.045), limb(p, elbow, tip, 0.045, 0.04), 0.06);
    hit = nearer(hit, vec2f(arm, CHROME));
    hit = nearer(hit, vec2f(min(drum(p - vec3f(3.55, 0.2, -1.5), 0.3, 0.24, 0.05), drum(turn_x(p - vec3f(3.62, 0.42, -1.86), 1.5708), 0.17, 0.12, 0.03)), CHROME));
    let along = normalize(tip - elbow);
    let t = p - tip;
    let u = vec3f(dot(t, vec3f(along.x, 0.0, along.z)), t.y, dot(t, vec3f(-along.z, 0.0, along.x)));
    hit = nearer(hit, vec2f(block(u - vec3f(0.06, -0.02, 0.0), vec3f(0.17, 0.05, 0.08), 0.025), HOLDER));
    hit = nearer(hit, vec2f(limb(u, vec3f(0.18, -0.05, 0.0), vec3f(0.24, -0.13, 0.0), 0.03, 0.006), CHROME));
    for (var i = 0; i < 4; i++) {
        hit = nearer(hit, dancer(p, i));
    }
    // The mark: a ring of light round the one who is on it.
    let m = p - toy_at(0).xyz;
    hit = nearer(hit, vec2f(ring(m, 0.5, 0.022), MARK));
    // The big screen, with a tube of light round it, and speakers.
    let s = p - vec3f(0.0, 2.3, -4.6);
    let half = vec2f(2.6, 1.625);
    hit = nearer(hit, vec2f(block(s, vec3f(half + 0.1, 0.08), 0.03), BEZEL));
    hit = nearer(hit, vec2f(block(s - vec3f(0.0, 0.0, 0.03), vec3f(half, 0.07), 0.0), SCREEN));
    let o = abs(s.xy) - half - 0.17;
    hit = nearer(hit, vec2f(length(vec2f(length(max(o, vec2f(-0.12)) + 0.12) - 0.12 + min(max(o.x, o.y), 0.0), s.z - 0.05)) - 0.03, TUBE));
    for (var i = 0; i < 2; i++) {
        let side = f32(i) * 2.0 - 1.0;
        let c = turn_y(p - vec3f(4.35 * side, 1.45, -3.7), 0.4 * side);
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
    if what >= TOY {
        let i = i32(what - TOY);
        let hair = fract(what) > 0.25;
        let coat = array(hex(0xFFC21Eu), hex(0xFF4F9Eu), hex(0x2FC6F0u), hex(0x8ADB3Cu))[i];
        let k = toy(i);
        let q = turn_y((p - k.at) / k.size, k.turn);
        if hair {
            return Paint(array(hex(0xE8342Eu), hex(0x6A2AD0u), hex(0xF7F3E6u), hex(0xFF7A1Eu))[i], 0.95, 0.08);
        }
        // A stripe down each side and a belt, moulded in.
        let belt = step(abs(q.y - 0.02), 0.045) * step(abs(q.x), 0.3);
        let sash = step(abs(fract((q.x * 0.8 + q.y) * 2.2) - 0.5), 0.1) * step(0.08, q.y) * step(q.y, 0.56) * step(abs(q.x), 0.26);
        return Paint(mix(coat, vec3f(0.96), max(belt, sash)), 0.95, 0.08);
    }
    switch i32(what) {
        case 1: {
            // Fine rings, and the fans of light a record throws back.
            let q = p.xz - SPIN.xz;
            let r = length(q);
            let a = atan2(q.x, q.y);
            let rings = 0.6 + 0.4 * sin(r * 190.0);
            let track = smoothstep(0.02, 0.0, abs(r - ORBIT + 0.46)) + smoothstep(0.02, 0.0, abs(r - ORBIT - 0.44));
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
            let a = atan2(q.y, q.x) / 6.2831853;
            var c = mix(hex(0xFF7A2Eu), hex(0xFFC23Au), step(0.5, fract(a * 12.0)));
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
            let c = vec2f(p.x, p.y);
            return plain(hex(0x2A2A34u), 0.35);
        }
        case 12: {
            return plain(hex(0xFFE27Au), 4.2);
        }
        case 13: {
            return plain(hex(0xE8342Eu), 0.9);
        }
        case 14: {
            return plain(hex(0x20222Cu), 0.85);
        }
        case 15: {
            return Paint(vec3f(0.02), 0.95, 0.25);
        }
        case 17: {
            return plain(vec3f(0.95), 0.7);
        }
        case 18: {
            return plain(mix(hex(0x2A0E4Au), hex(0x5A1E8Au), 0.5 + 0.5 * n.x), 0.2);
        }
        case 63: {
            return plain(vec3f(0.96), 0.8);
        }
        case 64: {
            return plain(vec3f(0.015), 0.95);
        }
        default: {
            return plain(hex(0x5A1020u), 0.5);
        }
    }
}

fn lamps(cell: i32, p: vec3f, n: vec3f, eye: vec3f, color: vec3f, gloss: f32) -> vec3f {
    let at = toy_at(0).xyz;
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
    let s = Stage(vec3f(0.0, 2.25, 6.0), vec3f(0.0, 1.32, 0.0), 0.42, vec3f(-0.3, 1.0, 0.7), hex(0xFFE9D6u) * 0.35, hex(0x6A5AC0u) * 0.4, hex(0x5A2A6Au) * 0.35, 6.0, 20.0, vec3f(0.0), 0.0);
    let hit = march(cell, s.eye, look_along(s, at), s.far);
    if hit.y == SCREEN {
        // Rows of lamps, faintly, and the camera picture through them.
        let q = fract(at * 190.0) - 0.5;
        return vec4f(vec3f(0.05, 0.0, 0.1), 0.1 + 0.12 * smoothstep(0.3, 0.5, max(abs(q.x), abs(q.y))));
    }
    return seen(cell, s, at);
}
