// Hurdles, a second theme: the last race of the night in a full stadium.

const TRACK = 1.0;
const INFIELD = 2.0;
const RAIL = 3.0;
const BOARD = 4.0;
const STEEL = 5.0;
const LIGHT = 6.0;
const STAND = 7.0;
const TAPE = 8.0;

fn row_z(z: f32) -> f32 {
    // Hurdles every 7 along, from just ahead of the runners.
    let first = -0.4;
    let n = clamp(round((first - z) / 7.0), 0.0, 5.0);
    return first - 7.0 * n;
}

fn hurdle(p: vec3f) -> vec2f {
    let s = vec3f(abs(p.x), p.y, p.z);
    var hit = vec2f(block(p - vec3f(0.0, 0.86, 0.0), vec3f(0.66, 0.085, 0.022), 0.012), BOARD);
    var legs = limb(s, vec3f(0.58, 0.0, 0.0), vec3f(0.58, 0.86, 0.0), 0.024, 0.024);
    legs = min(legs, limb(s, vec3f(0.58, 0.03, 0.0), vec3f(0.58, 0.03, 0.55), 0.028, 0.028));
    legs = min(legs, limb(p, vec3f(-0.58, 0.45, 0.0), vec3f(0.58, 0.45, 0.0), 0.014, 0.014));
    return nearer(hit, vec2f(legs, STEEL));
}

fn map(cell: i32, p: vec3f) -> vec2f {
    var hit = vec2f(p.y, TRACK);
    let lane = clamp(round(p.x / 1.75), -1.0, 1.0);
    let q = p - vec3f(lane * 1.75, 0.0, row_z(p.z));
    hit = nearer(hit, hurdle(q));
    // Runners in two of the three lanes near by, all three racing.
    hit = nearer(hit, runner(p, vec3f(-1.75, 0.0, 0.15), 0.72, 0, 0.62, 0));
    hit = nearer(hit, runner(p, vec3f(0.0, 0.0, 0.55), 0.72, 1, 0.05, 0));
    hit = nearer(hit, runner(p, vec3f(1.75, 0.0, 0.1), 0.72, 2, 0.5, 0));
    // The rail with advertising boards, and towers of lights.
    let b = vec3f(abs(p.x) - 5.4, p.y - 0.45, 0.0);
    hit = nearer(hit, vec2f(block(b, vec3f(0.06, 0.42, 1.0), 0.03), RAIL));
    for (var i = 0; i < 3; i++) {
        let t = vec3f(abs(p.x) - array(9.5, 12.0, 8.0)[i], p.y, p.z - array(-13.0, -27.0, -44.0)[i]);
        hit = nearer(hit, vec2f(limb(t, vec3f(0.0), vec3f(0.0, 9.0, 0.0), 0.2, 0.12), STEEL));
        let l = turn_x(t - vec3f(0.0, 9.6, 0.1), 0.25);
        hit = nearer(hit, vec2f(block(l, vec3f(1.7, 1.0, 0.1), 0.05), STEEL));
        let g = vec3f(l.x - clamp(round(l.x / 0.62), -2.0, 2.0) * 0.62, l.y - clamp(round(l.y / 0.6), -1.0, 1.0) * 0.6, l.z - 0.12);
        hit = nearer(hit, vec2f(drum(turn_x(g, 1.5708), 0.23, 0.05, 0.02), LIGHT));
    }
    // The finish, a long way off.
    let f = p - vec3f(0.0, 0.0, -42.0);
    hit = nearer(hit, vec2f(limb(vec3f(abs(f.x), f.yz), vec3f(3.2, 0.0, 0.0), vec3f(3.2, 4.4, 0.0), 0.16, 0.16), STEEL));
    return nearer(hit, vec2f(block(f - vec3f(0.0, 4.1, 0.0), vec3f(3.3, 0.55, 0.1), 0.05), TAPE));
}

fn paint(cell: i32, what: f32, p: vec3f, n: vec3f) -> Paint {
    if what >= 60.0 {
        // Running kit: a vest in the player's colour with a white sash.
        let who = clamp(i32(round(p.x / 1.75)) + 1, 0, 2);
        if what >= SHIRT {
            let sash = step(abs(fract((p.x * 0.7 + p.y) * 1.6) - 0.5), 0.1);
            return plain(mix(shirt_of(who), vec3f(0.95), sash), 0.45);
        }
        if what == SHORTS {
            return plain(mix(shirt_of(who) * 0.45, vec3f(0.9), step(abs(abs(p.x - f32(who - 1) * 1.75) - 0.14), 0.012)), 0.45);
        }
        return kid_paint(what, p, n, who);
    }
    if what >= FACE {
        return plain(skin_of(0), 0.2);
    }
    if what >= RIM_OF {
        return plain(vec3f(0.95), 0.6);
    }
    if what >= HOOD {
        let who = i32((what - HOOD) * 10.0 + 0.5);
        let band = step(abs(fract(p.y * 3.6) - 0.5), 0.14);
        return plain(mix(shirt_of(who), vec3f(0.95), band * 0.0), 0.8);
    }
    switch i32(what) {
        case 1: {
            if abs(p.x) > 2.72 {
                let mown = step(0.5, fract(p.z * 0.16));
                return plain(mix(hex(0x1E6A2Eu), hex(0x2F8A3Cu), mown) * (0.8 + 0.4 * bumps2(p.xz * vec2f(60.0, 20.0))), 0.1);
            }
            let grit = bumps2(p.xz * 90.0) * 0.5 + bumps2(p.xz * 14.0) * 0.5;
            let c = mix(hex(0x9A2E22u), hex(0xD04A32u), grit);
            let x = abs(fract((p.x + 0.875) / 1.75) - 0.5) * 1.75;
            let line = smoothstep(0.84, 0.845, x);
            return Paint(mix(c, vec3f(0.93), line), 0.55, 0.1);
        }
        case 3: {
            let s = floor(p.z / 5.0);
            let c = array(hex(0x1E5AE8u), hex(0xF2B01Eu), hex(0xE8342Eu), hex(0x18A06Au))[i32(hash1(s + 3.0) * 3.99)];
            let mark = step(abs(p.y - 0.45), 0.13) * step(0.35, fract(p.z * 0.9)) * step(0.2, fract(p.z / 5.0)) * step(fract(p.z / 5.0), 0.8);
            return plain(mix(c, vec3f(1.0), mark), 1.5);
        }
        case 4: {
            let x = p.x - clamp(round(p.x / 1.75), -1.0, 1.0) * 1.75;
            let c = step(0.5, fract((x + 0.66) / 0.33 * 0.5 + 0.25));
            return plain(mix(vec3f(0.97), hex(0x14181Fu), c), 0.7);
        }
        case 5: {
            return plain(hex(0xAAB4C0u), 0.8);
        }
        case 6: {
            return plain(hex(0xEAF3FFu), 7.0);
        }
        case 8: {
            let c = step(0.5, fract(p.x * 0.9)) + step(0.5, fract(p.y * 0.9));
            return plain(select(vec3f(0.95), hex(0x11151Cu), c == 1.0), 1.3);
        }
        default: {
            return plain(vec3f(0.4), 0.3);
        }
    }
}

fn lamps(cell: i32, p: vec3f, n: vec3f, eye: vec3f, color: vec3f, gloss: f32) -> vec3f {
    return lamp(p, n, eye, color, gloss, vec3f(-6.0, 6.0, -5.0), hex(0x8FB8FFu) * 1.3, 6.0) + lamp(p, n, eye, color, gloss, vec3f(6.0, 6.0, -5.0), hex(0xFFD0A0u) * 1.1, 6.0);
}

fn behind(cell: i32, way: vec3f, at: vec2f) -> vec4f {
    let up = way.y / length(way.xz);
    let round_ = atan2(way.x, -way.z);
    var c = mix(hex(0x1C2C5Au), hex(0x05091Au), smoothstep(0.1, 0.55, up));
    // The stands: rows of people, and a roof edge over them.
    let brim = 0.27 + 0.05 * abs(round_) - 0.02 * cos(round_ * 3.0);
    if up < brim {
        let g = vec2f(round_ * 74.0, up * 92.0);
        let row = floor(g.y);
        let id = vec2f(floor(g.x + 0.5 * (row % 2.0)), row);
        let q = vec2f(fract(g.x + 0.5 * (row % 2.0)) - 0.5, fract(g.y) - 0.5);
        let h = hash2(id);
        let shirt = array(hex(0xE8584Au), hex(0xF2C24Au), hex(0x4A8AE0u), hex(0xEDEFF4u), hex(0x3FAE7Au), hex(0x9A6AD8u))[i32(h * 5.99)];
        let body = smoothstep(0.42, 0.34, length((q + vec2f(0.0, 0.28)) * vec2f(1.0, 0.95)));
        let head = smoothstep(0.23, 0.18, length(q - vec2f(0.08 * (hash2(id + 3.0) - 0.5), 0.12 + 0.12 * hash2(id + 7.0))));
        var people = mix(hex(0x141A2Cu), shirt * 0.55, body);
        people = mix(people, skin_of(i32(hash2(id + 11.0) * 3.99)) * 0.9, head);
        let tier = smoothstep(0.012, 0.0, abs(up - 0.135)) ;
        people = mix(people, hex(0x2A4A9Au), tier);
        people *= 0.55 + 0.75 * smoothstep(0.0, 0.2, up);
        c = mix(people, hex(0x33507Fu), 0.22);
        // Flashes.
        c += vec3f(1.6) * step(0.988, hash2(id + 21.0)) * exp(-dot(q, q) * 14.0);
    } else if up < brim + 0.035 {
        c = mix(hex(0x6A86B8u), hex(0x1A2440u), smoothstep(brim, brim + 0.035, up));
    } else {
        let star = cells2(vec2f(round_, up) * 40.0);
        c += vec3f(0.7) * smoothstep(0.06, 0.0, star.x) * step(0.6, star.y);
    }
    return vec4f(c, 1.0);
}

fn picture(cell: i32, at: vec2f, aspect: f32) -> vec4f {
    return seen(cell, Stage(vec3f(0.0, 2.25, 5.3), vec3f(0.0, 0.95, -4.0), 0.43, vec3f(-0.4, 0.95, 0.7), hex(0xE6EEFFu) * 1.55, hex(0x5A78B8u) * 0.55, hex(0x9A4A3Au) * 0.35, 9.0, 70.0, hex(0x33507Fu), 0.008), at);
}
