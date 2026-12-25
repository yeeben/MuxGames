// A chrome diner at night. Picture 0 is its counter and its signs, with
// nothing where the camera picture shows. The rest are what falls: 1 a
// burger, 2 a donut, 3 fries, 4 a cookie, 5 a sock, 6 a fish bone and 7 a bug.

const CHROME = 1.0;
const TILE = 2.0;
const PINK = 3.0;
const CYAN = 4.0;
const KETCHUP = 5.0;
const MUSTARD = 6.0;
const CREAM = 7.0;
const SHAKE = 8.0;
const CHERRY = 9.0;
const STRAW = 10.0;
const BUN = 11.0;
const PATTY = 12.0;
const LETTUCE = 13.0;
const CHEESE = 14.0;
const TOMATO = 15.0;
const DOUGH = 16.0;
const ICING = 17.0;
const CARTON = 18.0;
const FRY = 19.0;
const SOCK = 20.0;
const SEED = 21.0;
const WHITE_TUBE = 22.0;
const SYRUP = 23.0;
const PAN_CAKE = 24.0;
const COOKIE = 25.0;
const CHIP = 26.0;
const BONE = 27.0;
const WING = 28.0;
const LEG = 29.0;

fn burger(p0: vec3f) -> vec2f {
    let p = turn_x(p0, 0.25);
    let r = length(p.xz);
    let a = atan2(p.z, p.x);
    var hit = vec2f(max(egg(p - vec3f(0.0, 0.18, 0.0), vec3f(0.8, 0.55, 0.8)), 0.16 - p.y) - 0.02, BUN);
    hit = nearer(hit, vec2f(drum(p + vec3f(0.0, 0.44, 0.0), 0.74, 0.13, 0.1), BUN));
    hit = nearer(hit, vec2f(drum(p + vec3f(0.0, 0.2, 0.0), 0.8, 0.095, 0.08) + 0.03 * bumps3(p * 13.0), PATTY));
    hit = nearer(hit, vec2f(max(abs(p.y - 0.1 - 0.05 * sin(a * 11.0) * smoothstep(0.5, 0.9, r)) - 0.022, r - 0.88 - 0.04 * sin(a * 7.0)) * 0.6, LETTUCE));
    hit = nearer(hit, vec2f(drum(p - vec3f(0.0, 0.03, 0.0), 0.78, 0.035, 0.02), TOMATO));
    let c = turn_y(p, 0.6);
    let droop = 0.25 * max(max(abs(c.x), abs(c.z)) - 0.6, 0.0) * 2.0;
    hit = nearer(hit, vec2f(block(c - vec3f(0.0, -0.075 - droop, 0.0), vec3f(0.68, 0.016, 0.68), 0.012) * 0.6, CHEESE));
    for (var i = 0; i < 16; i++) {
        let t = f32(i) * 2.4;
        let q = sqrt((f32(i) + 0.5) / 16.0) * 0.6;
        let y = 0.18 + 0.56 * sqrt(max(1.0 - q * q / 0.64, 0.0));
        hit = nearer(hit, vec2f(egg(turn_y(p - vec3f(cos(t) * q, y, sin(t) * q), t), vec3f(0.05, 0.022, 0.028)), SEED));
    }
    return hit;
}

fn donut(p0: vec3f) -> vec2f {
    let p = turn_x(p0, 1.0);
    let a = atan2(p.z, p.x);
    var hit = vec2f(ring(p, 0.52, 0.32), DOUGH);
    let drip = 0.03 + 0.07 * sin(a * 7.0) + 0.04 * sin(a * 12.0 + 1.0);
    hit = nearer(hit, vec2f(max(ring(p, 0.52, 0.345), drip - p.y) * 0.8 - 0.008, ICING));
    for (var i = 0; i < 26; i++) {
        let t = f32(i) * 2.4;
        let r = 0.52 + 0.2 * (hash1(f32(i)) - 0.5) * 1.5;
        let y = sqrt(max(0.355 * 0.355 - (r - 0.52) * (r - 0.52), 0.0));
        let q = turn_y(p - vec3f(cos(t) * r, y, sin(t) * r), f32(i) * 1.7);
        hit = nearer(hit, vec2f(limb(q, vec3f(-0.045, 0.0, 0.0), vec3f(0.045, 0.0, 0.0), 0.021, 0.021), 30.0 + f32(i % 4)));
    }
    return hit;
}

fn fries(p0: vec3f) -> vec2f {
    let p = turn_z(p0, -0.12);
    var hit = vec2f(9.0, FRY);
    for (var i = 0; i < 17; i++) {
        let h = f32(i);
        let q = turn_z(p - vec3f(-0.42 + 0.052 * h, 0.12 + 0.2 * hash1(h), 0.13 * (hash1(h + 4.0) - 0.5) * 2.0), 0.35 * (hash1(h + 8.0) - 0.5) - 0.028 * (h - 8.0));
        hit = nearer(hit, vec2f(block(q, vec3f(0.05, 0.5, 0.05), 0.012), FRY));
    }
    let taper = 0.46 + 0.16 * p.y;
    let lip = 0.16 + 0.5 * p.x * p.x;
    let box = max(max(abs(p.x) - taper, abs(p.z) - 0.2 - 0.04 * p.y), max(p.y - select(lip, lip + 0.2, p.z < 0.0), -0.82 - p.y));
    return nearer(hit, vec2f(max(box, -max(max(abs(p.x) - taper + 0.03, abs(p.z) - 0.17), -0.79 - p.y)) * 0.8, CARTON));
}

fn sock(p0: vec3f) -> vec2f {
    let p = turn_z(p0, 0.25);
    let bend = vec3f(0.02 * sin(p.y * 22.0), 0.0, 0.0);
    var d = join(limb(p + bend, vec3f(-0.12, 0.6, 0.0), vec3f(-0.1, -0.2, 0.0), 0.22, 0.2), limb(p, vec3f(-0.08, -0.32, 0.0), vec3f(0.46, -0.44, 0.0), 0.23, 0.2), 0.12);
    d += 0.02 * sin(p.y * 14.0 + 3.0 * p.x) * smoothstep(-0.3, 0.2, p.y);
    d = carve(d, egg(p - vec3f(-0.12, 0.88, 0.02), vec3f(0.18, 0.13, 0.18)), 0.03);
    // A hole, with a toe's worth of nothing in it.
    d = carve(d, ball(p - vec3f(0.5, -0.36, 0.2), 0.12), 0.02);
    return vec2f(d * 0.85, SOCK);
}

fn cookie(p0: vec3f) -> vec2f {
    let p = turn_x(p0, 1.05);
    let r = length(p.xz);
    var hit = vec2f((drum(p, 0.86, 0.13 * (1.0 - 0.35 * r * r), 0.1) - 0.05 * bumps3(p * 5.0)) * 0.8, COOKIE);
    for (var i = 0; i < 13; i++) {
        let t = f32(i) * 2.4;
        let q = sqrt((f32(i) + 0.4) / 13.0) * 0.78;
        let at = vec3f(cos(t) * q, 0.16 - 0.06 * q, sin(t) * q);
        hit = nearer(hit, vec2f(egg(turn_y(p - at, t * 3.0), vec3f(0.1, 0.075, 0.08)), CHIP));
    }
    return hit;
}

fn fish_bone(p: vec3f) -> vec2f {
    // A head with an eye like a button, a spine with ribs, and a tail.
    var d = limb(p, vec3f(-0.4, 0.0, 0.0), vec3f(0.62, 0.0, 0.0), 0.05, 0.035);
    let s = vec3f(p.x, abs(p.y), p.z);
    for (var i = 0; i < 4; i++) {
        let x = -0.2 + 0.2 * f32(i);
        d = join(d, limb(s, vec3f(x, 0.0, 0.0), vec3f(x + 0.12, 0.42 - 0.07 * f32(i), 0.0), 0.034, 0.026), 0.02);
    }
    d = join(d, limb(s, vec3f(0.6, 0.0, 0.0), vec3f(0.9, 0.34, 0.0), 0.04, 0.05), 0.03);
    d = join(d, limb(s, vec3f(0.6, 0.0, 0.0), vec3f(0.84, 0.13, 0.0), 0.03, 0.03), 0.03);
    d = join(d, egg(p - vec3f(-0.6, 0.0, 0.0), vec3f(0.32, 0.27, 0.16)), 0.03);
    d = carve(d, block(turn_z(p - vec3f(-0.94, -0.06, 0.0), 0.1), vec3f(0.16, 0.022, 0.3), 0.01), 0.01);
    var hit = vec2f(carve(d, ball(p - vec3f(-0.62, 0.08, 0.16), 0.085), 0.01), BONE);
    // Crossed out, as eyes of dead fish are.
    let e = turn_z(p - vec3f(-0.62, 0.08, 0.13), 0.7854);
    hit = nearer(hit, vec2f(min(block(e, vec3f(0.075, 0.016, 0.02), 0.006), block(e, vec3f(0.016, 0.075, 0.02), 0.006)), CHIP));
    return hit;
}

fn bug(p: vec3f) -> vec2f {
    // Seen from above, looking up at whoever is about to eat it.
    let s = vec3f(abs(p.x), p.y, p.z);
    var hit = vec2f(max(egg(p - vec3f(0.0, -0.16, 0.0), vec3f(0.46, 0.62, 0.36)), 0.012 - s.x) - 0.008, WING);
    hit = nearer(hit, vec2f(join(egg(p - vec3f(0.0, 0.42, 0.02), vec3f(0.34, 0.2, 0.26)), egg(p - vec3f(0.0, 0.6, 0.04), vec3f(0.22, 0.17, 0.18)), 0.05), LEG));
    for (var i = 0; i < 3; i++) {
        let y = 0.24 - 0.3 * f32(i);
        let knee = vec3f(0.68, y + 0.14 - 0.12 * f32(i), 0.16);
        hit = nearer(hit, vec2f(limb(s, vec3f(0.3, y, 0.0), knee, 0.05, 0.04), LEG));
        hit = nearer(hit, vec2f(limb(s, knee, vec3f(0.88, y - 0.08 - 0.16 * f32(i), -0.05), 0.04, 0.022), LEG));
    }
    hit = nearer(hit, vec2f(limb(s, vec3f(0.1, 0.7, 0.05), vec3f(0.36, 0.94, 0.12), 0.024, 0.02), LEG));
    hit = nearer(hit, vec2f(ball(s - vec3f(0.37, 0.94, 0.12), 0.05), WING));
    hit = nearer(hit, vec2f(ball(s - vec3f(0.12, 0.66, 0.17), 0.115), CREAM));
    return nearer(hit, vec2f(ball(p - vec3f(0.1 * sign(p.x), 0.69, 0.26), 0.05), CHIP));
}

fn bottle(p: vec3f) -> f32 {
    return min(join(drum(p - vec3f(0.0, 0.15, 0.0), 0.07, 0.15, 0.03), cone(p - vec3f(0.0, 0.34, 0.0), 0.055, 0.012, 0.06, 0.01), 0.03), drum(p - vec3f(0.0, 0.305, 0.0), 0.062, 0.012, 0.006));
}

fn map(cell: i32, p: vec3f) -> vec2f {
    switch cell {
        case 1: {
            return burger(p);
        }
        case 2: {
            return donut(p);
        }
        case 3: {
            return fries(p);
        }
        case 4: {
            return cookie(p);
        }
        case 5: {
            return sock(p);
        }
        case 6: {
            return fish_bone(p);
        }
        case 7: {
            return bug(p);
        }
        default: {}
    }
    // The counter: a checked top with a ribbed chrome edge.
    var hit = vec2f(block(p - vec3f(0.0, 0.44, 1.9), vec3f(3.0, 0.05, 0.34), 0.02), TILE);
    let e = p.yz - vec2f(0.45, 2.24);
    hit = nearer(hit, vec2f(block(vec3f(0.0, e.x, e.y), vec3f(1.0, 0.075, 0.03), 0.02) + 0.008 * sin(e.x * 130.0), CHROME));
    // Along the top, ribs of chrome with a neon tube each side of them.
    let t = p.yz - vec2f(1.8 - 0.1 * p.x * p.x, 1.55);
    hit = nearer(hit, vec2f((max(abs(t.x) - 0.11, abs(t.y) - 0.09) + 0.012 * sin(t.x * 90.0)) * 0.7, CHROME));
    hit = nearer(hit, vec2f((length(t - vec2f(-0.155, 0.05)) - 0.018) * 0.9, PINK));
    hit = nearer(hit, vec2f((length(t - vec2f(-0.215, 0.05)) - 0.012) * 0.9, CYAN));
    // A mouth in neon, hung from the middle.
    let m = p - vec3f(0.0, 1.4, 1.62);
    if length(m) < 0.5 {
        let x = abs(m.x);
        let lip = 0.13 - 0.9 * x * x - 0.035 * exp(-x * x * 500.0);
        let low = -0.13 + 0.75 * x * x;
        let end = max(x - 0.33, 0.0);
        let out = max(m.y - lip * (1.0 - end), low - m.y);
        hit = nearer(hit, vec2f((length(vec2f(abs(out), m.z)) - 0.014) * 0.6, PINK));
        let inner = max(m.y - lip * 0.55, low * 0.6 - m.y);
        hit = nearer(hit, vec2f((length(vec2f(abs(inner), m.z)) - 0.008) * 0.6, PINK));
        hit = nearer(hit, vec2f(limb(vec3f(x, m.yz), vec3f(0.0, 0.026, 0.0), vec3f(0.15, 0.012, 0.0), 0.008, 0.008), WHITE_TUBE));
        for (var i = 0; i < 2; i++) {
            let a = 0.045 + 0.055 * f32(i);
            hit = nearer(hit, vec2f(limb(vec3f(x, m.yz), vec3f(a, 0.024 - 0.05 * a, 0.0), vec3f(a, 0.052 - 0.1 * a, 0.0), 0.006, 0.006), WHITE_TUBE));
        }
        hit = nearer(hit, vec2f(limb(vec3f(x, m.yz), vec3f(0.28, 0.16, -0.03), vec3f(0.28, 0.4, -0.05), 0.006, 0.006), CHROME));
    }
    // Sauces, a milkshake, and a stack of pancakes.
    hit = nearer(hit, vec2f(bottle(p - vec3f(-0.24, 0.49, 1.84)), KETCHUP));
    hit = nearer(hit, vec2f(bottle(p - vec3f(-0.06, 0.49, 1.8)), MUSTARD));
    let n = p - vec3f(0.17, 0.59, 1.83);
    hit = nearer(hit, vec2f(block(n, vec3f(0.09, 0.1, 0.06), 0.012), CHROME));
    hit = nearer(hit, vec2f(block(n - vec3f(0.0, 0.1, 0.0), vec3f(0.06, 0.05, 0.012), 0.004), CREAM));
    let s = p - vec3f(-0.98, 0.49, 1.86);
    if length(s) < 1.0 {
        hit = nearer(hit, vec2f(cone(s - vec3f(0.0, 0.26, 0.0), 0.06, 0.115, 0.19, 0.01) + 0.004 * sin(atan2(s.z, s.x) * 14.0), SHAKE));
        hit = nearer(hit, vec2f(min(drum(s - vec3f(0.0, 0.015, 0.0), 0.085, 0.012, 0.008), limb(s, vec3f(0.0), vec3f(0.0, 0.1, 0.0), 0.024, 0.03)), SHAKE));
        var whip = 9.0;
        for (var i = 0; i < 4; i++) {
            let y = 0.46 + 0.045 * f32(i);
            whip = join(whip, ring(turn_x(s - vec3f(0.0, y, 0.0), 0.12), 0.085 - 0.024 * f32(i), 0.034), 0.012);
        }
        hit = nearer(hit, vec2f(whip, CREAM));
        hit = nearer(hit, vec2f(ball(s - vec3f(0.0, 0.645, 0.0), 0.038), CHERRY));
        hit = nearer(hit, vec2f(limb(s, vec3f(0.05, 0.4, 0.0), vec3f(0.17, 0.78, 0.0), 0.014, 0.014), STRAW));
    }
    let k = p - vec3f(0.95, 0.49, 1.84);
    if length(k) < 0.7 {
        hit = nearer(hit, vec2f(drum(k - vec3f(0.0, 0.012, 0.0), 0.24, 0.012, 0.008), CREAM));
        for (var i = 0; i < 5; i++) {
            let o = vec3f(0.018 * sin(f32(i) * 2.4), 0.055 + 0.048 * f32(i), 0.012 * cos(f32(i) * 1.9));
            hit = nearer(hit, vec2f(drum(k - o, 0.19, 0.024, 0.022), PAN_CAKE));
        }
        let a = atan2(k.z, k.x);
        let r = length(k.xz);
        let spill = 0.13 + 0.05 * sin(a * 5.0);
        hit = nearer(hit, vec2f(join(max(abs(k.y - 0.276) - 0.012, r - spill), max(abs(r - 0.195) - 0.012, max(k.y - 0.28, 0.24 - 0.16 * max(sin(a * 5.0), 0.0) - k.y)), 0.02) * 0.6, SYRUP));
        hit = nearer(hit, vec2f(block(turn_y(k - vec3f(0.0, 0.31, 0.0), 0.4), vec3f(0.04, 0.022, 0.04), 0.01), MUSTARD));
    }
    return hit;
}

fn paint(cell: i32, what: f32, p: vec3f, n: vec3f) -> Paint {
    switch i32(what) {
        case 1: {
            return Paint(hex(0x8C98A6u), 0.95, 0.72);
        }
        case 2: {
            let c = step(0.5, fract(p.x * 4.2)) + step(0.5, fract((p.z - 0.02) * 4.2));
            return Paint(select(hex(0xF4EFE2u), hex(0x16181Eu), c == 1.0), 0.95, 0.14);
        }
        case 3: {
            return plain(hex(0xFF4F9Eu), 4.5);
        }
        case 4: {
            return plain(hex(0x35E0FFu), 4.0);
        }
        case 22: {
            return plain(hex(0xF0F6FFu), 3.2);
        }
        case 5: {
            return plain(hex(0xD8231Cu), 0.85);
        }
        case 6: {
            return plain(hex(0xFFC222u), 0.85);
        }
        case 7: {
            return plain(hex(0xFFF6E6u), 0.45);
        }
        case 8: {
            return Paint(mix(hex(0xF7A8BEu), hex(0xFFD6DEu), bumps3(p * 9.0)), 0.95, 0.1);
        }
        case 9: {
            return plain(hex(0xD6122Eu), 0.95);
        }
        case 10: {
            return plain(mix(hex(0xF4F4F4u), hex(0xE8342Eu), step(0.5, fract(p.y * 13.0 + p.x * 4.0))), 0.6);
        }
        case 11: {
            return plain(mix(hex(0xC9722Au), hex(0xF0B45Eu), clamp(0.25 + 0.4 * n.y + 0.5 * bumps3(p * 4.0) - 0.5 * step(p.y, 0.19) * step(-0.3, p.y), 0.0, 1.0)), 0.6);
        }
        case 12: {
            return plain(mix(hex(0x3A1C10u), hex(0x7A452Au), bumps3(p * 22.0)), 0.45);
        }
        case 13: {
            return plain(mix(hex(0x5FA82Cu), hex(0xB9E06Au), bumps3(p * 11.0)), 0.5);
        }
        case 14: {
            return plain(hex(0xFFB61Eu), 0.5);
        }
        case 15: {
            return plain(hex(0xDC2E22u), 0.8);
        }
        case 16: {
            return plain(mix(hex(0xC67B34u), hex(0xEDB56Au), bumps3(p * 9.0)), 0.3);
        }
        case 17: {
            return plain(hex(0xFF7DB4u), 0.9);
        }
        case 18: {
            return plain(mix(hex(0xE8342Eu), hex(0xFFF3E0u), step(0.5, fract(p.x * 4.0 + 0.25))), 0.35);
        }
        case 19: {
            return plain(mix(hex(0xE8A93Au), hex(0xFFD978u), bumps3(p * 15.0)), 0.4);
        }
        case 20: {
            let q = turn_z(p, 0.25);
            var c = mix(hex(0xB9C48Eu), hex(0xE6E8C8u), bumps3(p * 8.0));
            c = mix(c, hex(0x7A9A3Au), step(0.5, fract(q.y * 6.0)) * step(0.12, q.y));
            c = mix(c, hex(0x5A6A2Au), smoothstep(0.5, 0.75, bumps3(p * 5.0 + 3.0)) * 0.7);
            return plain(c * (0.85 + 0.15 * sin(q.y * 90.0)), 0.0);
        }
        case 21: {
            return plain(hex(0xFFF0C8u), 0.4);
        }
        case 23: {
            return plain(hex(0x8A3E0Cu), 0.95);
        }
        case 24: {
            return plain(mix(hex(0xF4CF86u), hex(0xC27A32u), smoothstep(0.2, 0.7, abs(n.y))), 0.25);
        }
        case 25: {
            return plain(mix(hex(0xB9722Eu), hex(0xE8B468u), clamp(0.3 + 0.9 * bumps3(p * 4.0) - 0.35 * dot(p, p), 0.0, 1.0)), 0.15);
        }
        case 26: {
            return plain(hex(0x2E150Au), 0.7);
        }
        case 27: {
            return plain(mix(hex(0xF4EED6u), hex(0xC9BC8Eu), bumps3(p * 7.0)), 0.35);
        }
        case 28: {
            let spots = smoothstep(0.62, 0.66, bumps3(p * 5.0 + 2.0));
            return plain(mix(hex(0x5F9A1Eu), hex(0x2F5A12u), spots), 0.95);
        }
        case 29: {
            return plain(hex(0x2A3318u), 0.7);
        }
        case 30, 31, 32, 33: {
            return plain(array(hex(0x35C8F0u), hex(0xFFE23Au), hex(0xFFFFFFu), hex(0x7ADB4Au))[i32(what) - 30], 0.6);
        }
        default: {
            return plain(vec3f(0.5), 0.3);
        }
    }
}

fn lamps(cell: i32, p: vec3f, n: vec3f, eye: vec3f, color: vec3f, gloss: f32) -> vec3f {
    let x = clamp(p.x, -1.0, 1.0);
    return lamp(p, n, eye, color, gloss, vec3f(x, 1.35, 1.9), hex(0xFF4F9Eu) * 1.5, 0.45) + lamp(p, n, eye, color, gloss, vec3f(-1.5, 0.9, 2.6), hex(0x35C0FFu) * 1.3, 0.7) + lamp(p, n, eye, color, gloss, vec3f(0.3, 1.3, 2.6), hex(0xFFE0B8u) * 1.8, 0.8);
}

fn behind(cell: i32, way: vec3f, at: vec2f) -> vec4f {
    if at.x < 8.0 {
        return vec4f(0.0);
    }
    // What the chrome sees: a dark room with coloured signs.
    let k = way.y * 5.0;
    var c = mix(hex(0x241830u), hex(0x8AA0B8u), smoothstep(-0.2, 0.9, sin(k) * 0.5 + 0.5 * way.y));
    c += hex(0xFF4F9Eu) * 1.4 * exp(-pow((way.y - 0.35) * 9.0, 2.0)) + hex(0x35E0FFu) * exp(-pow((way.y - 0.1) * 12.0, 2.0));
    return vec4f(c, 1.0);
}

fn picture(cell: i32, at: vec2f, aspect: f32) -> vec4f {
    if aspect > 2.0 {
        // The library card is wider, and nearer to the counter.
        return seen(cell, Stage(vec3f(0.0, 1.25, 3.3), vec3f(0.0, 0.94, 0.0), 0.29, vec3f(-0.4, 0.9, 0.8), hex(0xFFE6D2u) * 0.55, hex(0x7A6AC0u) * 0.45, hex(0x603A50u) * 0.35, 6.0, 8.0, vec3f(0.0), 0.0), at);
    }
    return seen(cell, Stage(vec3f(0.0, 1.25, 3.3), vec3f(0.0, 0.86, 0.0), 0.44, vec3f(-0.4, 0.9, 0.8), hex(0xFFE6D2u) * 0.55, hex(0x7A6AC0u) * 0.45, hex(0x603A50u) * 0.35, 6.0, 8.0, vec3f(0.0), 0.0), at);
}
