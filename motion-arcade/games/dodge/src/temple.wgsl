// A temple full of traps. Picture 0 is the temple, with nothing where the
// camera picture shows; 1 is a stone head on its way down, and 2 a log that
// swings across, its front end to the right.

const STONE = 1.0;
const EYES = 2.0;
const LOG = 3.0;
const CUT = 4.0;
const LEAFY = 6.0;
const IRON = 7.0;
const FLOOR = 8.0;
const FANG = 9.0;
const FROG = 10.0;
const PUPIL = 11.0;

// A grumpy carved face, about 1 across.
fn mask(p: vec3f) -> vec2f {
    let s = vec3f(abs(p.x), p.y, p.z);
    var d = block(p, vec3f(0.42, 0.46, 0.2), 0.12);
    d = join(d, block(turn_z(s - vec3f(0.2, 0.17, 0.2), -0.24), vec3f(0.2, 0.05, 0.09), 0.04), 0.03);
    d = join(d, limb(p, vec3f(0.0, 0.14, 0.22), vec3f(0.0, -0.08, 0.3), 0.05, 0.1), 0.04);
    d = carve(d, egg(s - vec3f(0.2, 0.05, 0.24), vec3f(0.1, 0.075, 0.08)), 0.02);
    d = join(d, ball(s - vec3f(0.33, -0.12, 0.12), 0.11), 0.05);
    d = carve(d, block(p - vec3f(0.0, -0.26, 0.24), vec3f(0.24, 0.065, 0.09), 0.03), 0.02);
    d = min(d, block(s - vec3f(0.46, 0.02, 0.0), vec3f(0.07, 0.15, 0.09), 0.04));
    var hit = vec2f(d + 0.01 * bumps3(p * 13.0), STONE);
    hit = nearer(hit, vec2f(block(s - vec3f(0.11, -0.235, 0.2), vec3f(0.045, 0.05, 0.04), 0.012), FANG));
    return nearer(hit, vec2f(ball(s - vec3f(0.2, 0.05, 0.19), 0.055), EYES));
}

fn leaf(p: vec3f) -> f32 {
    return egg(p, vec3f(0.035, 0.055, 0.01));
}

fn vine(p: vec3f, long: f32, seed: f32) -> f32 {
    let y = clamp(-p.y, 0.0, long);
    let sway = vec3f(0.03 * sin(y * 7.0 + seed), -y, 0.02 * cos(y * 6.0 + seed));
    var d = length(p - sway) - 0.009;
    let n = clamp(round(y / 0.09), 0.0, floor(long / 0.09));
    let s = select(-1.0, 1.0, fract(n * 0.5) < 0.25);
    let at = vec3f(0.03 * sin(n * 0.09 * 7.0 + seed) + 0.035 * s, -n * 0.09 - 0.03, 0.03);
    return min(d, leaf(turn_y(turn_z(p - at, 0.7 * s), 0.5 * s))) * 0.8;
}

// A log on its iron bands, about 11.4 long and 1.6 thick.
fn log_of(p0: vec3f) -> vec2f {
    // Turned a little, so that its cut end shows.
    let p = turn_y(p0, 0.2);
    let bark = limb(p, vec3f(-4.95, 0.0, 0.0), vec3f(6.0, 0.0, 0.0), 0.7, 0.78);
    let grooves = 0.075 * abs(sin(atan2(p.y, p.z) * 9.0 + 3.0 * bumps2(vec2f(p.x * 0.55, 1.0))));
    var hit = vec2f(max(bark + grooves, p.x - 5.35) * 0.8, LOG);
    hit = nearer(hit, vec2f(drum(turn_z(p - vec3f(5.35, 0.0, 0.0), 1.5708), 0.71, 0.03, 0.0), CUT));
    for (var i = 0; i < 2; i++) {
        hit = nearer(hit, vec2f(drum(turn_z(p - vec3f(4.1 - 7.3 * f32(i), 0.0, 0.0), 1.5708), 0.86, 0.2, 0.05), IRON));
    }
    return hit;
}

fn map(cell: i32, p: vec3f) -> vec2f {
    if cell == 2 {
        return log_of(p);
    }
    if cell == 1 {
        let m = mask(p / 1.45);
        var hit = vec2f(m.x * 1.45, m.y);
        // Moss on its head.
        return nearer(hit, vec2f((egg(p - vec3f(0.0, 0.62, -0.02), vec3f(0.55, 0.13, 0.27)) + 0.07 * bumps3(p * 13.0)) * 0.7, LEAFY));
    }
    // Pillars of blocks, and a lintel with faces.
    let side = vec3f(abs(p.x) - 1.55, p.y, p.z - 1.15);
    let row = (fract(p.y / 0.31) - 0.5) * 0.31;
    let id = floor(p.y / 0.31);
    var stone = block(vec3f(side.x + 0.02 * (hash2(vec2f(id, sign(p.x))) - 0.5), row, side.z), vec3f(0.19, 0.147, 0.19), 0.02);
    stone = min(stone, block(side - vec3f(0.0, 0.16, 0.0), vec3f(0.25, 0.08, 0.25), 0.03));
    let along = (fract(p.x / 0.62) - 0.5) * 0.62;
    let top = vec3f(along, p.y - 1.86, p.z - 1.15);
    stone = min(stone, block(top, vec3f(0.303, 0.14, 0.23), 0.02));
    stone = max(stone, p.y - 2.1);
    var hit = vec2f(stone + 0.012 * bumps3(p * 9.0) + 0.004 * bumps3(p * 40.0), STONE);
    for (var i = 0; i < 3; i++) {
        let q = (p - vec3f((f32(i) - 1.0) * 0.94, 1.76, 1.32)) / 0.36;
        if length(q) < 1.6 {
            let m = mask(q);
            hit = nearer(hit, vec2f(m.x * 0.36, m.y));
        }
    }
    // Vines.
    for (var i = 0; i < 9; i++) {
        let x = array(-1.42, -1.26, -1.34, -0.66, -0.28, 0.44, 0.74, 1.26, 1.41)[i];
        let long = array(0.95, 0.42, 0.62, 0.24, 0.16, 0.2, 0.3, 0.55, 1.05)[i];
        hit = nearer(hit, vec2f(vine(p - vec3f(x, 1.76, 1.4), long, f32(i)), LEAFY));
    }
    // Flags along the front, with moss between them.
    let f = p.xz - vec2f(0.0, 1.0);
    let slab = vec2f((fract(f.x / 0.52) - 0.5) * 0.52, f.y);
    hit = nearer(hit, vec2f(block(vec3f(slab.x, p.y - 0.1 - 0.02 * hash1(floor(f.x / 0.52)), p.z - 1.32), vec3f(0.245, 0.09, 0.32), 0.03) + 0.01 * bumps3(p * 11.0), FLOOR));
    hit = nearer(hit, vec2f(max(p.y - 0.13 + 0.05 * bumps3(p * 26.0), max(1.0 - p.z, p.z - 1.66)) * 0.7, LEAFY));
    // Torches, and a frog who has seen it all before.
    let t = vec3f(abs(p.x) - 1.27, p.y - 0.95, p.z - 1.38);
    hit = nearer(hit, vec2f(limb(t, vec3f(0.04, -0.13, -0.05), vec3f(0.0, 0.04, 0.0), 0.017, 0.028), LOG));
    hit = nearer(hit, vec2f(drum(t - vec3f(0.0, 0.05, 0.0), 0.037, 0.022, 0.006), IRON));
    let g = turn_y(p - vec3f(0.66, 0.27, 1.4), 0.2);
    let q = vec3f(abs(g.x), g.y, g.z);
    var frog = join(egg(g, vec3f(0.115, 0.085, 0.12)), ball(q - vec3f(0.062, 0.08, 0.04), 0.036), 0.02);
    frog = join(frog, egg(q - vec3f(0.115, -0.045, 0.0), vec3f(0.045, 0.045, 0.085)), 0.02);
    frog = min(frog, limb(q, vec3f(0.075, -0.03, 0.09), vec3f(0.1, -0.085, 0.13), 0.02, 0.02));
    frog = carve(frog, egg(g - vec3f(0.0, 0.012 + 1.2 * g.x * g.x, 0.12), vec3f(0.09, 0.005, 0.04)), 0.005);
    hit = nearer(hit, vec2f(frog, FROG));
    return nearer(hit, vec2f(egg(q - vec3f(0.066, 0.09, 0.07), vec3f(0.024, 0.012, 0.012)), PUPIL));
}

fn paint(cell: i32, what: f32, p: vec3f, n: vec3f) -> Paint {
    switch i32(what) {
        case 1, 8: {
            let c = mix(hex(0x6F6A5Cu), hex(0xB8AE94u), bumps3(p * 6.0) * 0.6 + bumps3(p * 37.0) * 0.4);
            let moss = smoothstep(0.45, 0.75, bumps3(p * 4.0 + 7.0) + 0.35 * n.y) * select(0.85, 0.4, cell == 1);
            return plain(mix(c, hex(0x5C7F2Eu), moss), 0.12);
        }
        case 2: {
            return plain(select(hex(0xFFB02Eu), hex(0xF4EDD8u), cell == 1), select(3.6, 0.6, cell == 1));
        }
        case 3: {
            // The log, and what the torches are made of, which is smaller.
            let fine = select(vec3f(5.0, 30.0, 30.0), vec3f(1.0, 6.0, 6.0), cell == 2);
            return plain(mix(hex(0x6A4226u), hex(0xC48E56u), bumps3(p * fine)), 0.08);
        }
        case 4: {
            let q = turn_y(p, 0.2);
            return plain(mix(hex(0xE8BE84u), hex(0xB07A42u), smoothstep(0.2, 0.8, fract(length(q.yz) * 6.0 + 0.3 * bumps2(q.yz * 3.5)))), 0.1);
        }
        case 6: {
            return plain(mix(hex(0x2B6A22u), hex(0x8CC043u), bumps3(p * 21.0)), 0.35);
        }
        case 7: {
            return plain(hex(0x4A4440u), 0.6);
        }
        case 9: {
            return plain(hex(0xE8DFC6u), 0.35);
        }
        case 10: {
            return plain(mix(hex(0x49B83Cu), hex(0xD9E86Au), smoothstep(0.24, 0.2, p.y)), 0.9);
        }
        default: {
            return plain(vec3f(0.015), 0.9);
        }
    }
}

fn lamps(cell: i32, p: vec3f, n: vec3f, eye: vec3f, color: vec3f, gloss: f32) -> vec3f {
    return lamp(p, n, eye, color, gloss, vec3f(-1.19, 1.1, 1.62), hex(0xFF9A3Cu) * 1.7, 0.4) + lamp(p, n, eye, color, gloss, vec3f(1.19, 1.1, 1.62), hex(0xFF9A3Cu) * 1.7, 0.4);
}

fn behind(cell: i32, way: vec3f, at: vec2f) -> vec4f {
    return vec4f(0.0);
}

fn picture(cell: i32, at: vec2f, aspect: f32) -> vec4f {
    if aspect > 2.0 {
        // On the library card: nearer, so that the pillars are at its ends.
        return seen(cell, Stage(vec3f(0.0, 1.25, 3.3), vec3f(0.0, 1.42, 0.0), 0.28, vec3f(-0.35, 0.8, 0.95), hex(0xFFF0C8u) * 1.45, hex(0x9CC8B0u) * 0.7, hex(0x8A8A4Au) * 0.4, 7.0, 8.0, vec3f(0.0), 0.0), at);
    }
    return seen(cell, Stage(vec3f(0.0, 1.25, 3.3), vec3f(0.0, 0.86, 0.0), 0.44, vec3f(-0.35, 0.8, 0.95), hex(0xFFF0C8u) * 1.45, hex(0x9CC8B0u) * 0.7, hex(0x8A8A4Au) * 0.4, 7.0, 8.0, vec3f(0.0), 0.0), at);
}
