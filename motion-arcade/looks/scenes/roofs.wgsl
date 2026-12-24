// Hurdles, a third theme: cat burglars over the rooftops at dusk.

const TILE = 1.0;
const BRICK = 2.0;
const POT = 3.0;
const COPING = 4.0;
const LINE = 5.0;
const WASHING = 6.0;
const BIRD = 7.0;
const BEAK = 8.0;
const WALLS = 9.0;
const PIPE = 10.0;
const PUPIL = 11.0;
const LEDGE = 12.0;

fn row_z(z: f32) -> f32 {
    let first = -0.4;
    let n = clamp(round((first - z) / 7.0), 0.0, 5.0);
    return first - 7.0 * n;
}

fn pigeon(p: vec3f) -> vec2f {
    var d = join(egg(p - vec3f(0.0, 0.12, 0.0), vec3f(0.15, 0.1, 0.09)), ball(p - vec3f(0.13, 0.25, 0.0), 0.055), 0.07);
    d = join(d, egg(turn_z(p - vec3f(-0.19, 0.09, 0.0), 0.2), vec3f(0.11, 0.025, 0.05)), 0.03);
    var hit = vec2f(d, BIRD);
    hit = nearer(hit, vec2f(egg(p - vec3f(0.2, 0.245, 0.0), vec3f(0.035, 0.012, 0.012)), BEAK));
    return nearer(hit, vec2f(ball(vec3f(p.x, p.y, abs(p.z)) - vec3f(0.15, 0.265, 0.045), 0.014), PUPIL));
}

fn map(cell: i32, p: vec3f) -> vec2f {
    // A flat roof to run along, with a parapet, high over the street.
    var hit = vec2f(max(p.y, abs(p.x) - 3.0), TILE);
    let e = vec3f(abs(p.x) - 3.0, p.y, 0.0);
    hit = nearer(hit, vec2f(block(e - vec3f(0.0, 0.1, 0.0), vec3f(0.16, 0.16, 1.0), 0.03), COPING));
    hit = nearer(hit, vec2f(max(abs(p.x) - 3.05, p.y + 0.02), WALLS));
    // Rows of low chimney walls with a pale top: what there is to jump.
    let lane = clamp(round(p.x / 1.75), -1.0, 1.0);
    let q = p - vec3f(lane * 1.75, 0.0, row_z(p.z));
    hit = nearer(hit, vec2f(block(q - vec3f(0.0, 0.33, 0.0), vec3f(0.6, 0.34, 0.15), 0.015), BRICK));
    hit = nearer(hit, vec2f(block(q - vec3f(0.0, 0.7, 0.0), vec3f(0.67, 0.045, 0.21), 0.015), LEDGE));
    let c = vec3f(q.x - clamp(round(q.x / 0.42), -1.0, 1.0) * 0.42, q.y - 0.82, q.z);
    hit = nearer(hit, vec2f(max(cone(c, 0.12, 0.095, 0.11, 0.01), -drum(c - vec3f(0.0, 0.06, 0.0), 0.065, 0.1, 0.0)), POT));
    hit = nearer(hit, vec2f(ring(c - vec3f(0.0, 0.1, 0.0), 0.098, 0.022), POT));
    hit = nearer(hit, runner(p, vec3f(-1.75, 0.0, 0.15), 0.72, 0, 0.6, 1));
    hit = nearer(hit, runner(p, vec3f(0.0, 0.0, 0.55), 0.72, 1, 0.05, 1));
    hit = nearer(hit, runner(p, vec3f(1.75, 0.0, 0.1), 0.72, 2, 0.66, 1));
    // Houses across the street on both sides, with steep roofs.
    let block_z = 6.0;
    let id = round(p.z / block_z);
    let side = sign(p.x);
    let h = vec3f(abs(p.x) - 8.2, p.y, p.z - id * block_z);
    let tall = -0.4 + 1.9 * hash2(vec2f(id, side));
    hit = nearer(hit, vec2f(block(h - vec3f(0.0, tall - 5.0, 0.0), vec3f(2.0, 5.0, 2.8), 0.02), WALLS));
    let roof = max(dot(vec2f(abs(h.z) - 3.0, h.y - tall), normalize(vec2f(1.0, 1.0))), max(abs(h.x) - 2.15, tall - 0.05 - h.y));
    hit = nearer(hit, vec2f(roof * 0.8, TILE));
    let k = h - vec3f(-0.8, tall + 2.0, 1.1);
    hit = nearer(hit, vec2f(block(k, vec3f(0.3, 1.0, 0.28), 0.02), BRICK));
    hit = nearer(hit, vec2f(cone(vec3f(k.x, k.y - 1.15, abs(k.z) - 0.13), 0.1, 0.08, 0.17, 0.01), POT));
    // Washing hung across, high up.
    let w = p - vec3f(0.0, 4.5 - 0.25 * cos(p.x * 0.5) + 0.2, -9.5);
    hit = nearer(hit, vec2f(max(length(w.yz) - 0.018, abs(p.x) - 6.4), LINE));
    let n = clamp(round(p.x / 1.05), -4.0, 4.0);
    let t = vec3f(p.x - n * 1.05, w.y + 0.42, w.z - 0.07 * sin(p.x * 6.0 + p.y * 2.0));
    var cloth = block(t, vec3f(0.34, 0.4, 0.012), 0.01);
    if i32(abs(n)) % 2 == 1 {
        // Long johns.
        cloth = min(block(t - vec3f(0.0, 0.24, 0.0), vec3f(0.24, 0.17, 0.012), 0.01), block(vec3f(abs(t.x) - 0.13, t.y + 0.22, t.z), vec3f(0.095, 0.36, 0.012), 0.01));
    }
    hit = nearer(hit, vec2f(cloth * 0.75, WASHING));
    // Pigeons on the parapet.
    for (var i = 0; i < 4; i++) {
        let at = array(vec3f(-3.0, 0.27, -1.6), vec3f(-3.0, 0.27, -3.1), vec3f(3.0, 0.27, -2.4), vec3f(3.0, 0.27, -5.6))[i];
        hit = nearer(hit, pigeon(turn_y(p - at, array(0.5, -0.3, 2.7, 2.3)[i]) / 1.35) * vec2f(1.35, 1.0));
    }
    return hit;
}

fn paint(cell: i32, what: f32, p: vec3f, n: vec3f) -> Paint {
    if what >= 60.0 {
        let who = clamp(i32(round(p.x / 1.75)) + 1, 0, 2);
        if what >= SHIRT {
            // A burglar's hoops, in the player's colour.
            return plain(mix(shirt_of(who), vec3f(0.93), step(0.5, fract(p.y * 5.2))), 0.12);
        }
        if what == SHORTS {
            return plain(hex(0x1C2030u), 0.2);
        }
        return kid_paint(what, p, n, who);
    }
    if what >= FACE {
        return plain(skin_of(0), 0.2);
    }
    if what >= RIM_OF {
        let who = i32((what - RIM_OF) * 10.0 + 0.5);
        return plain(shirt_of(who), 0.5);
    }
    if what >= HOOD {
        let who = i32((what - HOOD) * 10.0 + 0.5);
        let coat = array(hex(0x2B2E3Cu), hex(0xE08A34u), hex(0x8C94A4u))[who];
        let mark = smoothstep(0.35, 0.65, abs(sin(p.y * 17.0 + 2.0 * bumps3(p * 6.0))));
        return plain(coat * (0.72 + 0.4 * mark) * (0.8 + 0.4 * bumps3(p * vec3f(60.0, 20.0, 60.0))), 0.3);
    }
    switch i32(what) {
        case 1: {
            if n.y > 0.98 {
                // Lead sheets, with a rolled seam between them and puddles.
                let x = abs(fract((p.x + 0.875) / 1.75) - 0.5) * 1.75;
                let z = abs(fract(p.z / 2.4) - 0.5) * 2.4;
                let seam = max(smoothstep(0.83, 0.86, x), smoothstep(1.17, 1.19, z));
                let wet = smoothstep(0.5, 0.62, cloud2(p.xz * 0.8 + 4.0));
                let c = mix(hex(0x46506Eu), hex(0x6B7694u), bumps2(p.xz * 6.0) * 0.6 + 0.4 * bumps2(p.xz * 60.0));
                return Paint(mix(c, hex(0xC9D2EAu), seam * 0.75), mix(0.35, 0.95, wet), 0.38 * wet);
            }
            let u = vec2f(p.z * 2.2, p.y * 3.1);
            let row = floor(u.y);
            let q = vec2f(fract(u.x + 0.5 * (row % 2.0)) - 0.5, fract(u.y));
            let edge = smoothstep(0.25, 0.0, q.y) + smoothstep(0.42, 0.5, abs(q.x));
            return plain(mix(hex(0xA84A34u), hex(0xD9744Au), hash2(vec2f(floor(u.x + 0.5 * (row % 2.0)), row))) * (1.0 - 0.5 * clamp(edge, 0.0, 1.0)), 0.2);
        }
        case 2: {
            let u = vec2f((p.x + p.z) * 4.6, p.y * 10.5);
            let row = floor(u.y);
            let q = vec2f(fract(u.x + 0.5 * (row % 2.0)), fract(u.y));
            let mortar = max(smoothstep(0.9, 0.95, q.x), smoothstep(0.82, 0.9, q.y));
            let c = mix(hex(0x8E3B2Au), hex(0xC4603Eu), hash2(vec2f(floor(u.x + 0.5 * (row % 2.0)), row)));
            return plain(mix(c * (0.8 + 0.3 * bumps3(p * 40.0)), hex(0xCDBFA8u), mortar), 0.05);
        }
        case 3: {
            return plain(mix(hex(0xC9693Au), hex(0xE88E54u), bumps3(p * 9.0)), 0.25);
        }
        case 4: {
            return plain(mix(hex(0x9A93A0u), hex(0xC4BCC0u), bumps3(p * 12.0)), 0.1);
        }
        case 12: {
            return plain(hex(0xFFF2D8u), 1.2);
        }
        case 5: {
            return plain(hex(0xE8E0D0u), 0.1);
        }
        case 6: {
            let id = i32(clamp(round(p.x / 1.05), -4.0, 4.0)) + 4;
            let c = array(hex(0xF7F1E4u), hex(0xE8584Au), hex(0x5AA0E0u), hex(0xF7F1E4u), hex(0xF2C24Au), hex(0xF7F1E4u), hex(0x6AC09Au), hex(0xE8584Au), hex(0xF7F1E4u))[id];
            return plain(mix(c, vec3f(0.95), step(0.8, fract(p.y * 5.0)) * step(0.5, f32(id % 2))), 0.1);
        }
        case 7: {
            return plain(mix(hex(0x6A7488u), mix(hex(0x3FA08Au), hex(0x8A5AB0u), bumps3(p * 20.0)), smoothstep(0.42, 0.55, p.y)), 0.4);
        }
        case 8: {
            return plain(hex(0xF2A03Cu), 0.4);
        }
        case 9: {
            // House fronts, with some windows lit.
            let u = vec2f(p.z / 1.4, p.y / 1.7 + 0.2);
            let id = floor(u);
            let q = abs(fract(u) - 0.5);
            let pane = step(q.x, 0.23) * step(q.y, 0.3) * step(3.5, abs(p.x));
            let bars = step(0.02, q.x) * step(0.015, abs(q.y - 0.02));
            let on = step(0.45, hash2(id + sign(p.x) * 7.0));
            let wall = mix(hex(0x7A5A6Au), hex(0xA8808Au), hash1(floor(p.z / 6.0 + 0.5) + sign(p.x))) * (0.85 + 0.2 * bumps3(p * 8.0));
            if pane > 0.5 {
                return plain(mix(hex(0x1E2A4Au), hex(0xFFBE62u) * (0.7 + 0.5 * hash2(id)), on) * bars, select(0.9, 2.5, on > 0.5));
            }
            return plain(wall, 0.05);
        }
        default: {
            return plain(vec3f(0.02), 0.9);
        }
    }
}

fn lamps(cell: i32, p: vec3f, n: vec3f, eye: vec3f, color: vec3f, gloss: f32) -> vec3f {
    // The moon, behind them, for a cold edge.
    return lamp(p, n, eye, color, gloss, vec3f(3.0, 9.0, -20.0), hex(0x9AB4FFu) * 0.8, 20.0);
}

fn behind(cell: i32, way: vec3f, at: vec2f) -> vec4f {
    let up = way.y / length(way.xz);
    let round_ = atan2(way.x, -way.z);
    var c = mix(hex(0xFF9A5Au), hex(0xC4568Au), smoothstep(-0.05, 0.16, up));
    c = mix(c, hex(0x3A2F78u), smoothstep(0.1, 0.42, up));
    c = mix(c, hex(0x141A48u), smoothstep(0.35, 0.75, up));
    let cloud = smoothstep(0.52, 0.75, cloud2(vec2f(round_ * 3.0, up * 13.0)));
    c = mix(c, mix(hex(0xFFC49Au), hex(0x8A5AA0u), smoothstep(0.0, 0.35, up)), cloud * 0.55 * smoothstep(0.55, 0.1, up));
    // A big moon, low down.
    let m = vec2f(round_ + 0.33, up - 0.235);
    let r = length(m);
    let seas = cloud2(m * 26.0 + 3.0);
    c = mix(c, mix(hex(0xFFF3D0u), hex(0xD9BE98u), smoothstep(0.45, 0.7, seas)), smoothstep(0.106, 0.103, r));
    c += hex(0xFFE0B0u) * 0.35 * exp(-max(r - 0.1, 0.0) * 14.0);
    let star = cells2(vec2f(round_, up) * 36.0);
    c += vec3f(0.9) * smoothstep(0.06, 0.0, star.x) * step(0.6, star.y) * smoothstep(0.3, 0.5, up) * step(0.11, r);
    // Domes and spires, far off, with lights in them.
    for (var i = 0; i < 2; i++) {
        let f = f32(i);
        let g = round_ * (17.0 + 6.0 * f) + f * 3.3;
        let id = floor(g);
        let x = fract(g) - 0.5;
        let h = hash1(id + 9.0 * f);
        var top = 0.03 + 0.05 * h - 0.02 * f;
        if h > 0.7 {
            top += 0.05 * max(1.0 - abs(x) * 5.0, 0.0);
        } else if h < 0.25 {
            top += 0.03 * sqrt(max(1.0 - x * x * 9.0, 0.0));
        }
        let on_it = smoothstep(0.002, -0.002, up - top);
        var b = mix(hex(0xA85A80u), hex(0x54387Au), f);
        let win = step(0.55, fract(x * 7.0)) * step(0.5, fract(up * 95.0)) * step(0.62, hash2(vec2f(floor(x * 7.0) + id * 9.0, floor(up * 95.0))));
        b = mix(b, hex(0xFFD080u), win * 0.8);
        c = mix(c, b, on_it);
    }
    return vec4f(c, 1.0);
}

fn picture(cell: i32, at: vec2f, aspect: f32) -> vec4f {
    return seen(cell, Stage(vec3f(0.0, 2.25, 5.3), vec3f(0.0, 0.95, -4.0), 0.43, vec3f(-0.75, 0.62, 0.55), hex(0xFFC49Au) * 1.6, hex(0x7A78C8u) * 0.75, hex(0x8A5A7Au) * 0.4, 9.0, 70.0, hex(0xB0608Au), 0.011), at);
}
