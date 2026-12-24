// Bubble Pop: over the edge of a foaming bath. Picture 1 is a blue bubble, 2 a
// pink one, and 3 one that has just gone.

const ENAMEL = 1.0;
const FOAM = 2.0;
const DUCK = 3.0;
const BILL = 4.0;
const CHROME = 5.0;
const PUPIL = 6.0;
const NAVY = 7.0;
const GOLD = 8.0;
const SOAP = 9.0;
const WATER = 10.0;
const SHADES = 11.0;

fn duck(p0: vec3f, s: f32, turned: f32, hat: i32) -> vec2f {
    let p = turn_y(p0 / s, turned);
    let body = join(egg(p - vec3f(0.0, 0.0, 0.0), vec3f(0.62, 0.42, 0.46)), egg(turn_z(p - vec3f(0.55, 0.22, 0.0), 0.7), vec3f(0.3, 0.13, 0.2)), 0.25);
    let head = ball(p - vec3f(-0.38, 0.62, 0.0), 0.34);
    var hit = vec2f(join(body, head, 0.16), DUCK);
    let side = vec3f(p.x, p.y, abs(p.z));
    hit = nearer(hit, vec2f(join(hit.x, egg(turn_z(side - vec3f(0.12, 0.08, 0.42), -0.25), vec3f(0.32, 0.2, 0.09)), 0.04), DUCK));
    let b = turn_z(p - vec3f(-0.76, 0.56, 0.0), 0.12);
    hit = nearer(hit, vec2f(join(egg(b - vec3f(0.0, 0.03, 0.0), vec3f(0.2, 0.045, 0.17)), egg(b + vec3f(0.0, 0.05, 0.0), vec3f(0.16, 0.035, 0.14)), 0.02), BILL));
    if hat == 2 {
        let g = side - vec3f(-0.66, 0.7, 0.13);
        hit = nearer(hit, vec2f(egg(g, vec3f(0.06, 0.1, 0.13)), SHADES));
        hit = nearer(hit, vec2f(limb(side, vec3f(-0.66, 0.74, 0.0), vec3f(-0.4, 0.74, 0.36), 0.025, 0.025), SHADES));
    } else {
        hit = nearer(hit, vec2f(ball(side - vec3f(-0.62, 0.7, 0.17), 0.07), PUPIL));
    }
    if hat == 1 {
        // A captain's cap.
        let h = turn_z(p - vec3f(-0.36, 0.95, 0.0), -0.12);
        hit = nearer(hit, vec2f(drum(h, 0.27, 0.07, 0.02), NAVY));
        hit = nearer(hit, vec2f(egg(h - vec3f(0.0, 0.13, 0.0), vec3f(0.36, 0.1, 0.36)), ENAMEL));
        hit = nearer(hit, vec2f(egg(h - vec3f(-0.27, -0.05, 0.0), vec3f(0.17, 0.03, 0.22)), NAVY));
        hit = nearer(hit, vec2f(ball(h - vec3f(-0.27, 0.04, 0.0), 0.05), GOLD));
    }
    return vec2f(hit.x * s * 0.9, hit.y);
}

// The heaps of foam behind the edge, smooth.
fn froth(p: vec3f) -> f32 {
    let high = 0.12 + 0.2 * bumps2(vec2f(p.x * 1.7 + 4.0, p.z * 1.4)) + 0.24 * smoothstep(0.5, 1.6, abs(p.x + 0.05));
    let f = p - vec3f(0.0, 0.25, 1.08);
    return (length(vec2f(f.y / high, f.z / 0.36)) - 1.0) * min(high, 0.36) * 0.7;
}

// Bubbles packed on a lattice `size` apart, each moved about a little.
fn suds(p: vec3f, size: f32, shift: vec3f) -> f32 {
    let q = p / size;
    let c = floor(q);
    var d = 9.0;
    for (var k = 0; k < 27; k++) {
        let id = c + vec3f(f32(k % 3), f32((k / 3) % 3), f32(k / 9)) - 1.0;
        let j = vec3f(hash3(id), hash3(id + 5.1), hash3(id + 9.7));
        let at = id + 0.2 + 0.6 * j;
        // One whose middle is well out of the heap shrinks away to nothing.
        let inside = clamp(0.7 - froth(at * size - shift) / size, 0.0, 1.0);
        if inside < 0.45 {
            continue;
        }
        d = min(d, length(q - at) - (0.42 + 0.34 * hash3(id + 2.2)) * inside);
    }
    return d * size;
}

fn map(cell: i32, p: vec3f) -> vec2f {
    // The near edge of the bath, rolled over, and its side.
    let edge = p.yz - vec2f(0.33, 1.5);
    var hit = vec2f(min(length(edge) - 0.07, block(vec3f(0.0, p.y - 0.0, p.z - 1.47), vec3f(4.0, 0.3, 0.06), 0.02)), ENAMEL);
    // Foam, heaped up behind it.
    let heap_of = froth(p);
    if heap_of > 0.16 {
        hit = nearer(hit, vec2f(heap_of - 0.1, FOAM));
    } else {
        let big = suds(p, 0.15, vec3f(0.0));
        let small = suds(p + 3.0, 0.06, vec3f(3.0));
        hit = nearer(hit, vec2f(join(join(heap_of + 0.02, big, 0.03), small, 0.012) * 0.65, FOAM));
    }
    let d1 = p - vec3f(-0.98, 0.66, 1.2);
    let d2 = p - vec3f(0.42, 0.52, 1.36);
    let d3 = p - vec3f(-0.52, 0.46, 1.5);
    hit = nearer(hit, duck(d1, 0.26, 3.5, 1));
    hit = nearer(hit, duck(d2, 0.17, 0.45, 2));
    hit = nearer(hit, duck(d3, 0.1, 2.6, 0));
    // The tap, polished.
    let t = p - vec3f(1.2, 0.36, 1.5);
    if length(t) < 1.1 {
        var tap = limb(t, vec3f(0.0, 0.0, 0.0), vec3f(0.0, 0.36, 0.0), 0.05, 0.042);
        tap = join(tap, limb(t, vec3f(0.0, 0.36, 0.0), vec3f(-0.2, 0.46, -0.08), 0.042, 0.042), 0.05);
        tap = join(tap, limb(t, vec3f(-0.2, 0.46, -0.08), vec3f(-0.31, 0.33, -0.12), 0.042, 0.05), 0.05);
        let k = turn_y(t - vec3f(0.0, 0.52, 0.0), 0.5);
        tap = min(tap, limb(t, vec3f(0.0, 0.34, 0.0), vec3f(0.0, 0.52, 0.0), 0.022, 0.022));
        tap = min(tap, min(limb(k, vec3f(-0.1, 0.0, 0.0), vec3f(0.1, 0.0, 0.0), 0.024, 0.024), limb(k, vec3f(0.0, 0.0, -0.1), vec3f(0.0, 0.0, 0.1), 0.024, 0.024)));
        tap = min(tap, drum(t, 0.09, 0.05, 0.01));
        hit = nearer(hit, vec2f(tap, CHROME));
    }
    let s = turn_y(p - vec3f(0.84, 0.44, 1.52), 0.3);
    return nearer(hit, vec2f(block(s, vec3f(0.11, 0.035, 0.06), 0.032), SOAP));
}

fn paint(cell: i32, what: f32, p: vec3f, n: vec3f) -> Paint {
    switch i32(what) {
        case 1: {
            return Paint(hex(0xF7F8F6u), 0.95, 0.06);
        }
        case 2: {
            // Light goes into foam and comes out all over.
            return plain(mix(hex(0xE6F6FFu), hex(0xFFF6FCu), bumps3(p * 5.0)), 1.42);
        }
        case 3: {
            return plain(hex(0xFFC917u), 0.85);
        }
        case 4: {
            return plain(hex(0xF2711Cu), 0.8);
        }
        case 5: {
            return Paint(hex(0x9AA6B0u), 0.95, 0.7);
        }
        case 6, 11: {
            return plain(vec3f(0.012), 0.95);
        }
        case 7: {
            return plain(hex(0x1B2A52u), 0.3);
        }
        case 8: {
            return plain(hex(0xE8B23Au), 0.9);
        }
        case 9: {
            return plain(hex(0xF29BB7u), 0.7);
        }
        default: {
            return Paint(hex(0x6FC3D6u), 0.9, 0.25);
        }
    }
}

fn lamps(cell: i32, p: vec3f, n: vec3f, eye: vec3f, color: vec3f, gloss: f32) -> vec3f {
    return lamp(p, n, eye, color, gloss, vec3f(0.9, 1.6, 2.6), hex(0xFFC9A0u) * 0.7, 0.9);
}

fn behind(cell: i32, way: vec3f, at: vec2f) -> vec4f {
    if at.x < 8.0 {
        return vec4f(0.0);
    }
    // What the tap reflects: a bright bathroom with a window.
    let w = smoothstep(0.02, 0.0, max(abs(way.x + 0.35) - 0.2, abs(way.y - 0.35) - 0.3));
    return vec4f(mix(hex(0x6F8FA8u), hex(0xE9F4FAu), smoothstep(-0.5, 0.6, way.y)) + w * 2.0, 1.0);
}

// A bubble, or with `cell` 3 one that has just gone.
fn bubble(cell: i32, at: vec2f) -> vec4f {
    let d = length(at) / 0.9;
    if cell == 3 {
        let a = atan2(at.y, at.x);
        var c = vec4f(0.0);
        for (var i = 0; i < 2; i++) {
            let n = array(26.0, 17.0)[i];
            let id = round(a / 6.2831853 * n);
            let r = array(0.86, 0.66)[i] + 0.1 * hash1(id + 3.0 * f32(i));
            let at0 = vec2f(cos(id / n * 6.2831853), sin(id / n * 6.2831853)) * r * 0.95;
            let size = 0.016 + 0.024 * hash1(id * 3.7);
            let k = smoothstep(size, size * 0.7, length(at - at0));
            let spot = smoothstep(size * 0.5, 0.0, length(at - at0 - vec2f(-0.3, 0.3) * size));
            c = max(c, vec4f(mix(vec3f(0.55, 0.8, 1.0), vec3f(1.0), spot), 0.9) * k);
        }
        return vec4f(c.rgb / max(c.a, 0.001), c.a);
    }
    if d > 1.0 {
        return vec4f(0.0);
    }
    let n = vec3f(at / 0.9, sqrt(max(1.0 - d * d, 0.0)));
    let rim = pow(d, 5.0);
    let tint = select(hex(0xFF5CB0u), hex(0x3C8BFFu), cell == 1);
    let swirl = film(1.6 * d * d + 0.35 * cloud2(at * 2.2 + 3.0) + 0.35 * at.y + 0.2 * at.x);
    var c = mix(tint, swirl, 0.28) * (0.45 + 1.0 * rim);
    var a = 0.34 + 0.5 * rim;
    // A window, reflected at the top left and again, upside down, at the foot.
    let w = n.xy - vec2f(-0.45, 0.45);
    let bent = vec2f(w.x + 0.35 * w.y, w.y - 0.35 * w.x);
    let pane = smoothstep(0.03, 0.0, max(abs(bent.x) - 0.16, abs(bent.y) - 0.13)) * smoothstep(0.0, 0.015, min(abs(bent.x), abs(bent.y)) - 0.008);
    let v = n.xy - vec2f(0.5, -0.52);
    let low = exp(-dot(v, v) * 40.0) * 0.6 + exp(-dot(w, w) * 9.0) * 0.18;
    let bright = clamp(pane * 0.95 + low, 0.0, 1.0);
    c = mix(c, vec3f(1.0), bright);
    a = max(a, bright);
    return vec4f(c, a * smoothstep(1.0, 0.985, d));
}

fn picture(cell: i32, at: vec2f, aspect: f32) -> vec4f {
    if cell > 0 {
        return bubble(cell, at);
    }
    return seen(cell, Stage(vec3f(0.0, 1.25, 3.3), vec3f(0.0, 1.27, 0.0), 0.44, vec3f(-0.5, 0.9, 0.6), hex(0xFFF4E4u) * 1.15, hex(0xC4DCF0u) * 0.75, hex(0x9AB8C8u) * 0.6, 5.0, 8.0, vec3f(0.0), 0.0), at);
}
