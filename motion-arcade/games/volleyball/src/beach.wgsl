// Volleyball: a beach at the players' feet, with a crab to keep score.
// Pictures 1 to 3 are the balls.

const SAND = 1.0;
const SHELL = 2.0;
const CRAB = 3.0;
const EYEBALL = 4.0;
const PUPIL = 5.0;
const PAIL = 6.0;
const FROND = 7.0;
const CANVAS = 8.0;
const POLE = 9.0;
const STAR = 10.0;
const WHISTLE = 11.0;
const LEATHER = 12.0;
const CORD = 13.0;

fn crab(p0: vec3f) -> vec2f {
    let p = turn_y(p0, -0.25);
    let s = vec3f(abs(p.x), p.y, p.z);
    var body = egg(p, vec3f(0.2, 0.12, 0.13)) + 0.004 * bumps3(p * 60.0);
    // Claws, one up as if for a point.
    let up = turn_z(p - vec3f(0.27, 0.2, 0.06), -0.4);
    let down = turn_z(p - vec3f(-0.29, 0.06, 0.08), 0.7);
    for (var i = 0; i < 2; i++) {
        let q = select(down, up, i == 1);
        let claw = max(egg(q, vec3f(0.075, 0.11, 0.05)), -max(abs(q.x + 0.25 * q.y) - 0.012 - 0.18 * max(q.y, 0.0), -q.y + 0.02));
        body = min(body, claw);
    }
    body = min(body, min(limb(p, vec3f(0.16, 0.0, 0.05), vec3f(0.26, 0.12, 0.06), 0.035, 0.03), limb(p, vec3f(-0.16, 0.0, 0.05), vec3f(-0.25, 0.0, 0.07), 0.035, 0.03)));
    for (var i = 0; i < 3; i++) {
        let z = 0.05 - 0.07 * f32(i);
        let knee = vec3f(0.27 + 0.02 * f32(i), 0.02, z);
        body = min(body, min(limb(s, vec3f(0.14, -0.03, z * 0.7), knee, 0.024, 0.02), limb(s, knee, vec3f(0.33 + 0.02 * f32(i), -0.13, z), 0.02, 0.008)));
    }
    body = min(body, limb(s, vec3f(0.06, 0.08, 0.05), vec3f(0.07, 0.19, 0.07), 0.014, 0.012));
    var hit = vec2f(body, CRAB);
    hit = nearer(hit, vec2f(ball(s - vec3f(0.072, 0.21, 0.075), 0.042), EYEBALL));
    hit = nearer(hit, vec2f(ball(s - vec3f(0.066, 0.215, 0.108), 0.02), PUPIL));
    hit = nearer(hit, vec2f(max(ball(p - vec3f(0.0, -0.02, 0.145), 0.03), -ball(p - vec3f(0.0, 0.0, 0.18), 0.012)), WHISTLE));
    return hit;
}

fn dunes(p: vec2f) -> f32 {
    return 0.12 + 0.12 * bumps2(p * vec2f(1.3, 1.0) + 2.0) + 0.012 * sin(p.y * 38.0 + 7.0 * bumps2(p * 2.0)) + 0.1 * smoothstep(0.6, 1.7, abs(p.x));
}

fn frond(p: vec3f, long: f32) -> f32 {
    // Along x, drooping, with leaflets each side.
    let q = vec3f(p.x, p.y + 0.55 * p.x * p.x / long, p.z);
    let along = clamp(q.x / long, 0.0, 1.0);
    let wide = 0.24 * sqrt(max(sin(along * 3.0 + 0.14), 0.0));
    let slant = fract((q.x - abs(q.z) * 0.8) / 0.038) - 0.5;
    let leaf = max(max(abs(q.z) - wide, abs(q.y + abs(q.z) * 0.5) - 0.006), (abs(slant) - 0.33) * 0.03);
    return min(max(max(leaf, -q.x), q.x - long), limb(q, vec3f(0.0), vec3f(long, 0.0, 0.0), 0.014, 0.004)) * 0.5;
}

fn map(cell: i32, p: vec3f) -> vec2f {
    if cell > 0 {
        return vec2f(ball(p, 0.9), LEATHER);
    }
    var hit = vec2f(max((p.y - dunes(p.xz)) * 0.7, 0.9 - p.z), SAND);
    let c = p - vec3f(0.56, 0.5, 1.68);
    if length(c) < 0.6 {
        hit = nearer(hit, crab(c));
    } else {
        hit.x = min(hit.x, length(c) - 0.5);
    }
    // A pail with a spade in it, a shell and a starfish.
    let b = turn_z(p - vec3f(-0.98, 0.4, 1.66), 0.08);
    let pail = max(cone(b, 0.1, 0.145, 0.13, 0.01), -cone(b - vec3f(0.0, 0.03, 0.0), 0.09, 0.135, 0.13, 0.01));
    hit = nearer(hit, vec2f(pail, PAIL));
    hit = nearer(hit, vec2f(drum(b - vec3f(0.0, 0.08, 0.0), 0.13, 0.03, 0.02) + 0.01 * bumps3(b * 40.0), SAND));
    hit = nearer(hit, vec2f(limb(b, vec3f(0.03, 0.08, 0.0), vec3f(0.12, 0.34, 0.0), 0.014, 0.014), STAR));
    hit = nearer(hit, vec2f(limb(b, vec3f(0.08, 0.35, 0.0), vec3f(0.17, 0.32, 0.0), 0.017, 0.017), STAR));
    let s = turn_x(p - vec3f(-0.5, 0.3, 1.9), 0.9);
    let a = atan2(s.x, s.y);
    let arm = abs(fract(a / 1.2566 + 0.5) - 0.5) * 1.2566;
    let r = length(s.xy);
    hit = nearer(hit, vec2f(length(vec2f(max(r * cos(arm) - 0.085, 0.0) + r * sin(arm) * 1.4, s.z * 1.5)) * 0.55 - 0.02, STAR));
    let h = turn_y(turn_z(p - vec3f(0.12, 0.27, 1.95), 0.5), 0.6);
    hit = nearer(hit, vec2f((cone(h.yxz, 0.012, 0.055, 0.075, 0.01) - 0.006 * sin(h.x * 90.0)) * 0.7, SHELL));
    // Palm fronds over the top left, and a parasol over the right.
    for (var i = 0; i < 4; i++) {
        let q = turn_z(turn_y(p - vec3f(-1.55, 1.98, 1.3), array(0.35, -0.25, 0.1, -0.7)[i]), array(-0.1, -0.35, -0.75, -0.02)[i]);
        hit = nearer(hit, vec2f(frond(q, array(1.0, 0.95, 0.75, 0.8)[i]), FROND));
    }
    let u = turn_z(p - vec3f(1.42, 1.62, 1.2), -0.32);
    let dome = max(abs(length(u * vec3f(1.0, 1.35, 1.0) - vec3f(0.0, -0.3, 0.0)) - 0.62) - 0.007, -u.y - 0.02 + 0.03 * abs(sin(atan2(u.z, u.x) * 5.0)));
    hit = nearer(hit, vec2f(dome * 0.7, CANVAS));
    return nearer(hit, vec2f(limb(u, vec3f(0.0, 0.26, 0.0), vec3f(0.0, -1.8, 0.0), 0.016, 0.016), POLE));
}

fn paint(cell: i32, what: f32, p: vec3f, n: vec3f) -> Paint {
    switch i32(what) {
        case 1: {
            let grit = bumps3(p * 240.0);
            return plain(mix(hex(0xD9AC6Cu), hex(0xF7DDA6u), bumps2(p.xz * 6.0) * 0.5 + 0.5 * grit), 0.12);
        }
        case 2: {
            return plain(mix(hex(0xF6E1CFu), hex(0xD98C6Au), 0.5 + 0.5 * sin(p.x * 70.0)), 0.6);
        }
        case 3: {
            return plain(mix(hex(0xE0341Eu), hex(0xFF7A3Cu), bumps3(p * 18.0)), 0.7);
        }
        case 4: {
            return plain(vec3f(0.9), 0.95);
        }
        case 5: {
            return plain(vec3f(0.01), 0.95);
        }
        case 6: {
            return plain(mix(hex(0x1FA3C9u), hex(0xF7F3E4u), step(0.78, fract(p.y * 7.0))), 0.75);
        }
        case 7: {
            return plain(mix(hex(0x3F9430u), hex(0xA6D24Eu), bumps3(p * 6.0)), 1.12);
        }
        case 8: {
            let u = turn_z(p - vec3f(1.42, 1.62, 1.2), -0.32);
            return plain(mix(hex(0xFFF4E0u), hex(0xF2563Bu), step(0.5, fract(atan2(u.z, u.x) / 6.2831853 * 5.0))), 0.08);
        }
        case 9: {
            return plain(hex(0xEFE6D2u), 0.4);
        }
        case 10: {
            return plain(mix(hex(0xF2A03Cu), hex(0xF7C35Au), bumps3(p * 50.0)), 0.2);
        }
        case 11: {
            return plain(hex(0xF0B52Eu), 0.95);
        }
        case 12: {
            // Eighteen panels in six sets of three, as a volleyball has.
            let q = turn_y(turn_x(turn_z(p / 0.9, 0.5), 0.55), f32(cell) * 1.1 + 0.4);
            let a = abs(q);
            var uv = q.xy;
            var face = 0.0;
            if a.x > a.y && a.x > a.z {
                uv = q.yz / a.x;
            } else if a.y > a.z {
                uv = q.zx / a.y;
                face = 1.0;
            } else {
                uv = q.xy / a.z;
                face = 2.0;
            }
            let strip = floor((uv.x + 1.0) * 1.5);
            let seam = min(abs(fract((uv.x + 1.0) * 1.5) - 0.5), 0.5);
            let rim = max(abs(uv.x), abs(uv.y));
            let gap = max(smoothstep(0.455, 0.49, seam), smoothstep(0.96, 0.99, rim));
            let bright = array(hex(0xFFC21Eu), hex(0xF7F4EAu), hex(0x2468E0u), hex(0xF7F4EAu), hex(0xF2412Eu), hex(0xFFC21Eu), hex(0x14A06Au), hex(0xFF8A2Eu), hex(0xF7F4EAu))[(i32(strip) + i32(face)) % 3 + 3 * (cell - 1)];
            let pores = 0.93 + 0.1 * bumps3(p * 70.0);
            return plain(bright * pores * (1.0 - 0.75 * gap), 0.5 * (1.0 - gap));
        }
        default: {
            return plain(hex(0xEEE8DAu), 0.1);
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
    return seen(cell, Stage(vec3f(0.0, 1.25, 3.3), vec3f(0.0, 0.86, 0.0), 0.44, vec3f(-0.6, 0.8, 0.5), hex(0xFFE7BCu) * 2.7, hex(0xA9D4F5u) * 0.85, hex(0xE0B070u) * 0.45, 12.0, 8.0, vec3f(0.0), 0.0), at);
}
