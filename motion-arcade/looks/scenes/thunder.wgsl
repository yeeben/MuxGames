// Drum Roll: the two drums that make the thunder, on top of the clouds. The
// moon has the player's face.

const PUFF = 1.0;
const SKINS = 2.0;
const SHELL = 3.0;
const GOLD = 4.0;
const CORD = 5.0;
const MOON = 6.0;
const GONG = 7.0;
const EYEBALL = 8.0;
const PUPIL = 9.0;
const LIPS = 10.0;
const CAP = 11.0;
const BOBBLE = 12.0;
const GREY = 13.0;

const MOON_AT = vec3f(0.0, 2.2, -1.5);

fn swell(p: vec2f) -> f32 {
    return 0.02 + 0.22 * cloud2(p * 0.7) + 0.3 * smoothstep(1.6, 3.4, abs(p.x)) + 0.25 * smoothstep(-1.0, -4.0, p.y) - 0.1 * smoothstep(1.6, 2.6, p.y);
}

// Domes of cloud packed side by side, `size` across, from above.
fn domes(p: vec2f, size: f32) -> f32 {
    let d = cells2(p / size).x;
    return sqrt(max(1.0 - 1.5 * d * d, 0.0)) * size;
}

fn grump(p0: vec3f, side: f32) -> vec2f {
    // A small storm cloud with a face, cheeks full of wind.
    let p = turn_y(p0, -0.5 * side);
    var d = egg(p, vec3f(0.42, 0.24, 0.24));
    d = join(d, ball(p - vec3f(-0.2, 0.17, -0.02), 0.2), 0.05);
    d = join(d, ball(p - vec3f(0.14, 0.2, -0.02), 0.24), 0.05);
    d = join(d, ball(p - vec3f(0.38, 0.03, 0.0), 0.17), 0.05);
    d = join(d, ball(p - vec3f(-0.4, 0.0, 0.0), 0.18), 0.05);
    let s = vec3f(abs(p.x), p.y, p.z);
    d = join(d, ball(s - vec3f(0.19, -0.02, 0.21), 0.09), 0.04);
    var hit = vec2f(d + 0.02 * bumps3(p * 9.0), GREY);
    hit = nearer(hit, vec2f(egg(s - vec3f(0.095, 0.13, 0.215), vec3f(0.05, 0.06, 0.035)), EYEBALL));
    hit = nearer(hit, vec2f(ball(s - vec3f(0.085, 0.12, 0.245), 0.024), PUPIL));
    hit = nearer(hit, vec2f(limb(s, vec3f(0.035, 0.175, 0.26), vec3f(0.155, 0.225, 0.22), 0.017, 0.017), PUPIL));
    return nearer(hit, vec2f(ring(turn_x(p - vec3f(0.0, -0.015, 0.285), 1.5708), 0.04, 0.02), LIPS));
}

fn drummed(p: vec3f) -> vec2f {
    // Tipped a little towards the player.
    let q = turn_x(p, 0.16);
    let r = length(q.xz);
    let belly = 0.86 + 0.09 * (1.0 - pow(abs(q.y) / 0.5, 2.0));
    var hit = vec2f(max(r - belly, abs(q.y) - 0.48) * 0.85, SHELL);
    hit = nearer(hit, vec2f(drum(q - vec3f(0.0, 0.5, 0.0), 0.86, 0.03, 0.02), SKINS));
    hit = nearer(hit, vec2f(ring(q - vec3f(0.0, 0.47, 0.0), 0.9, 0.045), GOLD));
    hit = nearer(hit, vec2f(ring(q + vec3f(0.0, 0.42, 0.0), 0.9, 0.05), GOLD));
    // Studs round the rim, and cords in a zigzag.
    let a = atan2(q.x, q.z);
    let n = round(a / 6.2831853 * 26.0) / 26.0 * 6.2831853;
    hit = nearer(hit, vec2f(ball(q - vec3f(sin(n) * 0.9, 0.36, cos(n) * 0.9), 0.034), GOLD));
    let zig = abs(fract(a / 6.2831853 * 13.0) - 0.5) * 2.0;
    let y = mix(-0.36, 0.3, zig);
    hit = nearer(hit, vec2f(max(length(vec2f(r - belly - 0.012, (q.y - y) * 0.42)) - 0.018, abs(q.y) - 0.42) * 0.7, CORD));
    return hit;
}

fn map(cell: i32, p: vec3f) -> vec2f {
    var hit = drummed(vec3f(abs(p.x) - 1.12, p.y - 0.52, p.z - 0.55));
    // A sea of cloud.
    var sea = p.y - swell(p.xz);
    if sea < 0.75 {
        let lean = p.xz + 0.12 * vec2f(sin(p.y * 5.0), cos(p.y * 4.0));
        sea = sea + 0.3 - 0.42 * domes(lean, 0.95) - 0.34 * domes(lean + 5.0, 0.42) - 0.3 * domes(lean + 9.0, 0.19);
        sea -= 0.02 * bumps3(p * 13.0);
    } else {
        sea -= 0.45;
    }
    hit = nearer(hit, vec2f(sea * 0.42, PUFF));
    // The moon, with a nightcap, and a gong on a cord under it.
    let m = p - MOON_AT;
    hit = nearer(hit, vec2f(ball(m, 0.56) + 0.012 * bumps3(m * 6.0), MOON));
    let c = turn_z(m - vec3f(0.12, 0.42, 0.0), -0.3);
    hit = nearer(hit, vec2f(max(egg(c, vec3f(0.42, 0.4, 0.42)), -c.y), CAP));
    hit = nearer(hit, vec2f(limb(c, vec3f(0.06, 0.24, 0.0), vec3f(0.62, 0.24, 0.1), 0.22, 0.05), CAP));
    hit = nearer(hit, vec2f(ring(c, 0.42, 0.075) + 0.012 * bumps3(p * 40.0), EYEBALL));
    hit = nearer(hit, vec2f(ball(c - vec3f(0.68, 0.2, 0.1), 0.1) + 0.015 * bumps3(p * 40.0), EYEBALL));
    let g = turn_x(p - vec3f(0.0, 0.98, -0.5), 1.35);
    let r = length(g.xz);
    hit = nearer(hit, vec2f((drum(g, 0.44, 0.02, 0.015) - 0.05 * smoothstep(0.16, 0.0, r) - 0.008 * sin(r * 60.0)) * 0.7, GONG));
    hit = nearer(hit, vec2f(limb(vec3f(abs(p.x), p.y, p.z), vec3f(0.16, 1.4, -0.55), vec3f(0.3, 1.86, -1.3), 0.014, 0.014), CORD));
    hit = nearer(hit, grump((p - vec3f(-2.75, 1.82, -0.9)) / 1.05, -1.0));
    return nearer(hit, grump((p - vec3f(2.75, 2.25, -0.9)) / 1.05, 1.0));
}

fn paint(cell: i32, what: f32, p: vec3f, n: vec3f) -> Paint {
    switch i32(what) {
        case 1: {
            return plain(mix(hex(0xA9B6EAu), hex(0xF6F6FFu), smoothstep(-0.2, 0.8, n.y)), 1.16);
        }
        case 13: {
            return plain(mix(hex(0x4A5688u), hex(0x93A2D8u), smoothstep(-0.4, 0.9, n.y)), 1.05);
        }
        case 2: {
            let q = vec2f(abs(p.x) - 1.12, p.z - 0.55);
            let r = length(q);
            // A swirl painted on the skin.
            let a = atan2(q.y, q.x * sign(p.x));
            let s = abs(fract((a / 6.2831853 + r * 2.4) * 3.0 / 3.0) - 0.5);
            let mark = smoothstep(0.34, 0.37, s) * smoothstep(0.52, 0.49, r) * smoothstep(0.04, 0.07, r);
            let c = select(hex(0x2A62D8u), hex(0xD8342Eu), p.x < 0.0);
            let skin = mix(hex(0xF4E3BEu), hex(0xE0C38Cu), bumps2(q * 7.0) * 0.6 + 0.4 * smoothstep(0.6, 0.86, r));
            return plain(mix(skin, c, mark * 0.9), 0.35);
        }
        case 3: {
            let c = select(hex(0x1E4FC0u), hex(0xC4241Eu), p.x < 0.0);
            let bolt_ = abs(p.y - 0.5);
            return plain(c * (0.8 + 0.3 * grain_of(vec2f(p.x * 3.0, p.y))), 0.95);
        }
        case 4: {
            return Paint(hex(0xE8AE3Au), 0.95, 0.15);
        }
        case 5: {
            return plain(hex(0xFFF0D0u), 0.3);
        }
        case 6: {
            let seas = smoothstep(0.5, 0.7, cloud3(p * 2.4));
            return plain(mix(hex(0xFFEFC0u), hex(0xE8C98Au), seas), 1.75);
        }
        case 7: {
            let r = length(p.xy - vec2f(0.0, 0.98));
            let a = atan2(p.y - 0.98, p.x);
            // A sun, beaten into it.
            let ray = smoothstep(0.0, 0.05, 0.32 + 0.06 * sin(a * 12.0) - r) * smoothstep(0.17, 0.2, r);
            return Paint(mix(hex(0xC8842Eu), hex(0xFFD46Au), ray) * (0.85 + 0.25 * bumps3(p * 26.0)), 0.95, 0.12);
        }
        case 8: {
            return plain(vec3f(0.95), 0.6);
        }
        case 9: {
            return plain(vec3f(0.015), 0.9);
        }
        case 10: {
            return plain(hex(0x39406Au), 0.4);
        }
        default: {
            return plain(mix(hex(0x3A5AC8u), hex(0xF7D25Au), step(0.72, fract(p.x * 3.3 + p.y * 5.2))), 0.15);
        }
    }
}

fn lamps(cell: i32, p: vec3f, n: vec3f, eye: vec3f, color: vec3f, gloss: f32) -> vec3f {
    var c = lamp(p, n, eye, color, gloss, MOON_AT + vec3f(0.0, 0.1, 1.2), hex(0xFFE0A0u) * 1.5, 1.3);
    // The flash, on the drum that has just been struck.
    c += lamp(p, n, eye, color, gloss, vec3f(-1.0, 1.9, 0.9), hex(0xA8C0FFu) * 1.8, 0.9);
    // Something lilac under the clouds.
    return c + lamp(p, n, eye, color, gloss, vec3f(2.6, 0.3, 1.8), hex(0xB06AFFu) * 0.9, 1.2);
}

fn behind(cell: i32, way: vec3f, at: vec2f) -> vec4f {
    let up = way.y / length(way.xz);
    let round_ = atan2(way.x, -way.z);
    var c = mix(hex(0x5A4AB0u), hex(0x1A2068u), smoothstep(-0.1, 0.3, up));
    c = mix(c, hex(0x080C30u), smoothstep(0.2, 0.7, up));
    let milk = cloud2(vec2f(round_ * 3.0 + up * 2.0, up * 5.0 - round_));
    c += hex(0x6A5AE0u) * 0.5 * smoothstep(0.45, 0.8, milk);
    for (var i = 0; i < 2; i++) {
        let star = cells2(vec2f(round_, up) * (24.0 + 22.0 * f32(i)) + 5.0 * f32(i));
        c += mix(vec3f(1.0), hex(0xFFE3A0u), star.y) * smoothstep(0.075, 0.0, star.x) * step(0.35, star.y) * 1.3;
    }
    return vec4f(c, 1.0);
}

fn picture(cell: i32, at: vec2f, aspect: f32) -> vec4f {
    return seen(cell, Stage(vec3f(0.0, 2.05, 5.0), vec3f(0.0, 1.3, 0.0), 0.37, vec3f(-0.4, 0.8, 0.7), hex(0xB8C8FFu) * 0.8, hex(0x6A7AD8u) * 0.6, hex(0x5A4A9Au) * 0.5, 5.0, 24.0, hex(0x3A3A98u), 0.03), at);
}
