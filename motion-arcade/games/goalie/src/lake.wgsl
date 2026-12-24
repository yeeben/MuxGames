// Goalie: the Penguin Cup, on a frozen lake under an aurora. Picture 1 is the
// ball, 2 the mitten that follows each hand, and 3 and 4 the penguin who
// takes the kicks, waiting and kicking.

const ICE = 1.0;
const SNOW = 2.0;
const BLACK = 3.0;
const BEAK = 4.0;
const EYEBALL = 5.0;
const PUPIL = 6.0;
const POST = 7.0;
const PINE = 8.0;
const FLAG = 9.0;
const LEATHER = 10.0;
const WOOL = 11.0;
const CUFF = 12.0;
const LANTERN = 13.0;
const TRUNK = 14.0;
// And 20 on for scarves and hats, by penguin.
const KNIT = 20.0;

const FLOCK = 6;
const KICKING = 4;

fn stands(i: i32) -> vec4f {
    return array(vec4f(-0.35, 0.0, -1.7, 0.12), vec4f(-2.7, 0.0, -3.1, 0.5), vec4f(2.55, 0.0, -2.9, -0.45), vec4f(-1.75, 0.0, -4.4, 0.25), vec4f(1.55, 0.0, -4.7, -0.2), vec4f(3.7, 0.0, -4.6, -0.5))[i];
}

// Penguin 0 takes the kicks; the others look on.
fn penguin(p0: vec3f, i: i32, kicking: bool) -> vec2f {
    let s = stands(i);
    var p = turn_y(p0 - s.xyz, s.w);
    if kicking {
        // Leaning back from the kick.
        p = turn_x(p - vec3f(0.0, 0.1, 0.0), 0.22) + vec3f(0.0, 0.1, 0.0);
    }
    let far = length(p - vec3f(0.0, 0.6, 0.0)) - 0.95;
    if far > 0.5 {
        return vec2f(far, BLACK);
    }
    let q = vec3f(abs(p.x), p.y, p.z);
    let body = join(egg(p - vec3f(0.0, 0.42, 0.0), vec3f(0.29, 0.42, 0.26)), egg(p - vec3f(0.0, 0.88, 0.01), vec3f(0.19, 0.18, 0.18)), 0.14);
    var hit = vec2f(body, BLACK);
    let wave = select(array(0.45, 0.5, 2.4, 0.3, 2.2, 0.6)[i], 1.15, kicking);
    let w = turn_z(q - vec3f(0.24, 0.62, 0.0), wave);
    hit = nearer(hit, vec2f(join(hit.x, egg(w - vec3f(0.02, -0.18, 0.0), vec3f(0.045, 0.22, 0.1)), 0.04), BLACK));
    hit = nearer(hit, vec2f(join(egg(p - vec3f(0.0, 0.86, 0.2), vec3f(0.055, 0.028, 0.12)), egg(p - vec3f(0.0, 0.815, 0.18), vec3f(0.045, 0.022, 0.09)), 0.01), BEAK));
    var feet = egg(q - vec3f(0.13, 0.03, 0.12), vec3f(0.09, 0.035, 0.15));
    if kicking {
        feet = egg(p - vec3f(-0.13, 0.03, 0.08), vec3f(0.09, 0.035, 0.15));
        feet = min(feet, egg(turn_x(p - vec3f(0.14, 0.2, 0.42), -1.0), vec3f(0.09, 0.035, 0.16)));
        feet = min(feet, limb(p, vec3f(0.12, 0.14, 0.1), vec3f(0.14, 0.17, 0.38), 0.05, 0.035));
    }
    hit = nearer(hit, vec2f(feet, BEAK));
    hit = nearer(hit, vec2f(ball(q - vec3f(0.08, 0.93, 0.15), 0.042), EYEBALL));
    hit = nearer(hit, vec2f(ball(q - vec3f(0.074, 0.93, 0.178), 0.02), PUPIL));
    let knit = KNIT + f32(i);
    var wrap = ring(turn_x(p - vec3f(0.0, 0.725, 0.01), 0.12), 0.18, 0.05);
    wrap = min(wrap, block(turn_z(p - vec3f(0.11, 0.55, 0.255), 0.12), vec3f(0.045, 0.15, 0.012), 0.012));
    if i % 2 == 1 {
        // A bobble hat.
        let h = turn_z(p - vec3f(0.0, 0.98, 0.0), 0.12);
        wrap = min(wrap, max(egg(h, vec3f(0.2, 0.2, 0.2)), -h.y));
        wrap = min(wrap, ring(h, 0.185, 0.034));
        wrap = min(wrap, ball(h - vec3f(0.0, 0.23, 0.0), 0.06));
    }
    return nearer(hit, vec2f(wrap, knit));
}

fn pine(p: vec3f, tall: f32) -> f32 {
    let y = p.y / tall;
    let tier = fract(y * 5.0);
    let r = (1.0 - y) * 0.36 * tall * (0.66 + 0.5 * (1.0 - tier));
    return max(length(p.xz) - r - 0.03 * bumps3(p * 9.0), max(-p.y + 0.1, p.y - tall)) * 0.45;
}

fn map(cell: i32, p: vec3f) -> vec2f {
    if cell == 1 {
        return vec2f(ball(p, 0.9), LEATHER);
    }
    if cell == 2 {
        // A fat knitted goalkeeper's mitten, seen from the palm.
        let q = vec3f(p.x, p.y, p.z * 1.25);
        var m = join(egg(q - vec3f(0.04, 0.2, 0.0), vec3f(0.5, 0.6, 0.3)), egg(q - vec3f(0.03, -0.25, 0.0), vec3f(0.43, 0.36, 0.3)), 0.2);
        m = join(m, limb(q, vec3f(-0.28, -0.22, 0.05), vec3f(-0.66, 0.2, 0.12), 0.2, 0.17), 0.08);
        let a = atan2(p.x, p.y);
        var hit = vec2f(m - 0.012 * abs(sin(p.y * 38.0 + 2.0 * abs(sin(p.x * 26.0)))), WOOL);
        let c = p - vec3f(0.03, -0.64, 0.0);
        hit = nearer(hit, vec2f(drum(c, 0.4, 0.16, 0.08) + 0.018 * sin(c.x * 60.0), CUFF));
        hit = nearer(hit, vec2f(egg(q - vec3f(0.06, 0.14, 0.27), vec3f(0.33, 0.4, 0.09)), LEATHER));
        return hit;
    }
    if cell > 2 {
        return penguin(p, 0, cell == KICKING);
    }
    var hit = vec2f(p.y + 0.002 * bumps2(p.xz * 3.0), ICE);
    // Snow at the sides, and far away.
    let bank = 0.1 + 0.55 * smoothstep(2.3, 5.5, abs(p.x) + 0.35 * bumps2(p.xz * 0.9) + 0.12 * max(-p.z - 4.0, 0.0)) + 0.5 * smoothstep(-6.5, -9.0, p.z) - 0.12 * smoothstep(3.2, 2.2, abs(p.x)) * smoothstep(-8.0, -5.5, p.z);
    hit = nearer(hit, vec2f((p.y - bank + 0.05 * bumps2(p.xz * 2.4)) * 0.6, SNOW));
    for (var i = 1; i < FLOCK; i++) {
        hit = nearer(hit, penguin(p, i, false));
    }
    for (var i = 0; i < 9; i++) {
        let x = array(-6.4, -5.1, -7.8, 5.6, 7.2, 6.4, -3.7, 4.2, 8.6)[i];
        let z = array(-7.0, -9.0, -10.0, -7.5, -9.0, -11.0, -11.5, -12.0, -12.0)[i];
        let t = p - vec3f(x, 0.35, z);
        let tall = 2.0 + 1.5 * hash1(f32(i) + 2.0);
        if length(t.xz) > 1.8 {
            hit.x = min(hit.x, length(t.xz) - 1.3);
        } else {
            hit = nearer(hit, vec2f(pine(t, tall), PINE));
        }
    }
    // The goal round you: candy-striped posts with snow along the bar.
    let g = vec3f(abs(p.x) - 1.98, p.y, p.z - 1.9);
    var posts = limb(g, vec3f(0.0, 0.0, 0.0), vec3f(0.0, 2.27, 0.0), 0.055, 0.055);
    posts = min(posts, limb(vec3f(g.x + 1.98, g.y, g.z), vec3f(0.0, 2.27, 0.0), vec3f(1.98, 2.27, 0.0), 0.055, 0.055));
    hit = nearer(hit, vec2f(posts, POST));
    let lump = 0.05 + 0.035 * bumps2(vec2f(p.x * 4.0, 1.0));
    hit = nearer(hit, vec2f(limb(vec3f(abs(p.x), p.y, g.z), vec3f(0.0, 2.32, 0.0), vec3f(2.0, 2.32, 0.0), lump, lump) * 0.8, SNOW));
    hit = nearer(hit, vec2f(length((g - vec3f(0.0, 0.03, 0.0)) * vec3f(1.0, 1.8, 1.0)) - 0.2, SNOW));
    // Lanterns set in the snow.
    let l = vec3f(abs(p.x) - 1.9, p.y - 0.02, p.z + 5.2);
    return nearer(hit, vec2f(ball(l - vec3f(0.0, 0.12, 0.0), 0.1), LANTERN));
}

fn paint(cell: i32, what: f32, p: vec3f, n: vec3f) -> Paint {
    if what >= KNIT {
        let i = i32(what - KNIT + 0.5);
        let c = array(hex(0xE8342Eu), hex(0x2E7BE8u), hex(0xF7B52Au), hex(0x2FB36Bu), hex(0xE85AA0u), hex(0x7B55E0u))[i];
        let rows = 0.8 + 0.25 * abs(sin(p.y * 110.0));
        return plain(mix(c, vec3f(0.92), step(0.6, fract(p.y * 9.0 + p.x * 3.0))) * rows, 0.0);
    }
    switch i32(what) {
        case 1: {
            let c = cells2(p.xz * 0.8);
            let crack = smoothstep(0.035, 0.0, abs(fract(c.y * 3.0 + bumps2(p.xz * 1.3) * 1.2) - 0.5)) * 0.5;
            let frost = cloud2(p.xz * 2.1);
            // The spot and the lines, painted in the ice.
            let spot = smoothstep(0.1, 0.085, length(p.xz - vec2f(-0.1, -1.2)));
            let line = smoothstep(0.05, 0.035, abs(p.z - 0.6)) + smoothstep(0.05, 0.035, abs(length(p.xz - vec2f(0.0, 0.6)) - 2.7)) * step(p.z, 0.6);
            var c0 = mix(hex(0x3C7FA8u), hex(0xBFE4F2u), 0.25 + 0.6 * frost + crack);
            c0 = mix(c0, hex(0x2A62D8u), 0.65 * clamp(line, 0.0, 1.0));
            c0 = mix(c0, hex(0xE8342Eu), spot);
            return Paint(c0, 0.95, 0.42);
        }
        case 2: {
            return plain(mix(hex(0xDCEBFAu), vec3f(1.0), bumps3(p * 30.0)), 0.35);
        }
        case 3: {
            // White in front, from the face down.
            var best = 9.0;
            var q = vec3f(0.0);
            for (var i = select(1, 0, cell > 2); i < FLOCK; i++) {
                let s = stands(i);
                let r = p - s.xyz;
                if length(r.xz) < best {
                    best = length(r.xz);
                    q = turn_y(r, s.w);
                    if cell == KICKING && i == 0 {
                        q = turn_x(q - vec3f(0.0, 0.1, 0.0), 0.22) + vec3f(0.0, 0.1, 0.0);
                    }
                }
            }
            let belly = length(vec2f(q.x / 0.215, (q.y - 0.4) / 0.36)) - 1.0;
            let cheek = length(vec2f((abs(q.x) - 0.075) / 0.09, (q.y - 0.87) / 0.12)) - 1.0;
            let white = smoothstep(0.04, -0.04, min(belly, cheek)) * step(0.0, q.z);
            return plain(mix(hex(0x1B2233u), hex(0xF7F6F0u), white), mix(0.5, 0.15, white));
        }
        case 4: {
            return plain(hex(0xF78A1Eu), 0.6);
        }
        case 5: {
            return plain(vec3f(0.95), 0.9);
        }
        case 6: {
            return plain(vec3f(0.01), 0.95);
        }
        case 7: {
            let t = select(p.y, p.x, p.y > 2.2 && abs(p.x) < 1.93);
            return plain(mix(hex(0xF4F6F8u), hex(0xE23A3Au), step(0.5, fract(t * 2.6 + 0.15 * atan2(p.z - 1.9, abs(p.x) - 1.98)))), 0.85);
        }
        case 8: {
            return plain(mix(hex(0x1E4A3Cu), hex(0xEAF4FFu), smoothstep(0.25, 0.6, n.y + 0.3 * bumps3(p * 5.0))), 0.1);
        }
        case 10: {
            if cell == 2 {
                return plain(hex(0xF4C53Au) * (0.85 + 0.2 * bumps3(p * 22.0)), 0.35);
            }
            // A football: dark patches where the twelve points of an
            // icosahedron are.
            let q = normalize(turn_y(turn_x(p, 0.5), 0.6));
            let g = 0.5257;
            let h = 0.8507;
            var near = 0.0;
            for (var i = 0; i < 6; i++) {
                near = max(near, abs(dot(q, array(vec3f(g, h, 0.0), vec3f(-g, h, 0.0), vec3f(0.0, g, h), vec3f(0.0, -g, h), vec3f(h, 0.0, g), vec3f(h, 0.0, -g))[i])));
            }
            let dark = smoothstep(0.925, 0.932, near);
            return plain(mix(hex(0xF6F4EEu), hex(0x20283Au), dark) * (0.93 + 0.1 * bumps3(p * 40.0)), 0.55);
        }
        case 11: {
            let snow = step(0.5, fract(p.y * 4.0)) * step(0.62, abs(sin(p.x * 13.0 + 3.0 * floor(p.y * 4.0))));
            return plain(mix(hex(0xE8342Eu), hex(0xFFF3E6u), snow) * (0.78 + 0.3 * abs(sin(p.y * 38.0 + 2.0 * abs(sin(p.x * 26.0))))), 0.0);
        }
        case 12: {
            return plain(hex(0xFFF3E6u) * (0.8 + 0.2 * sin(p.x * 60.0)), 0.0);
        }
        case 13: {
            return plain(hex(0xFFC26Au), 4.0);
        }
        default: {
            return plain(hex(0x4A3526u), 0.1);
        }
    }
}

fn lamps(cell: i32, p: vec3f, n: vec3f, eye: vec3f, color: vec3f, gloss: f32) -> vec3f {
    let a = lamp(p, n, eye, color, gloss, vec3f(-1.9, 0.35, -5.0), hex(0xFFAA50u) * 1.6, 0.9) + lamp(p, n, eye, color, gloss, vec3f(1.9, 0.35, -5.0), hex(0xFFAA50u) * 1.6, 0.9);
    // Floodlight, down onto the penalty spot and back from the goal.
    return a + lamp(p, n, eye, color, gloss, vec3f(-2.6, 4.2, 0.8), hex(0xDDEBFFu) * 1.7, 3.2) + lamp(p, n, eye, color, gloss, vec3f(2.6, 3.2, -8.0), hex(0x5BFFC0u) * 0.8, 3.0);
}

fn behind(cell: i32, way: vec3f, at: vec2f) -> vec4f {
    if cell > 2 && at.x < 8.0 {
        return vec4f(0.0);
    }
    let up = way.y / length(way.xz);
    var c = mix(hex(0x274C86u), hex(0x0A1238u), smoothstep(0.0, 0.55, up));
    let round = atan2(way.x, -way.z);
    // Curtains of light, each a wandering line with a glow going up from it.
    for (var i = 0; i < 3; i++) {
        let line = array(0.17, 0.26, 0.35)[i] + 0.06 * sin(round * array(4.0, 3.1, 5.2)[i] + f32(i) * 2.0) + 0.05 * bumps2(vec2f(round * 6.0 + f32(i) * 9.0, 0.0));
        let above = up - line;
        let rays = 0.55 + 0.45 * bumps2(vec2f(round * 60.0 + f32(i) * 31.0, 0.5));
        let k = smoothstep(-0.012, 0.012, above) * exp(-max(above, 0.0) * 9.0) * rays;
        c += mix(hex(0x3DF5A0u), hex(0x8A5CFFu), smoothstep(0.0, 0.2, above)) * k * array(0.75, 0.6, 0.45)[i];
    }
    let star = cells2(vec2f(round, up) * 34.0);
    c += vec3f(1.0) * smoothstep(0.07, 0.0, star.x) * step(0.5, star.y) * smoothstep(0.1, 0.3, up);
    // Mountains.
    for (var i = 0; i < 2; i++) {
        let f = f32(i);
        let peak = 0.14 - 0.05 * f + 0.13 * abs(fract(round * (1.7 + f) + 0.3 * f) - 0.5) + 0.035 * cloud2(vec2f(round * 9.0, f));
        let on_it = smoothstep(0.004, 0.0, up - peak);
        let lit = bumps2(vec2f(round * 30.0 + up * 60.0, up * 30.0));
        let snow = mix(hex(0x33548Cu), hex(0xA9C8E8u), smoothstep(0.35, 0.65, lit) * smoothstep(-0.1, 0.0, up - peak + 0.03));
        c = mix(c, mix(snow, hex(0x3A629Au), 0.35 + 0.0 * f), on_it);
    }
    return vec4f(c, 1.0);
}

fn picture(cell: i32, at: vec2f, aspect: f32) -> vec4f {
    // The kicker is seen from the same place, but close up: `KICKER` in
    // `look.rs` says where on the screen that is.
    let look_at = select(vec3f(0.0, 1.18, 0.0), vec3f(-0.35, 0.55, -1.7), cell > 2);
    return seen(cell, Stage(vec3f(0.0, 1.35, 4.9), look_at, select(0.4, 0.1132, cell > 2), vec3f(-0.6, 0.75, 0.45), hex(0xC9DBFFu) * 0.85, hex(0x5C86D0u) * 0.6, hex(0x7FA6C8u) * 0.35, 8.0, 30.0, hex(0x24487Eu), 0.012), at);
}
