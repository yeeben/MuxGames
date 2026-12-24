// What the mockup scenes share: a camera to look through, lamps, a mirror
// bounce for wet and polished things, and children made of clay.

// How a scene is seen and lit.
struct Stage {
    eye: vec3f,
    at: vec3f,
    // The slope of the view from the middle to the top edge.
    wide: f32,
    sun: vec3f,
    sun_color: vec3f,
    sky: vec3f,
    ground: vec3f,
    // Shadow edges: larger is sharper. How far light and sight reach.
    sharp: f32,
    far: f32,
    // The colour things fade to with distance, and how quickly.
    haze: vec3f,
    thick: f32,
}

fn look_along(s: Stage, at: vec2f) -> vec3f {
    let ahead = normalize(s.at - s.eye);
    let right = normalize(cross(ahead, vec3f(0.0, 1.0, 0.0)));
    let up = cross(right, ahead);
    return normalize(ahead + (right * at.x + up * at.y) * s.wide);
}

// The light coming back along one ray, and how solid what it hit is. In a
// `Paint` here, `mask` is how much of a mirror a surface is, and a gloss over
// 1 is how brightly it glows by itself.
fn lit_at(cell: i32, s: Stage, eye: vec3f, way: vec3f, hit: vec2f) -> vec4f {
    let p = eye + way * hit.x;
    let n = normal_at(cell, p, 0.0008 + 0.0006 * hit.x);
    let look = paint(cell, hit.y, p, n);
    let sun = normalize(s.sun);
    let light = shadow(cell, p + n * (0.004 + 0.001 * hit.x), sun, s.far * 0.5, s.sharp);
    let open = openness(cell, p, n, 0.35);
    var gloss = look.gloss;
    var glow = 0.0;
    if gloss > 1.0 {
        glow = gloss - 1.0;
        gloss = 0.3;
    }
    var c = light_on(Paint(look.color, gloss, 0.0), n, -way, sun, s.sun_color * light, s.sky, s.ground, open);
    c += look.color * glow;
    c += lamps(cell, p, n, -way, look.color, gloss) * (0.4 + 0.6 * open);
    c = mix(c, s.haze, 1.0 - exp(-hit.x * s.thick));
    return vec4f(c, look.mask);
}

fn seen(cell: i32, s: Stage, at: vec2f) -> vec4f {
    let way = look_along(s, at);
    let hit = march(cell, s.eye, way, s.far);
    if hit.y < 0.0 {
        let back = behind(cell, way, at);
        return vec4f(exposed(back.rgb), back.a);
    }
    let first = lit_at(cell, s, s.eye, way, hit);
    var c = first.rgb;
    if first.a > 0.01 {
        let p = s.eye + way * hit.x;
        let n = normal_at(cell, p, 0.001);
        let off = reflect(way, n);
        let next = march(cell, p + n * 0.01, off, s.far);
        var seen_there = behind(cell, off, vec2f(9.0)).rgb;
        if next.y >= 0.0 {
            seen_there = lit_at(cell, s, p + n * 0.01, off, next).rgb;
        }
        let edge = pow(1.0 - max(dot(n, -way), 0.0), 4.0);
        c = mix(c, seen_there, clamp(first.a + (1.0 - first.a) * edge * step(0.05, first.a), 0.0, 1.0));
    }
    return vec4f(exposed(c), 1.0);
}

// A lamp at `at` that reaches about `reach`, on a surface at `p`.
fn lamp(p: vec3f, n: vec3f, eye: vec3f, color: vec3f, gloss: f32, at: vec3f, light: vec3f, reach: f32) -> vec3f {
    let to = at - p;
    let d = length(to);
    let way = to / max(d, 0.001);
    let fall = 1.0 / (1.0 + (d * d) / (reach * reach));
    let shine = pow(max(dot(n, normalize(way + eye)), 0.0), mix(8.0, 120.0, gloss * gloss)) * gloss * 1.6;
    return light * fall * (color * max(dot(n, way), 0.0) + shine);
}

// Planks along x, each `wide` across: (which board, how near its edge, along).
fn planks(p: vec2f, wide: f32, long: f32) -> vec3f {
    let row = floor(p.y / wide);
    let x = p.x + hash1(row) * long;
    let board = row * 17.0 + floor(x / long);
    let edge = min(abs(fract(p.y / wide) - 0.5), 1.0);
    let end = abs(fract(x / long) - 0.5);
    let gap = max(smoothstep(0.47, 0.5, edge), smoothstep(0.5 - 0.012 / long, 0.5, end));
    return vec3f(hash1(board), gap, x);
}

fn wood(p: vec2f, dark: vec3f, light: vec3f) -> vec3f {
    return mix(light, dark, grain_of(p));
}

// Round things heaped in a tray, `half` across each way, in two layers: how
// far the nearest is, and a number of its own.
fn heap(p: vec3f, half: vec2f, r: f32) -> vec2f {
    var best = vec2f(9.0, 0.0);
    for (var layer = 0; layer < 2; layer++) {
        let q = p - vec3f(f32(layer) * r, r * (0.8 + 1.45 * f32(layer)), f32(layer) * r);
        let most = floor(half / (2.0 * r) - 0.4 * f32(layer));
        let id = clamp(round(q.xz / (2.0 * r)), -most, most);
        for (var i = 0; i < 4; i++) {
            let c = clamp(id + vec2f(f32(i % 2), f32(i / 2)) * sign(q.xz - id * 2.0 * r + 0.0001), -most, most);
            let wobble = vec3f(hash2(c + 3.1), hash2(c + 7.7), hash2(c + 1.3)) - 0.5;
            let d = length(q - vec3f(c.x * 2.0 * r, 0.0, c.y * 2.0 * r) - wobble * r * 0.5) - r;
            if d < best.x {
                best = vec2f(d, hash2(c + 11.0 * f32(layer)));
            }
        }
    }
    return best;
}

// Soap film: the colours that slide over a bubble.
fn film(k: f32) -> vec3f {
    return 0.5 + 0.5 * cos(6.2831853 * (vec3f(1.0, 1.25, 1.55) * k + vec3f(0.0, 0.33, 0.62)));
}

// ---- Children, in clay ----

const SKIN = 60.0;
const HAIR = 61.0;
const SHORTS = 62.0;
const SHOE = 63.0;
const KID_EYE = 64.0;
const MOUTH = 65.0;
const TOOTH = 66.0;
// And 70 on for shirts, by player.
const SHIRT = 70.0;

// A child: where their hips are, how big they are (about their height over
// 1.95), which way they face, who they are, and where their hands, elbows,
// feet and knees are from the hips, in their own sizes. `mouth` is how far
// it is open.
struct Kid {
    at: vec3f,
    size: f32,
    turn: f32,
    who: i32,
    lean: f32,
    tilt: f32,
    mouth: f32,
    hand_l: vec3f,
    elbow_l: vec3f,
    hand_r: vec3f,
    elbow_r: vec3f,
    foot_l: vec3f,
    knee_l: vec3f,
    foot_r: vec3f,
    knee_r: vec3f,
}

fn standing(at: vec3f, size: f32, who: i32) -> Kid {
    return Kid(at, size, 0.0, who, 0.0, 0.0, 0.15,
        vec3f(-0.42, -0.1, 0.12), vec3f(-0.4, 0.2, 0.0), vec3f(0.42, -0.1, 0.12), vec3f(0.4, 0.2, 0.0),
        vec3f(-0.17, -0.88, 0.05), vec3f(-0.15, -0.45, 0.03), vec3f(0.17, -0.88, 0.05), vec3f(0.15, -0.45, 0.03));
}

fn skin_of(who: i32) -> vec3f {
    let tones = array(vec3f(0.62, 0.33, 0.19), vec3f(0.24, 0.1, 0.05), vec3f(0.74, 0.44, 0.29), vec3f(0.42, 0.2, 0.1));
    return tones[who % 4];
}

fn hair_of(who: i32) -> vec3f {
    let tones = array(vec3f(0.09, 0.035, 0.015), vec3f(0.012, 0.008, 0.008), vec3f(0.5, 0.2, 0.05), vec3f(0.02, 0.012, 0.01));
    return tones[who % 4];
}

fn shirt_of(who: i32) -> vec3f {
    let tones = array(hex(0x3C7BFFu), hex(0xFF5CA8u), hex(0x9A6CFFu), hex(0xFFA616u));
    return tones[who % 4];
}

fn kid(p0: vec3f, k: Kid) -> vec2f {
    var p = turn_y((p0 - k.at) / k.size, k.turn);
    let far = length(p - vec3f(0.0, 0.1, 0.0)) - 1.75;
    if far > 0.4 {
        return vec2f(far * k.size, SKIN);
    }
    // Leaning moves everything above the hips.
    let q = turn_z(p, k.lean * smoothstep(-0.2, 0.35, p.y));
    let shirt = SHIRT + f32(k.who);
    let body = join(egg(q - vec3f(0.0, 0.33, 0.0), vec3f(0.25, 0.27, 0.17)), egg(q - vec3f(0.0, 0.08, 0.0), vec3f(0.23, 0.2, 0.165)), 0.2);
    var hit = vec2f(body, shirt);
    let l = vec3f(-0.23, 0.45, 0.0);
    let r = vec3f(0.23, 0.45, 0.0);
    // Sleeves to half way down the upper arm, then arms and hands.
    let cuff_l = mix(l, k.elbow_l, 0.62);
    let cuff_r = mix(r, k.elbow_r, 0.62);
    hit.x = join(hit.x, min(limb(q, l, cuff_l, 0.09, 0.105), limb(q, r, cuff_r, 0.09, 0.105)), 0.06);
    let arm_l = join(limb(q, l, k.elbow_l, 0.07, 0.06), limb(q, k.elbow_l, k.hand_l, 0.06, 0.045), 0.03);
    let arm_r = join(limb(q, r, k.elbow_r, 0.07, 0.06), limb(q, k.elbow_r, k.hand_r, 0.06, 0.045), 0.03);
    var skin = min(arm_l, arm_r);
    skin = join(skin, min(mitt(q, k.elbow_l, k.hand_l, -1.0), mitt(q, k.elbow_r, k.hand_r, 1.0)), 0.03);
    skin = min(skin, limb(q, vec3f(0.0, 0.5, 0.0), vec3f(0.0, 0.66, 0.0), 0.085, 0.08));
    // Legs, shorts and shoes.
    let hip_l = vec3f(-0.12, 0.0, 0.0);
    let hip_r = vec3f(0.12, 0.0, 0.0);
    let legs = min(join(limb(p, hip_l, k.knee_l, 0.1, 0.07), limb(p, k.knee_l, k.foot_l, 0.07, 0.05), 0.03), join(limb(p, hip_r, k.knee_r, 0.1, 0.07), limb(p, k.knee_r, k.foot_r, 0.07, 0.05), 0.03));
    skin = min(skin, legs);
    let shorts = join(join(limb(p, hip_l, mix(hip_l, k.knee_l, 0.72), 0.125, 0.13), limb(p, hip_r, mix(hip_r, k.knee_r, 0.72), 0.125, 0.13), 0.05), egg(p - vec3f(0.0, 0.0, 0.0), vec3f(0.235, 0.14, 0.17)), 0.06);
    hit = nearer(hit, vec2f(shorts, SHORTS));
    let shoe_l = egg(p - k.foot_l - vec3f(0.0, -0.01, 0.06), vec3f(0.085, 0.075, 0.15));
    let shoe_r = egg(p - k.foot_r - vec3f(0.0, -0.01, 0.06), vec3f(0.085, 0.075, 0.15));
    hit = nearer(hit, vec2f(max(min(shoe_l, shoe_r), -min(p.y - min(k.foot_l.y, k.foot_r.y) + 0.07, 9.0)), SHOE));
    // The head.
    let h = turn_z(q - vec3f(0.0, 0.92, 0.0), k.tilt);
    let head = join(egg(h, vec3f(0.255, 0.275, 0.25)), egg(h - vec3f(0.0, -0.13, 0.05), vec3f(0.19, 0.15, 0.17)), 0.08);
    let side = vec3f(abs(h.x), h.y, h.z);
    var face = min(head, egg(side - vec3f(0.26, -0.03, 0.0), vec3f(0.045, 0.07, 0.04)));
    face = join(face, ball(h - vec3f(0.0, -0.055, 0.265), 0.032), 0.03);
    // The mouth: a smile, or a hole.
    let gape = vec3f(0.075 + 0.02 * k.mouth, 0.02 + 0.075 * k.mouth, 0.08);
    let jaw = h - vec3f(0.0, -0.15 - 0.02 * k.mouth + 1.2 * h.x * h.x * (1.0 - k.mouth), 0.24);
    let hole = egg(jaw, gape);
    let deep = max(face, -hole);
    skin = min(skin, deep);
    hit = nearer(hit, vec2f(skin, SKIN));
    hit = nearer(hit, vec2f(max(face + 0.022, hole - 0.02), MOUTH));
    if k.mouth > 0.3 {
        hit = nearer(hit, vec2f(max(egg(jaw - vec3f(0.0, gape.y * 0.95, -0.01), vec3f(gape.x * 0.8, 0.02, 0.05)), face + 0.004), TOOTH));
    }
    hit = nearer(hit, vec2f(egg(side - vec3f(0.095, 0.03, 0.232), vec3f(0.026, 0.036, 0.02)), KID_EYE));
    // Hair: a cap, and something different for each of them.
    let line = 0.125 + 0.035 * sin(h.x * 14.0 + f32(k.who)) - 0.35 * max(-h.z, 0.0) - 0.5 * max(abs(h.x) - 0.2, 0.0);
    var hair = max(egg(h - vec3f(0.0, 0.03, -0.02), vec3f(0.285, 0.295, 0.28)), line - h.y);
    if k.who % 4 == 1 {
        hair = min(hair, min(ball(side - vec3f(0.24, 0.22, -0.05), 0.12), 9.0));
    } else if k.who % 4 == 2 {
        hair = join(hair, limb(h, vec3f(0.0, 0.1, -0.26), vec3f(0.12, -0.3, -0.34), 0.1, 0.04), 0.05);
    } else if k.who % 4 == 0 {
        hair = join(hair, limb(h, vec3f(-0.05, 0.28, 0.05), vec3f(0.1, 0.36, 0.1), 0.07, 0.02), 0.06);
    }
    hit = nearer(hit, vec2f(hair + 0.008 * sin(h.x * 60.0 + h.z * 30.0), HAIR));
    return vec2f(hit.x * k.size * 0.9, hit.y);
}

// A mitten of a hand on the end of an arm, with a thumb.
fn mitt(p: vec3f, elbow: vec3f, hand: vec3f, side: f32) -> f32 {
    let along = normalize(hand - elbow);
    let palm = limb(p, hand + along * 0.03, hand + along * 0.1, 0.055, 0.045);
    let across = normalize(cross(along, vec3f(0.0, 0.0, 1.0)));
    return join(palm, limb(p, hand + along * 0.02, hand + along * 0.07 + across * 0.075 * side, 0.03, 0.022), 0.02);
}

fn kid_paint(what: f32, p: vec3f, n: vec3f, who: i32) -> Paint {
    if what >= SHIRT {
        let id = i32(what - SHIRT + 0.5);
        var c = shirt_of(id);
        if id % 2 == 1 {
            c = mix(c, vec3f(0.9), step(0.62, fract(p.y * 9.0)));
        }
        return plain(c, 0.1);
    }
    switch i32(what) {
        case 60: {
            return plain(skin_of(who), 0.28);
        }
        case 61: {
            return plain(hair_of(who) * (0.8 + 0.5 * bumps3(p * vec3f(60.0, 12.0, 60.0))), 0.45);
        }
        case 62: {
            return plain(array(hex(0x2A3550u), hex(0x5B6B2Eu), hex(0x31425Cu), hex(0x6B4A2Au))[who % 4], 0.08);
        }
        case 63: {
            return plain(array(hex(0xE8EEF5u), hex(0xF24E4Eu), hex(0xF7D046u), hex(0x4FC3A1u))[who % 4], 0.35);
        }
        case 64: {
            return plain(vec3f(0.012), 0.95);
        }
        case 66: {
            return plain(vec3f(0.85), 0.6);
        }
        default: {
            return plain(vec3f(0.2, 0.015, 0.02), 0.5);
        }
    }
}

// ---- Runners for the two hurdles that were not built ----

const HOOD = 50.0;
const RIM_OF = 51.0;
const FACE = 52.0;

// A runner in mid-air with a hood round the live picture of their face.
// `trim` 1 gives them a cat's ears and tail.
fn runner(p0: vec3f, at: vec3f, size: f32, who: i32, high: f32, trim: i32) -> vec2f {
    let far = length((p0 - at) / size - vec3f(0.0, high + 0.6, 0.0)) - 1.5;
    if far > 0.4 {
        return vec2f(far * size, HOOD);
    }
    var k = standing(at + vec3f(0.0, (0.95 + high) * size, 0.0), size, who);
    if high > 0.1 {
        k.foot_l = vec3f(-0.3, -0.5, 0.42);
        k.knee_l = vec3f(-0.27, -0.16, 0.36);
        k.foot_r = vec3f(0.36, -0.34, -0.3);
        k.knee_r = vec3f(0.4, -0.2, 0.12);
        k.hand_l = vec3f(-0.62, 0.55, 0.12);
        k.elbow_l = vec3f(-0.5, 0.3, 0.0);
        k.hand_r = vec3f(0.6, 0.62, 0.1);
        k.elbow_r = vec3f(0.5, 0.34, 0.0);
    } else {
        k.foot_l = vec3f(-0.15, -0.55, -0.35);
        k.knee_l = vec3f(-0.15, -0.42, 0.12);
        k.hand_l = vec3f(-0.35, 0.36, 0.3);
        k.hand_r = vec3f(0.42, 0.02, -0.14);
    }
    let p = (p0 - k.at) / size;
    var hit = kid(p0, k);
    let h = p - vec3f(0.0, 0.94, 0.0);
    var hood = max(ball(h, 0.375), h.z - 0.2);
    if trim == 1 {
        let e = vec3f(abs(h.x) - 0.24, h.y - 0.33, h.z - 0.02);
        hood = join(hood, max(cone(turn_z(e, -0.35), 0.13, 0.01, 0.15, 0.02), -egg(turn_z(e, -0.35) - vec3f(0.0, -0.03, 0.09), vec3f(0.07, 0.12, 0.06))), 0.03);
        hood = min(hood, limb(p, vec3f(0.0, 0.0, -0.15), vec3f(0.3, 0.12, -0.4), 0.055, 0.05));
        hood = min(hood, limb(p, vec3f(0.3, 0.12, -0.4), vec3f(0.42, 0.5, -0.42), 0.05, 0.04));
    }
    hit = nearer(hit, vec2f(hood * size * 0.9, HOOD + 0.1 * f32(who)));
    hit = nearer(hit, vec2f(ring(turn_x(h - vec3f(0.0, 0.0, 0.2), 1.5708), 0.305, 0.045) * size, RIM_OF + 0.1 * f32(who)));
    return nearer(hit, vec2f(drum(turn_x(h - vec3f(0.0, 0.0, 0.18), 1.5708), 0.3, 0.02, 0.0) * size, FACE));
}
