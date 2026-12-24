// Draws everything a game puts in its draw list (`sdk/src/shapes.rs`), one
// kind of shape at a time. Colours are linear light. What comes out has its
// colour already multiplied by how solid it is, so that light can be added.

struct VIn {
    @location(0) pos: vec2f,
    @location(1) uv: vec3f,
    @location(2) color: vec4f,
    @location(3) other: vec4f,
    @location(4) clip_a: vec3f,
    @location(5) clip_b: vec3f,
    @location(6) kind: f32,
    @location(7) a: vec4f,
    @location(8) b: vec4f,
}
struct VOut {
    @builtin(position) clip: vec4f,
    @location(0) uv: vec3f,
    @location(1) color: vec4f,
    @location(2) other: vec4f,
    @location(3) @interpolate(flat) clip_a: vec3f,
    @location(4) @interpolate(flat) clip_b: vec3f,
    @location(5) @interpolate(flat) kind: u32,
    @location(6) @interpolate(flat) a: vec4f,
    @location(7) @interpolate(flat) b: vec4f,
}

@vertex
fn vs(v: VIn) -> VOut {
    return VOut(vec4f(v.pos, 0.0, 1.0), v.uv, v.color, v.other, v.clip_a, v.clip_b, u32(v.kind + 0.5), v.a, v.b);
}

@group(0) @binding(0) var letters: texture_2d<f32>;
@group(0) @binding(1) var noise: texture_2d<f32>;
@group(0) @binding(2) var smooth_edge: sampler;
@group(0) @binding(3) var repeating: sampler;
// The sheet of pictures in use: colour, and which way each part faces.
@group(1) @binding(0) var sheet: texture_2d<f32>;
@group(1) @binding(1) var facing: texture_2d<f32>;

const FLAT = 0u;
const BOX = 1u;
const GLOW = 2u;
const BALL = 3u;
const ROD = 4u;
const ARC = 5u;
const LETTER = 6u;
const GRAIN = 7u;
const SPRITE = 8u;
const FADE = 9u;

// Which way the light comes from, on screen: y runs down and z towards you.
const LIGHT = vec3f(-0.4243, -0.6293, 0.6512);
// Half way between that and your eye.
const HALFWAY = vec3f(-0.2335, -0.3463, 0.9086);
// How far a letter's texture reaches either side of its edge, in ems.
const REACH = 0.17;

fn round_box(p: vec2f, half: vec2f, r: f32) -> f32 {
    let q = abs(p) - half + r;
    return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

fn turned(v: vec2f, angle: f32) -> vec2f {
    let c = cos(angle);
    let s = sin(angle);
    return vec2f(v.x * c - v.y * s, v.x * s + v.y * c);
}

// A surface of colour `base` facing `n`, under a warm lamp and a cool sky.
fn lit(base: vec3f, n: vec3f, gloss: f32) -> vec3f {
    let facing = dot(n, LIGHT);
    let key = smoothstep(-0.35, 1.0, facing);
    // In shade a colour gets deeper as well as darker, as fruit does.
    let deep = base * (0.22 + 0.5 * base);
    var c = mix(deep, base * 1.12, key);
    let sky = 0.5 - 0.5 * n.y;
    c += base * vec3f(0.05, 0.08, 0.14) * sky;
    // Light bounced off the ground onto the underside.
    c += base * vec3f(0.12, 0.08, 0.05) * max(n.y, 0.0) * (1.0 - n.z);
    let edge = pow(1.0 - clamp(n.z, 0.0, 1.0), 3.0);
    c += vec3f(0.55, 0.7, 0.85) * edge * (0.05 + 0.3 * gloss) * sky;
    let shine = max(dot(n, HALFWAY), 0.0);
    c += vec3f(1.0, 0.97, 0.9) * (pow(shine, 14.0) * 0.16 * gloss + pow(shine, 90.0) * 0.85 * gloss * gloss);
    return c;
}

@fragment
fn fs(i: VOut) -> @location(0) vec4f {
    // Slopes have to be taken here, before the kinds part ways.
    let per_px = fwidth(length(i.uv.xy));
    let across = dpdx(i.uv);
    let down = dpdy(i.uv);
    let p = i.uv.xy;
    var c = i.color.rgb;
    var alpha = i.color.a;
    var added = 0.0;

    switch i.kind {
        case FLAT: {
            // Rectangles pass uv = 0. Ellipses pass -1..1 and are cut to a disc.
            let aa = max(per_px, 0.0001);
            alpha *= 1.0 - smoothstep(1.0 - aa, 1.0, length(p));
        }
        case BOX: {
            let d = round_box(p, i.a.xy, i.a.z);
            if i.a.w > 0.0 {
                let k = clamp(0.5 - d / (2.0 * i.a.w), 0.0, 1.0);
                alpha *= k * k * (3.0 - 2.0 * k);
            } else {
                alpha *= clamp(0.5 - d, 0.0, 1.0);
                if i.b.x > 0.0 {
                    alpha *= clamp(d + i.b.x + 0.5, 0.0, 1.0);
                }
            }
        }
        case GLOW: {
            let k = clamp(1.0 - length(p), 0.0, 1.0);
            alpha *= k * k * (3.0 - 2.0 * k);
            added = i.a.x;
        }
        case FADE: {
            let d = length(p);
            let aa = max(per_px, 0.0001);
            let mixed = mix(i.color, i.other, clamp(d * d, 0.0, 1.0));
            c = mixed.rgb;
            alpha = mixed.a * (1.0 - smoothstep(1.0 - aa, 1.0, d));
        }
        case BALL: {
            let d = length(p);
            let aa = max(per_px, 0.0001);
            alpha *= 1.0 - smoothstep(1.0 - aa, 1.0, d);
            let q = p * min(1.0, 0.999 / max(d, 0.001));
            let n = vec3f(turned(q, i.a.x), sqrt(max(1.0 - dot(q, q), 0.0)));
            c = lit(c, n, i.a.y);
        }
        case ROD: {
            // A line from (-a.x, 0) to (a.x, 0), of radius a.y to a.z.
            let along = clamp(p.x, -i.a.x, i.a.x);
            let r = mix(i.a.y, i.a.z, (along + i.a.x) / max(2.0 * i.a.x, 0.001));
            let off = p - vec2f(along, 0.0);
            let d = length(off) - r;
            alpha *= clamp(0.5 - d, 0.0, 1.0);
            if i.b.z > 0.5 {
                // A square start.
                alpha *= clamp(p.x + i.a.x + 0.5, 0.0, 1.0);
            }
            if i.b.y > 0.5 {
                let q = off / max(r, 0.001);
                let inside = q * min(1.0, 0.999 / max(length(q), 0.001));
                let n = vec3f(turned(inside, i.b.x), sqrt(max(1.0 - dot(inside, inside), 0.0)));
                c = lit(c, n, i.a.w);
            }
        }
        case ARC: {
            var angle = atan2(p.x, -p.y);
            if angle < 0.0 {
                angle += 6.2831853;
            }
            var d = abs(length(p) - i.a.x);
            if angle > i.a.z {
                let end = vec2f(sin(i.a.z), -cos(i.a.z)) * i.a.x;
                d = min(length(p - end), length(p - vec2f(0.0, -i.a.x)));
            }
            alpha *= clamp(0.5 - (d - i.a.y), 0.0, 1.0);
        }
        case LETTER: {
            let s = textureSampleLevel(letters, smooth_edge, p, 0.0).r;
            // How far outside the letter's edge this is, in pixels.
            let d = (0.5 - s) * 2.0 * REACH * i.a.x;
            let fill = clamp(0.5 - d, 0.0, 1.0);
            let out = i.a.y * i.a.x;
            let soft = max(i.a.z * i.a.x, 1.0);
            let k = clamp(0.5 - (d - out) / soft, 0.0, 1.0);
            let rim = select(0.0, k * k * (3.0 - 2.0 * k) * i.other.a, out > 0.0);
            // The letter over its edge.
            let ink = fill * i.color.a;
            let both = ink + rim * (1.0 - ink);
            c = (i.color.rgb * ink + i.other.rgb * rim * (1.0 - ink)) / max(both, 0.0001);
            alpha = both;
        }
        case GRAIN: {
            let w = max(i.uv.z, 0.0001);
            let at = i.uv.xy / w;
            let dx = (across.xy - at * across.z) / w;
            let dy = (down.xy - at * down.z) / w;
            let t = textureSampleGrad(noise, repeating, at * i.b.xy, dx * i.b.xy, dy * i.b.xy);
            let k = clamp(0.5 + dot(t - 0.5, i.a) * 2.0, 0.0, 1.0);
            let mixed = mix(i.color, i.other, k);
            c = mixed.rgb;
            alpha = mixed.a;
            if i.b.z > 0.5 {
                let step = max(abs(dx.x) + abs(dy.x), 0.00001);
                alpha *= clamp((1.0 - abs(at.x)) / step + 0.5, 0.0, 1.0);
            }
        }
        case SPRITE: {
            // Reading stops short of the picture's edges, or it would take in
            // some of the one beside it on the sheet.
            let reach = 0.5 * max(max(abs(across.xy), abs(down.xy)), 1.0 / vec2f(textureDimensions(sheet)));
            let at = clamp(p, min(i.b.xy + reach, i.b.zw - reach), max(i.b.xy + reach, i.b.zw - reach));
            let look = textureSampleGrad(sheet, smooth_edge, at, across.xy, down.xy);
            let solid = max(look.a, 0.0001);
            var base = look.rgb / solid;
            alpha = look.a * i.color.a;
            if i.a.y > 0.5 {
                let side = textureSampleGrad(facing, smooth_edge, at, across.xy, down.xy) / solid;
                // The sheet has y up; on screen it runs down.
                var n = vec3f((side.xy * 2.0 - 1.0) * vec2f(i.a.z, -1.0), 0.0);
                n = vec3f(turned(n.xy, i.a.x), sqrt(max(1.0 - dot(n.xy, n.xy), 0.0)));
                base = mix(base, base * i.color.rgb, side.w);
                c = lit(base, n, side.z) * i.other.rgb;
                let edge = pow(1.0 - n.z, 2.0) * max(-n.y, 0.0);
                c += i.other.rgb * edge * i.other.a;
            } else {
                c = base * i.color.rgb;
            }
        }
        default: {}
    }

    let px = i.clip.xy;
    alpha *= clamp(dot(i.clip_a.xy, px) + i.clip_a.z + 0.5, 0.0, 1.0);
    alpha *= clamp(dot(i.clip_b.xy, px) + i.clip_b.z + 0.5, 0.0, 1.0);
    return vec4f(c * alpha, alpha * (1.0 - added));
}
