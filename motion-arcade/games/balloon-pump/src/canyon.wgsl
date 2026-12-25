// A canyon's edge at dawn, for hot-air balloons to be pumped up on. Picture 0
// is the canyon. 1 is a balloon, whose cloth takes the colour it is drawn in,
// 2 a basket, and 3 and 4 a foot pump, up and trodden on.

const ROCK = 1.0;
const WICKER = 2.0;
const IRON = 4.0;
const CACTUS = 7.0;
const BLOOM = 8.0;
const SACK = 9.0;
const PEDAL = 10.0;
const LEATHER = 11.0;
const CLOTH = 20.0;

fn balloon(q: vec3f) -> vec2f {
    // Round above, drawn in to a skirt, with bulging gores.
    let a = atan2(q.x, q.z);
    let gore = 0.022 * abs(sin(a * 8.0));
    let low = clamp(-q.y / 1.25, 0.0, 1.0);
    var d = ball(q, 1.0);
    if q.y < 0.0 {
        d = max(length(q.xz) - sqrt(max(1.0 - low * low, 0.0)) * 0.75 - 0.25 * (1.0 - low), -q.y - 1.12);
        d = max(d, length(q.xz) - (1.0 - 0.72 * low * low));
    }
    let hit = vec2f((d - gore) * 0.6, CLOTH);
    return nearer(hit, vec2f(ring(q + vec3f(0.0, 1.12, 0.0), 0.27, 0.02), LEATHER));
}

fn basket(p: vec3f) -> vec2f {
    let b = turn_x(turn_y(p, 0.32), 0.14);
    var bin = max(block(b, vec3f(0.24, 0.17, 0.22), 0.05), -block(b - vec3f(0.0, 0.1, 0.0), vec3f(0.19, 0.17, 0.17), 0.04));
    bin -= 0.007 * sin(b.y * 75.0) * sign(sin((b.x + b.z) * 48.0));
    var hit = vec2f(bin * 0.7, WICKER);
    hit = nearer(hit, vec2f(block(vec3f(b.x, b.y - 0.17, b.z), vec3f(0.25, 0.022, 0.23), 0.02), LEATHER));
    let s = vec3f(abs(b.x), b.y, abs(b.z));
    // The burner, on four legs.
    hit = nearer(hit, vec2f(limb(s, vec3f(0.2, 0.17, 0.18), vec3f(0.05, 0.4, 0.05), 0.011, 0.011), IRON));
    hit = nearer(hit, vec2f(drum(b - vec3f(0.0, 0.42, 0.0), 0.075, 0.05, 0.02), PEDAL));
    return nearer(hit, vec2f(egg(s - vec3f(0.27, 0.0, 0.1), vec3f(0.045, 0.085, 0.05)), SACK));
}

// Bellows under a pedal, `down` from 0 to 1.
fn pump(p: vec3f, down: f32) -> vec2f {
    let f = turn_x(turn_y(p, -0.3), 0.25);
    let tall = mix(0.07, 0.035, down);
    let tilt = turn_z(f, mix(0.24, 0.03, down));
    var hit = vec2f(block(f - vec3f(0.0, 0.025, 0.0), vec3f(0.2, 0.025, 0.12), 0.015), IRON);
    hit = nearer(hit, vec2f((block(f - vec3f(0.02, 0.03 + tall, 0.0), vec3f(0.13, tall, 0.09), 0.02) + 0.014 * sin(f.y * 90.0)) * 0.7, LEATHER));
    return nearer(hit, vec2f(block(tilt - vec3f(0.03, mix(0.2, 0.12, down), 0.0), vec3f(0.2, 0.02, 0.11), 0.012), PEDAL));
}

// How each thing is fitted into its picture: where the middle of the picture
// is, and how much smaller the thing is than that.
fn fitted(cell: i32, p: vec3f) -> vec4f {
    switch cell {
        case 1: {
            return vec4f(p * 1.04 - vec3f(0.0, 0.06, 0.0), 1.04);
        }
        case 2: {
            return vec4f(p * 0.36 + vec3f(0.0, 0.15, 0.0), 0.36);
        }
        case 3, 4: {
            return vec4f(p * 0.17 + vec3f(0.02, 0.12, 0.0), 0.17);
        }
        default: {
            return vec4f(p, 1.0);
        }
    }
}

fn things(cell: i32, p: vec3f) -> vec2f {
    switch cell {
        case 1: {
            return balloon(p);
        }
        case 2: {
            return basket(p);
        }
        case 3, 4: {
            return pump(p, f32(cell - 3));
        }
        default: {
            return canyon(p);
        }
    }
}

fn map(cell: i32, p: vec3f) -> vec2f {
    let q = fitted(cell, p);
    let hit = things(cell, q.xyz);
    return vec2f(hit.x / q.w, hit.y);
}

fn canyon(p: vec3f) -> vec2f {
    // The ledge, with the canyon beyond it.
    let edge = -1.6 + 0.6 * cloud2(vec2f(p.x * 0.8, 2.0)) - 0.5 * smoothstep(1.5, 4.0, abs(p.x));
    let top = 0.05 * bumps2(p.xz * 2.0) + 0.02 * bumps2(p.xz * 9.0) + 0.12 * smoothstep(3.0, 4.6, abs(p.x));
    var hit = vec2f(max(p.y - top, edge - p.z + 0.1 * bumps3(p * 3.0)) * 0.7, ROCK);
    // Cacti, one of which has caught a hat.
    for (var i = 0; i < 2; i++) {
        let side = f32(i) * 2.0 - 1.0;
        let c = p - vec3f(3.45 * side, 0.05, 0.75 - 0.6 * f32(i));
        if length(c) < 1.6 {
            let ribs = 0.012 * sin(atan2(c.x, c.z) * 11.0);
            var d = limb(c, vec3f(0.0), vec3f(0.0, 0.95, 0.0), 0.14, 0.12);
            d = join(d, join(limb(c, vec3f(0.0, 0.4, 0.0), vec3f(-0.3 * side, 0.46, 0.0), 0.08, 0.08), limb(c, vec3f(-0.3 * side, 0.46, 0.0), vec3f(-0.32 * side, 0.8, 0.0), 0.08, 0.07), 0.05), 0.04);
            hit = nearer(hit, vec2f((d + ribs) * 0.8, CACTUS));
            hit = nearer(hit, vec2f(ball(c - vec3f(0.03, 1.08, 0.06), 0.055) + 0.01 * bumps3(p * 40.0), BLOOM));
        }
    }
    // Stones.
    let id = floor(p.xz / 0.7);
    let at = (id + 0.25 + 0.5 * vec2f(hash2(id), hash2(id + 4.0))) * 0.7;
    if hash2(id + 9.0) > 0.45 && at.y > -0.9 {
        let q = p - vec3f(at.x, 0.05, at.y);
        hit = nearer(hit, vec2f(select((egg(q, vec3f(0.09, 0.055, 0.075) * (0.5 + hash2(id + 6.0))) - 0.01 * bumps3(p * 22.0)) * 0.7, 0.35, length(q) > 0.45), ROCK));
    }
    return vec2f(select(hit.x, min(hit.x, 0.3), p.y < 0.3), hit.y);
}

fn strata(y: f32, x: f32) -> vec3f {
    let k = y * 7.0 + 0.35 * cloud2(vec2f(x * 1.5, y * 2.0));
    let band = hash1(floor(k));
    let c = mix(hex(0xB5502Eu), hex(0xF0A060u), band);
    return mix(c, hex(0x8E3A2Eu), smoothstep(0.75, 0.98, fract(k)) * 0.6);
}

fn paint(cell: i32, what: f32, at: vec3f, n: vec3f) -> Paint {
    let p = fitted(cell, at).xyz;
    if what >= CLOTH {
        let a = atan2(p.x, p.z) / 6.2831853 * 16.0;
        // Stripes, the player's colour and cream, and a belt with a zigzag
        // round the widest part.
        let stripe = step(0.5, fract(a * 0.5 + 0.25));
        let belt = step(abs(p.y + 0.02), 0.3);
        let zig = step(abs(fract(a * 0.5) - 0.5) * 0.52 - 0.13, p.y + 0.02);
        let mine = mix(1.0 - stripe, 1.0 - zig, belt);
        let c = mix(mix(hex(0xFFF3DAu), hex(0xFFC84Au), belt), vec3f(1.0 - 0.4 * belt), mine);
        let seam = smoothstep(0.47, 0.5, abs(fract(a) - 0.5));
        return Paint(c * (1.0 - 0.3 * seam), 0.25, mine);
    }
    switch i32(what) {
        case 1: {
            let c = select(strata(p.y, p.x + p.z), mix(hex(0xC8693Au), hex(0xF2B47Au), bumps2(p.xz * 3.0) * 0.6 + 0.4 * bumps2(p.xz * 30.0)), n.y > 0.6);
            return plain(c, 0.05);
        }
        case 2: {
            return plain(mix(hex(0x8A5626u), hex(0xDDA65Cu), bumps3(p * 38.0)), 0.25);
        }
        case 4: {
            return plain(hex(0x4A525Eu), 0.8);
        }
        case 7: {
            return plain(mix(hex(0x2E6B3Au), hex(0x7FB45Au), bumps3(p * 12.0)), 0.2);
        }
        case 8: {
            return plain(hex(0xFF5A8Au), 0.3);
        }
        case 9: {
            return plain(hex(0xD9BE8Eu) * (0.8 + 0.3 * bumps3(p * 60.0)), 0.05);
        }
        case 10: {
            return plain(hex(0xF2B42Au), 0.7);
        }
        default: {
            return plain(hex(0x7A3E1Eu), 0.4);
        }
    }
}

fn lamps(cell: i32, p: vec3f, n: vec3f, eye: vec3f, color: vec3f, gloss: f32) -> vec3f {
    return vec3f(0.0);
}

fn behind(cell: i32, way: vec3f, at: vec2f) -> vec4f {
    let up = way.y / length(way.xz);
    let round_ = atan2(way.x, -way.z);
    var c = mix(hex(0xFFD49Au), hex(0xFFA88Au), smoothstep(-0.02, 0.14, up));
    c = mix(c, hex(0x8AA4E0u), smoothstep(0.1, 0.4, up));
    c = mix(c, hex(0x3F6AC0u), smoothstep(0.35, 0.8, up));
    let sun = length(vec2f(round_ - 0.42, up - 0.06));
    c += hex(0xFFE0A0u) * (1.6 * smoothstep(0.045, 0.038, sun) + 0.5 * exp(-sun * 7.0));
    let cloud = cloud2(vec2f(round_ * 2.4 + 3.0, up * 12.0));
    c = mix(c, hex(0xFFE4CCu), smoothstep(0.5, 0.78, cloud) * smoothstep(0.03, 0.15, up) * 0.75);
    // Mesas, one behind another, each paler than the last.
    for (var i = 0; i < 4; i++) {
        let f = f32(i);
        let g = round_ * (2.3 + 0.9 * f) + f * 2.7;
        let id = floor(g);
        let x = abs(fract(g) - 0.5);
        let h = hash1(id + 5.0 * f);
        let step_ = smoothstep(0.42, 0.36, x + 0.015 * bumps2(vec2f(up * 60.0, f)));
        let slope = smoothstep(0.5, 0.3, x);
        let top = 0.03 - 0.055 * f + (0.05 + 0.09 * h) * step_ + 0.03 * slope + 0.004 * bumps2(vec2f(round_ * 60.0, f));
        let on_it = smoothstep(0.002, -0.002, up - top);
        let face = strata((up + 0.3) * 3.4 + 0.1 * f, round_ * 4.0);
        let lit = 0.65 + 0.5 * smoothstep(0.35, 0.65, bumps2(vec2f(round_ * 46.0, up * 7.0 + f)));
        let far = mix(hex(0xF2A88Eu), face * lit, 0.28 + 0.2 * f);
        c = mix(c, far, on_it);
    }
    // The river, at the bottom, catching the sun.
    let river = smoothstep(0.012, 0.0, abs(up + 0.21 + 0.03 * sin(round_ * 9.0)) - 0.012);
    c = mix(c, hex(0xFFE9C0u), river * 0.8);
    return vec4f(c, 1.0);
}

fn picture(cell: i32, at: vec2f, aspect: f32) -> vec4f {
    // The library card is wider, and closer.
    let wide = select(0.36, 0.2, aspect > 2.0);
    return seen(cell, Stage(vec3f(0.0, 1.75, 6.6), vec3f(0.0, 1.5, 0.0), wide, vec3f(0.7, 0.5, 0.55), hex(0xFFD6A0u) * 2.1, hex(0x9AAAE8u) * 0.75, hex(0xD08A60u) * 0.5, 8.0, 40.0, hex(0xFFB890u), 0.0025), at);
}
