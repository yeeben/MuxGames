// The stand-in for the camera picture: a living room, and children made of
// clay. `SCENE` picks who is there and what they are doing.

const FLOOR = 1.0;
const WALL = 2.0;
const SOFA = 3.0;
const RUG = 4.0;
const FRAME = 5.0;
const PICTURE = 6.0;
const SHADE = 7.0;
const LEAF = 8.0;
const POT = 9.0;
const TRIM = 10.0;
const PANE = 11.0;
const CURTAIN = 12.0;
const BOOK = 13.0;
const OAK = 14.0;
const CUSHION = 15.0;

fn arms(k0: Kid, lh: vec3f, le: vec3f, rh: vec3f, re: vec3f) -> Kid {
    var k = k0;
    k.hand_l = lh;
    k.elbow_l = le;
    k.hand_r = rh;
    k.elbow_r = re;
    return k;
}

fn legs(k0: Kid, lf: vec3f, lk: vec3f, rf: vec3f, rk: vec3f) -> Kid {
    var k = k0;
    k.foot_l = lf;
    k.knee_l = lk;
    k.foot_r = rf;
    k.knee_r = rk;
    return k;
}

fn jumping(k0: Kid) -> Kid {
    return legs(k0, vec3f(-0.22, -0.66, -0.2), vec3f(-0.2, -0.36, 0.16), vec3f(0.22, -0.66, -0.2), vec3f(0.2, -0.36, 0.16));
}

fn people() -> i32 {
    switch SCENE {
        case 3, 8, 9: {
            return 2;
        }
        case 7, 10, 14, 15, 16: {
            return 3;
        }
        case 17: {
            return 4;
        }
        default: {
            return 1;
        }
    }
}

fn person(i: i32) -> Kid {
    let side = f32(i);
    var k = standing(vec3f(0.0, 0.55, 0.0), 0.62, i);
    switch SCENE {
        case 1: {
            // A sweep up and across.
            k.at.x = -0.12;
            k.lean = 0.12;
            k.mouth = 0.7;
            return arms(k, vec3f(-0.45, 0.02, 0.25), vec3f(-0.45, 0.25, 0.05), vec3f(0.72, 0.82, 0.2), vec3f(0.52, 0.5, 0.15));
        }
        case 2: {
            k.at.x = 0.12;
            k.mouth = 0.5;
            k.tilt = -0.1;
            return arms(k, vec3f(-0.62, 0.66, 0.25), vec3f(-0.5, 0.35, 0.15), vec3f(0.42, 0.0, 0.2), vec3f(0.43, 0.24, 0.0));
        }
        case 3: {
            k.at.x = -0.85 + 1.7 * side;
            k.mouth = 0.55;
            let up = vec3f(0.34, 0.92, 0.25);
            let bend = vec3f(0.45, 0.58, 0.12);
            if i == 0 {
                return arms(k, up * vec3f(-1.0, 1.0, 1.0), bend * vec3f(-1.0, 1.0, 1.0), vec3f(0.52, 0.7, 0.3), vec3f(0.48, 0.4, 0.1));
            }
            return arms(k, vec3f(-0.52, 0.7, 0.3), vec3f(-0.48, 0.4, 0.1), up, bend);
        }
        case 4: {
            k.at.x = 0.1;
            k.mouth = 0.45;
            return arms(k, vec3f(-0.42, -0.02, 0.2), vec3f(-0.42, 0.2, 0.0), vec3f(0.5, 0.36, 0.45), vec3f(0.42, 0.18, 0.2));
        }
        case 5: {
            k.mouth = 0.5;
            k = legs(k, vec3f(-0.34, -0.84, 0.05), vec3f(-0.3, -0.42, 0.12), vec3f(0.34, -0.84, 0.05), vec3f(0.3, -0.42, 0.12));
            return arms(k, vec3f(-0.6, 0.7, 0.3), vec3f(-0.52, 0.4, 0.15), vec3f(0.66, 0.52, 0.3), vec3f(0.52, 0.3, 0.15));
        }
        case 6: {
            k.at.x = -0.5;
            k.mouth = 0.8;
            return arms(k, vec3f(-0.45, 0.02, 0.2), vec3f(-0.44, 0.22, 0.0), vec3f(0.5, 0.95, 0.2), vec3f(0.5, 0.6, 0.12));
        }
        case 7: {
            // On one leg with arms out: two of them have it.
            k.at.x = -1.35 + 1.05 * side;
            k.at.z = -0.25;
            if i == 2 {
                k.lean = -0.16;
                k.mouth = 0.6;
                k = legs(k, vec3f(-0.16, -0.86, 0.05), vec3f(-0.14, -0.44, 0.03), vec3f(0.3, -0.8, 0.0), vec3f(0.24, -0.4, 0.1));
                return arms(k, vec3f(-0.62, 0.3, 0.1), vec3f(-0.45, 0.4, 0.0), vec3f(0.6, 0.72, 0.1), vec3f(0.46, 0.52, 0.0));
            }
            k = legs(k, vec3f(-0.07, -0.88, 0.05), vec3f(-0.09, -0.45, 0.03), vec3f(0.12, -0.42, 0.1), vec3f(0.36, -0.2, 0.26));
            return arms(k, vec3f(-0.74, 0.46, 0.0), vec3f(-0.49, 0.45, 0.0), vec3f(0.74, 0.46, 0.0), vec3f(0.49, 0.45, 0.0));
        }
        case 8: {
            if i == 0 {
                // Down under the log.
                k.at = vec3f(-0.75, 0.3, 0.1);
                k.mouth = 0.65;
                k = legs(k, vec3f(-0.3, -0.48, 0.05), vec3f(-0.36, -0.12, 0.3), vec3f(0.3, -0.48, 0.05), vec3f(0.36, -0.12, 0.3));
                return arms(k, vec3f(-0.3, 0.72, 0.3), vec3f(-0.5, 0.42, 0.15), vec3f(0.3, 0.72, 0.3), vec3f(0.5, 0.42, 0.15));
            }
            k.at.x = 0.72;
            k.lean = 0.3;
            k.tilt = -0.2;
            k.mouth = 0.9;
            k = legs(k, vec3f(-0.5, -0.82, 0.0), vec3f(-0.3, -0.45, 0.08), vec3f(0.22, -0.88, 0.05), vec3f(0.24, -0.44, 0.1));
            return arms(k, vec3f(-0.6, 0.7, 0.1), vec3f(-0.48, 0.5, 0.0), vec3f(0.7, 0.35, 0.1), vec3f(0.5, 0.3, 0.05));
        }
        case 9: {
            k.at = vec3f(-0.6 + 1.2 * side, 0.4, 1.3);
            k.size = 0.66;
            k.mouth = 1.35;
            k.tilt = 0.16 - 0.32 * side;
            return k;
        }
        case 10: {
            k.at = vec3f(-0.95 + 0.95 * side, 0.55, 0.0);
            k.mouth = 0.6;
            if i != 1 {
                k = jumping(k);
                k.at.y = 0.76;
                return arms(k, vec3f(-0.6, 0.42, 0.1), vec3f(-0.46, 0.22, 0.0), vec3f(0.6, 0.42, 0.1), vec3f(0.46, 0.22, 0.0));
            }
            k = jumping(k);
            k.at.y = 0.72;
            return arms(k, vec3f(-0.46, 0.9, 0.1), vec3f(-0.44, 0.6, 0.0), vec3f(0.46, 0.9, 0.1), vec3f(0.44, 0.6, 0.0));
        }
        case 14: {
            // Running on the spot.
            k.at.x = -0.95 + 0.95 * side;
            k.mouth = 0.55;
            let s = select(1.0, -1.0, i == 1);
            k = legs(k, vec3f(-0.14, -0.88 + 0.36 * max(s, 0.0), 0.05 - 0.2 * max(s, 0.0)), vec3f(-0.14, -0.45 + 0.12 * max(s, 0.0), 0.04 + 0.26 * max(s, 0.0)), vec3f(0.14, -0.88 + 0.36 * max(-s, 0.0), 0.05 - 0.2 * max(-s, 0.0)), vec3f(0.14, -0.45 + 0.12 * max(-s, 0.0), 0.04 + 0.26 * max(-s, 0.0)));
            return arms(k, vec3f(-0.36, 0.3 + 0.18 * s, 0.34), vec3f(-0.42, 0.14, 0.02), vec3f(0.36, 0.3 - 0.18 * s, 0.34), vec3f(0.42, 0.14, 0.02));
        }
        case 15: {
            // Arms out to one side as the jaws of a hippo.
            k.at.x = -1.15 + 1.15 * side;
            k.mouth = 0.6;
            let wide = array(0.34, 0.1, 0.4)[i];
            return arms(k, vec3f(0.42, 0.42 + wide, 0.42), vec3f(0.05, 0.4 + 0.6 * wide, 0.34), vec3f(0.62, 0.36 - wide, 0.4), vec3f(0.42, 0.3 - 0.5 * wide, 0.2));
        }
        case 16: {
            // Stopped dead, however they were.
            k.at.x = -1.3 + 0.88 * side;
            if i == 0 {
                k.lean = -0.18;
                k.mouth = 0.5;
                return arms(k, vec3f(-0.6, 0.75, 0.1), vec3f(-0.5, 0.45, 0.0), vec3f(0.62, 0.05, 0.1), vec3f(0.48, 0.25, 0.0));
            }
            if i == 1 {
                k.at.y = 0.5;
                k.lean = 0.2;
                k.mouth = 1.0;
                k = legs(k, vec3f(-0.34, -0.8, 0.05), vec3f(-0.34, -0.38, 0.14), vec3f(0.3, -0.8, 0.05), vec3f(0.32, -0.38, 0.14));
                return arms(k, vec3f(-0.66, 0.3, 0.2), vec3f(-0.5, 0.42, 0.0), vec3f(0.6, 0.86, 0.1), vec3f(0.5, 0.55, 0.0));
            }
            k = legs(k, vec3f(-0.1, -0.88, 0.05), vec3f(-0.1, -0.45, 0.03), vec3f(0.42, -0.62, -0.12), vec3f(0.26, -0.36, 0.14));
            k.mouth = 0.05;
            return arms(k, vec3f(-0.3, 1.0, 0.1), vec3f(-0.44, 0.65, 0.0), vec3f(0.3, 1.0, 0.1), vec3f(0.44, 0.65, 0.0));
        }
        case 17: {
            k.at.x = -1.45 + 0.97 * side;
            k.mouth = 0.6;
            k.lean = select(0.12, -0.12, i % 2 == 0);
            let hit = arms(k, vec3f(-0.62, 0.1, 0.1), vec3f(-0.47, 0.27, 0.0), vec3f(0.5, 0.96, 0.1), vec3f(0.46, 0.62, 0.0));
            if i == 2 {
                return arms(k, vec3f(-0.6, 0.3, 0.1), vec3f(-0.47, 0.3, 0.0), vec3f(0.62, 0.7, 0.1), vec3f(0.48, 0.5, 0.0));
            }
            return legs(hit, vec3f(-0.38, -0.84, 0.05), vec3f(-0.28, -0.44, 0.08), vec3f(0.24, -0.86, 0.05), vec3f(0.22, -0.43, 0.12));
        }
        default: {
            k.mouth = 0.55;
            return arms(k, vec3f(-0.36, 0.5, 0.4), vec3f(-0.44, 0.24, 0.12), vec3f(0.36, 0.74, 0.3), vec3f(0.46, 0.42, 0.12));
        }
    }
}

fn map(cell: i32, p: vec3f) -> vec2f {
    var hit = vec2f(p.y, FLOOR);
    hit = nearer(hit, vec2f(p.z + 2.6, WALL));
    hit = nearer(hit, vec2f(max(3.7 - abs(p.x), p.y - 2.75), WALL));
    hit = nearer(hit, vec2f(block(p - vec3f(0.0, 0.07, -2.58), vec3f(3.7, 0.08, 0.03), 0.01), TRIM));
    hit = nearer(hit, vec2f(drum(p - vec3f(0.0, 0.0, 0.1), 1.55, 0.02, 0.015) + 0.004 * bumps2(p.xz * 60.0), RUG));
    // A sofa against the wall, with cushions.
    let s = p - vec3f(-0.55, 0.0, -2.0);
    if length(s) < 2.2 {
        var sofa = block(s - vec3f(0.0, 0.3, 0.0), vec3f(1.15, 0.2, 0.42), 0.08);
        sofa = min(sofa, block(s - vec3f(0.0, 0.62, -0.38), vec3f(1.15, 0.36, 0.16), 0.12));
        let end = vec3f(abs(s.x) - 1.2, s.y, s.z);
        sofa = min(sofa, block(end - vec3f(0.0, 0.42, 0.0), vec3f(0.15, 0.3, 0.45), 0.12));
        let seat = vec3f(abs(s.x) - 0.54, s.y, s.z);
        sofa = min(sofa, block(seat - vec3f(0.0, 0.54, 0.05), vec3f(0.52, 0.1, 0.38), 0.07));
        hit = nearer(hit, vec2f(sofa, SOFA));
        hit = nearer(hit, vec2f(block(turn_z(turn_x(s - vec3f(0.78, 0.8, -0.1), -0.3), 0.3), vec3f(0.22, 0.22, 0.08), 0.08), CUSHION));
    }
    // A lamp.
    let l = p - vec3f(1.25, 0.0, -2.15);
    hit = nearer(hit, vec2f(min(limb(l, vec3f(0.0), vec3f(0.0, 1.5, 0.0), 0.018, 0.018), drum(l, 0.17, 0.025, 0.01)), FRAME));
    hit = nearer(hit, vec2f(max(abs(cone(l - vec3f(0.0, 1.6, 0.0), 0.27, 0.17, 0.17, 0.0)) - 0.008, abs(l.y - 1.6) - 0.165), SHADE));
    // A plant.
    let t = p - vec3f(2.35, 0.0, -1.75);
    if length(t - vec3f(0.0, 0.6, 0.0)) < 1.3 {
        hit = nearer(hit, vec2f(cone(t - vec3f(0.0, 0.2, 0.0), 0.16, 0.22, 0.2, 0.03), POT));
        var leaves = 9.0;
        for (var i = 0; i < 11; i++) {
            let a = f32(i) * 2.4;
            let up = 0.55 + 0.6 * hash1(f32(i));
            let q = turn_y(t - vec3f(0.0, 0.4, 0.0), a);
            let bend = q - vec3f(0.0, up * 0.9 - 0.9 * (q.x - 0.25) * (q.x - 0.25), 0.0);
            leaves = min(leaves, max(egg(bend - vec3f(0.27, 0.0, 0.0), vec3f(0.27, 0.05, 0.09)), -q.x) * 0.6);
            leaves = min(leaves, limb(q, vec3f(0.0), vec3f(0.04, up * 0.88, 0.0), 0.012, 0.01));
        }
        hit = nearer(hit, vec2f(leaves, LEAF));
    }
    // Pictures on the wall, and a window with curtains.
    let w = p - vec3f(0.0, 0.0, -2.58);
    for (var i = 0; i < 3; i++) {
        let at = array(vec3f(0.35, 1.65, 0.0), vec3f(0.35, 1.18, 0.0), vec3f(2.2, 1.72, 0.0))[i];
        let half = array(vec2f(0.2, 0.17), vec2f(0.2, 0.17), vec2f(0.3, 0.38))[i];
        hit = nearer(hit, vec2f(block(w - at, vec3f(half, 0.02), 0.006), FRAME));
        hit = nearer(hit, vec2f(block(w - at - vec3f(0.0, 0.0, 0.008), vec3f(half - 0.03, 0.02), 0.002), PICTURE));
    }
    let g = w - vec3f(-1.75, 1.55, 0.0);
    hit = nearer(hit, vec2f(block(g, vec3f(0.62, 0.62, 0.03), 0.01), TRIM));
    hit = nearer(hit, vec2f(block(vec3f(abs(g.x) - 0.29, abs(g.y) - 0.29, g.z - 0.012), vec3f(0.26, 0.26, 0.03), 0.002), PANE));
    let folds = 0.03 * sin(g.x * 42.0);
    hit = nearer(hit, vec2f(block(vec3f(abs(g.x) - 0.78, g.y + 0.1, g.z - 0.07 - folds), vec3f(0.17, 0.85, 0.02), 0.02) * 0.6, CURTAIN));
    // A bookcase.
    let b = p - vec3f(3.1, 0.0, -2.3);
    if length(b - vec3f(0.0, 1.0, 0.0)) < 1.8 {
        let box = block(b - vec3f(0.0, 0.95, 0.0), vec3f(0.42, 0.97, 0.18), 0.01);
        hit = nearer(hit, vec2f(max(box, -block(vec3f(b.x, (fract(b.y / 0.42) - 0.5) * 0.42, b.z - 0.1), vec3f(0.38, 0.18, 0.22), 0.0)), OAK));
        let n = floor(b.x / 0.055);
        let tall = 0.1 + 0.06 * hash2(vec2f(n, floor(b.y / 0.42)));
        let books = max(block(vec3f((fract(b.x / 0.055) - 0.5) * 0.055, (fract(b.y / 0.42)) * 0.42 - 0.03 - tall, b.z), vec3f(0.023, tall, 0.12), 0.004) * 0.6, block(b - vec3f(0.0, 0.93, 0.0), vec3f(0.37, 0.93, 0.15), 0.0));
        hit = nearer(hit, vec2f(books, BOOK));
    }
    for (var i = 0; i < people(); i++) {
        hit = nearer(hit, kid(p, person(i)));
    }
    return hit;
}

// Which of them is at `p`.
fn whose(p: vec3f) -> i32 {
    var best = 9.0;
    var who = 0;
    for (var i = 0; i < people(); i++) {
        let k = person(i);
        let d = abs(kid(p, k).x);
        if d < best {
            best = d;
            who = k.who;
        }
    }
    return who;
}

fn paint(cell: i32, what: f32, p: vec3f, n: vec3f) -> Paint {
    if what >= SKIN {
        return kid_paint(what, p, n, whose(p));
    }
    switch i32(what) {
        case 1: {
            let b = planks(p.xz, 0.16, 1.7);
            let c = wood(vec2f(p.z * 1.4, p.x * 0.7 + b.x * 9.0), hex(0x7A4B28u), hex(0xBE8A55u)) * (0.8 + 0.35 * b.x);
            return plain(c * (1.0 - 0.6 * b.y), 0.45);
        }
        case 2: {
            return plain(mix(hex(0xB9C6C4u), hex(0xC9D3CFu), bumps2(p.xy * 3.0)), 0.05);
        }
        case 3: {
            return plain(hex(0x3F6E78u) * (0.85 + 0.2 * bumps3(p * 70.0)), 0.05);
        }
        case 4: {
            let r = length(p.xz - vec2f(0.0, 0.1));
            return plain(mix(hex(0xE9DDC7u), hex(0xC96B4Au), step(0.5, fract(r * 2.6))) * (0.82 + 0.25 * bumps2(p.xz * 60.0)), 0.0);
        }
        case 5: {
            return plain(hex(0x3A3330u), 0.4);
        }
        case 6: {
            let c = cells2(p.xy * 4.0);
            return plain(mix(hex(0xF0E6D2u), array(hex(0xE58B4Au), hex(0x3E7C94u), hex(0xE2B93Bu))[i32(c.y * 2.99)], step(0.2, c.y) * smoothstep(0.42, 0.38, c.x)), 0.5);
        }
        case 7: {
            return plain(hex(0xFFD79Au), 2.1);
        }
        case 8: {
            return plain(mix(hex(0x2B5E2Au), hex(0x5F9A45u), bumps3(p * 9.0)), 0.4);
        }
        case 9: {
            return plain(hex(0xD98A5Cu), 0.15);
        }
        case 10: {
            return plain(hex(0xF1EEE6u), 0.3);
        }
        case 11: {
            let up = (p.y - 0.95) / 1.2;
            var c = mix(hex(0xDDEFF7u), hex(0x8EC5E6u), up);
            c = mix(c, hex(0x5E8F4Eu), smoothstep(0.32, 0.3, up + 0.12 * bumps2(p.xy * 5.0)));
            return plain(c, 2.0);
        }
        case 12: {
            return plain(hex(0xE8C9A0u), 0.05);
        }
        case 13: {
            let h = hash2(vec2f(floor((p.x - 3.1) / 0.055), floor(p.y / 0.42) + 3.0));
            return plain(array(hex(0xB5483Au), hex(0x2F6B7Fu), hex(0xD8A640u), hex(0x6A4C7Du), hex(0xE6DCC8u))[i32(h * 4.99)], 0.2);
        }
        case 14: {
            return plain(wood(p.xy * 1.5, hex(0x8B5A33u), hex(0xC4905Cu)), 0.25);
        }
        default: {
            return plain(mix(hex(0xE8A13Cu), hex(0xF4D9A0u), step(0.5, fract((p.x + p.y) * 7.0))), 0.05);
        }
    }
}

fn lamps(cell: i32, p: vec3f, n: vec3f, eye: vec3f, color: vec3f, gloss: f32) -> vec3f {
    return lamp(p, n, eye, color, gloss, vec3f(1.25, 1.75, -1.7), hex(0xFFC27Au) * 0.7, 1.0);
}

fn behind(cell: i32, way: vec3f, at: vec2f) -> vec4f {
    return vec4f(0.3, 0.32, 0.35, 1.0);
}

fn picture(cell: i32, at: vec2f, aspect: f32) -> vec4f {
    let s = Stage(vec3f(0.0, 1.25, 3.3), vec3f(0.0, 0.86, 0.0), 0.44, vec3f(-0.5, 0.95, 0.75), hex(0xFFF1DCu) * 1.7, hex(0xBFD4EAu) * 0.7, hex(0x8A7460u) * 0.45, 5.0, 14.0, vec3f(0.5), 0.0);
    return vec4f(seen(cell, s, at).rgb, 1.0);
}
