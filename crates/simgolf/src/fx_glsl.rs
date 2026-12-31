//! The Enhanced graphics effects' shaders (fx.rs). All are GLSL ES 1.00 (OpenGL 2, GLES 2 and WebGL 1): no derivatives, no
//! texture LOD in vertex shaders, no dynamic loops; highp in fragment shaders only where the GPU has it.

/// Fragment shader preamble: highp when the GPU has it in fragment shaders (texel arithmetic on large textures needs it).
const FRAG_HEAD: &str = "#version 100
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
";

// ---- the pixel-art scaler (sprites and interface pictures) ------------------------------------------------------------------

pub const SCALER_VS: &str = r#"#version 100
attribute vec3 in_pos;
attribute vec2 in_uv;
attribute vec4 in_color;
uniform mat4 mvp;
varying lowp vec4 color;
varying highp vec2 uv;
void main() {
    gl_Position = mvp * vec4(in_pos, 1.0);
    uv = in_uv;
    color = in_color;
}
"#;

/// The scaler's fragment shader. `sp` = (texture width, height, output pixels per texel, mode: 1 sharp bilinear, 2 edge
/// directed); `soft` the width in texels of the blend between texels (at least one output pixel). The edge-directed mode is an xBR-style filter (levels 1 and 2: 45 degree and the shallow / steep 30 degree
/// edges) evaluated for all four corners of the texel from its 5 x 5 neighbourhood, with the edges anti-aliased over one output
/// pixel, on top of a sharp-bilinear base. Colours are compared and mixed premultiplied, so a colour-keyed (transparent) texel
/// counts as one colour whatever its hidden RGB, and the art's transparent edges get smooth outlines without fringes.
pub fn scaler_fs() -> String {
    let mut s = String::from(FRAG_HEAD);
    s.push_str(
        r#"varying lowp vec4 color;
varying highp vec2 uv;
uniform sampler2D tex;
uniform vec4 sp;
uniform float alpha_ref;
uniform float soft;
uniform float pm;

// a texel, premultiplied (textures made by Enhanced's smooth interface option are premultiplied already: pm 1; pm 2: a
// colour-keyed picture with the distance to its smoothed outline in alpha (edges.rs), taken here as the original key)
vec4 P(vec4 c) {
    if (pm > 1.5) {
        float k = step(0.5, c.a);
        return vec4(c.rgb * k, k);
    }
    return pm > 0.5 ? c : vec4(c.rgb * c.a, c.a);
}
vec4 T(vec2 cell) { return P(texture2D(tex, (cell + 0.5) / sp.xy)); }
float df(vec4 a, vec4 b) {
    vec4 d = abs(a - b);
    return dot(d, vec4(0.299, 0.587, 0.114, 0.9));
}
bool eq(vec4 a, vec4 b) { return df(a, b) < 0.07; }
float cov(float x, float w) { return clamp(x / w + 0.5, 0.0, 1.0); }

// One corner of the texel, named as xBR names the bottom right one: F to the right, H below, I diagonal, B above, D left,
// C up right, G down left, F4 two right, I4 right of I, H5 two down, I5 below I. u, v: the output pixel inside the texel
// towards this corner (-0.5..0.5); w: one output pixel in texels.
vec4 corner(vec4 col, vec4 E, vec4 F, vec4 H, vec4 I, vec4 B, vec4 D, vec4 C, vec4 G, vec4 F4, vec4 I4, vec4 H5, vec4 I5,
            float u, float v, float w) {
    if (eq(E, F) || eq(E, H)) return col;
    float e = df(E, C) + df(E, G) + df(I, F4) + df(I, H5) + 4.0 * df(H, F);
    float i = df(H, D) + df(H, I5) + df(F, I4) + df(F, B) + 4.0 * df(E, I);
    bool keep = (!eq(F, B) && !eq(H, D)) || (eq(E, I) && !eq(F, I4) && !eq(H, I5)) || eq(E, G) || eq(E, C);
    if (!(e < i) || !keep) return col;
    vec4 px = df(E, F) <= df(E, H) ? F : H;
    float a = cov(u + v - 0.5, w * 1.4142);
    float kf = df(F, G);
    float kh = df(H, C);
    if (2.0 * kf <= kh && !eq(E, G) && !eq(D, G)) a = max(a, cov(u + 2.0 * v - 0.5, w * 2.236));
    if (kf >= 2.0 * kh && !eq(E, C) && !eq(B, C)) a = max(a, cov(2.0 * u + v - 0.5, w * 2.236));
    return mix(col, px, a);
}

void main() {
    vec2 p = uv * sp.xy;
    vec2 cell = floor(p);
    vec2 f = p - cell - 0.5;
    // sharp bilinear: texel centres flat, a linear ramp at the texel edges one output pixel wide, or `soft` texels when that
    // is wider
    float rw = max(1.0 / sp.z, soft);
    float region = 0.5 - 0.5 * rw;
    vec2 g = (f - clamp(f, -region, region)) / rw + 0.5;
    vec4 c = P(texture2D(tex, (cell + g) / sp.xy));
    if (sp.w > 1.5) {
        float w = rw;
"#,
    );
    // the 5 x 5 neighbourhood without its corners, n<x><y> for offsets x, y in -2..2 written 0..4
    for y in 0..5i32 {
        for x in 0..5i32 {
            if (x == 0 || x == 4) && (y == 0 || y == 4) {
                continue;
            }
            s.push_str(&format!("        vec4 n{x}{y} = T(cell + vec2({}.0, {}.0));\n", x - 2, y - 2));
        }
    }
    for (dx, dy) in [(1i32, 1i32), (-1, 1), (1, -1), (-1, -1)] {
        let n = |a: i32, b: i32| format!("n{}{}", 2 + a * dx, 2 + b * dy);
        let args = [(0, 0), (1, 0), (0, 1), (1, 1), (0, -1), (-1, 0), (1, -1), (-1, 1), (2, 0), (2, 1), (0, 2), (1, 2)]
            .iter()
            .map(|&(a, b)| n(a, b))
            .collect::<Vec<_>>()
            .join(", ");
        s.push_str(&format!("        c = corner(c, {args}, f.x * {dx}.0, f.y * {dy}.0, w);\n"));
    }
    s.push_str(
        r#"    }
    // straight colours out for the classic blending; premultiplied ones (and the vertex colour premultiplied) for pm
    vec4 o = pm > 0.5 ? c : (c.a > 0.0 ? vec4(c.rgb / c.a, c.a) : vec4(0.0));
    if (pm > 1.5) {
        // the outline from the distance field, one output pixel wide (edges.rs: 8 texels over alpha 0..1); the colour the
        // scaler found, else (just outside the keyed texels) the colour under them
        vec4 t = texture2D(tex, uv);
        float a = clamp((t.a - 0.5) * 8.0 * sp.z + 0.5, 0.0, 1.0);
        vec3 rgb = c.a > 0.004 ? c.rgb / c.a : t.rgb;
        o = vec4(rgb * a, a);
    }
    o *= color;
    if (o.a <= alpha_ref) discard;
    gl_FragColor = o;
}
"#,
    );
    s
}

// ---- the ground: terrain, walls, path overlays and water --------------------------------------------------------------------

/// Shared by the terrain and the water (the uniforms both stages declare are mediump in both, as GLSL ES requires equal
/// precision): the classic per-vertex light (gfx.rs) split into its ambient and direct parts, the
/// eye-space normal for per-pixel light, the world position and the light map's coordinates.
pub const GROUND_VS: &str = r#"#version 100
attribute vec3 in_pos;
attribute vec2 in_uv;
attribute vec3 in_normal;
attribute vec4 in_color;
uniform mat4 mvp;
uniform mat4 mv;
uniform mediump vec3 light_amb;
uniform mediump vec3 light_dif;
uniform mediump vec3 light_spec;
uniform mediump vec3 light_dir;
uniform vec4 lm_rect;
varying lowp vec4 color;
varying highp vec2 uv;
varying highp vec2 lm_uv;
varying highp vec3 w_pos;
varying mediump vec3 n_eye;
varying mediump vec3 v_dir;
varying mediump float up_n;
void main() {
    gl_Position = mvp * vec4(in_pos, 1.0);
    uv = in_uv;
    color = in_color;
    w_pos = in_pos;
    up_n = in_normal.y;
    lm_uv = (in_pos.xz - lm_rect.xy) * lm_rect.zw;
    vec3 n = (mv * vec4(in_normal, 0.0)).xyz;
    n_eye = n;
    float d = dot(n, light_dir);
    v_dir = vec3(0.0);
    if (d > 0.0) {
        vec3 h = normalize(light_dir + vec3(0.0, 0.0, 1.0));
        v_dir = 0.8 * light_dif * d + light_spec * pow(max(dot(n, h), 0.0), 13.0);
    }
}
"#;

/// Uniforms after the vertex shader's: `lmap` the light map (r sun, g ambient occlusion, b signed distance to the shore, 0.5
/// at the shore and +-3 tiles to 1 / 0, a water); params = (per-pixel light 0/1, shadow strength, occlusion strength, alpha
/// test); water = (time, reflection, sparkle, the haze the truer colour makes up for); eye_w and light_w are towards the
/// viewer and the light in world space; sky colours for the reflections.
/// The atmosphere (fx_light.rs): `clouds` a tiling noise; clouds = (shadow strength, 0: none; texture repeats per world unit;
/// drift x, z in world units); cover = (the noise's cloud edge from, to, 0, 0); mist = (density, 0: none; the low ground's
/// height; 1 / its depth; time) and mist_col its colour. cover.zw is one pixel of the target (for gl_FragCoord).
/// The newer effects: `fxmap` the detail map (fx_wet.rs), `reflt` the reflections (fx_reflect.rs), fx1..fx3 their settings
/// (see terrain_fs and water_fs); all are 0 when those effects are off, and then nothing they do runs. `shmask` the cast
/// shadows' mask and shade = (the light left in full shadow; pixels per world unit, 0: none), read by the water only.
const GROUND_FS_HEAD: &str = r#"varying lowp vec4 color;
varying highp vec2 uv;
varying highp vec2 lm_uv;
varying highp vec3 w_pos;
varying mediump vec3 n_eye;
varying mediump vec3 v_dir;
varying mediump float up_n;
uniform sampler2D tex;
uniform sampler2D lmap;
uniform mediump vec3 light_amb;
uniform mediump vec3 light_dif;
uniform mediump vec3 light_spec;
uniform mediump vec3 light_dir;
uniform vec4 params;
uniform vec4 water;
uniform vec3 eye_w;
uniform vec3 light_w;
uniform vec3 sky_top;
uniform vec3 sky_low;
uniform sampler2D clouds;
uniform vec4 cloud;
uniform vec4 cover;
uniform vec4 mist;
uniform vec3 mist_col;
uniform sampler2D fxmap;
uniform sampler2D reflt;
uniform sampler2D prefl;
uniform vec4 fx1;
uniform vec4 fx2;
uniform vec4 fx3;
uniform vec4 fx4;
uniform sampler2D shmask;
uniform vec4 shade;

// a bunker's bowl under this pixel (`bunker`): how much more or less of the sun its side takes by its lean, and how much of
// it the lip lets by
float lean = 1.0;
float lip = 1.0;

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float noise(vec2 p) {
    vec2 i = floor(p);
    vec2 f = p - i;
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x), mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}

// how much of the sun the drifting clouds let through (cloud_k: how much of a cloud's shadow shows; less on water)
float cloud_k = 1.0;
float cloud_sun() {
    if (cloud.x <= 0.0) return 1.0;
    float n = texture2D(clouds, (w_pos.xz + cloud.zw) * cloud.y).r;
    return 1.0 - cloud.x * cloud_k * smoothstep(cover.x, cover.y, n);
}

// mist lying in low ground, in hollows (the occlusion) and over water, drifting
vec3 misty(vec3 c, vec4 lm) {
    if (mist.x <= 0.0) return c;
    float low = clamp((mist.y - w_pos.y) * mist.z + 0.5, 0.0, 1.0);
    float n = texture2D(clouds, w_pos.xz * 0.00045 + vec2(mist.w * 0.0021, mist.w * 0.0013)).r;
    float d = mist.x * clamp(0.08 + 0.3 * low + 1.2 * (1.0 - lm.g) + 0.25 * lm.a, 0.0, 1.0) * (0.35 + 0.9 * n);
    return mix(c, mist_col, clamp(d, 0.0, 0.55));
}

// the decoded light, per pixel or as the vertex computed it, with the sun's visibility and the occlusion applied
vec3 light(vec4 lm) {
    float sun = mix(1.0, lm.r, params.y) * cloud_sun() * lip * lean;
    float ao = mix(1.0, lm.g, params.z);
    vec3 dir = v_dir;
    if (params.x > 0.5 && fx3.y > 0.5 && up_n > 0.5) {
        // the ground's smooth normal from the detail map (world space), instead of the tile's flat face
        vec2 q = texture2D(fxmap, lm_uv).ba * 2.0 - 1.0;
        vec3 nw = vec3(q.x, sqrt(max(1.0 - dot(q, q), 0.0)), q.y);
        float d = dot(nw, light_w);
        dir = vec3(0.0);
        if (d > 0.0) {
            vec3 h = normalize(light_w + eye_w);
            dir = 0.8 * light_dif * d + light_spec * pow(max(dot(nw, h), 0.0), 13.0);
        }
    } else if (params.x > 0.5) {
        // the classic normals are not normalised (the cliff's are longer than 1): keep their length, restore what the
        // interpolation lost
        float len = length(n_eye);
        vec3 n = n_eye / max(len, 0.0001) * max(len, 1.0);
        float d = dot(n, light_dir);
        dir = vec3(0.0);
        if (d > 0.0) {
            vec3 h = normalize(light_dir + vec3(0.0, 0.0, 1.0));
            dir = 0.8 * light_dif * d + light_spec * pow(max(dot(n, h), 0.0), 13.0);
        }
    }
    return min((vec3(0.04) + 0.2 * light_amb + dir * sun) * ao, vec3(1.0));
}
"#;

/// The terrain. The seasons, frost and dew and the wet ground (fx_nature.rs, fx_wet.rs) run only when their uniforms are
/// above 0: fx1 = (wetness, the puddles' level: potential above it is a puddle, rain, time); fx2 = (spring freshness, autumn,
/// frost, dew); fx3.w the sparkle's cells per world unit; fx3.z above 1.5 the shoreline's wet band (fx_water.rs); `fxmap` r
/// the puddle potential, g grass.
pub fn terrain_fs() -> String {
    let (depth, lean) = (crate::fx_bunker::DEPTH, crate::fx_bunker::LEAN);
    format!(
        "{FRAG_HEAD}{GROUND_FS_HEAD}const float BOWL_DEPTH = {depth:.2};\nconst float BOWL_LEAN = {lean:.2};\n{}",
        r#"// the grass through the year: fresher in spring, a little golden in autumn (green pixels of grass ground only)
vec3 seasonal(vec3 c, float grass) {
    float gm = grass * clamp((c.g - max(c.r, c.b)) * 8.0, 0.0, 1.0) * smoothstep(0.6, 0.85, up_n);
    float l = dot(c, vec3(0.299, 0.587, 0.114));
    vec3 s = mix(c, c * vec3(1.04, 1.09, 0.90), fx2.x);
    s = mix(s, vec3(l * 1.22, l * 1.10, l * 0.60), fx2.y * 0.32);
    return mix(c, s, gm);
}
// early mornings: frost in patches (more in hollows), with a fine grain of rime
vec3 frosty(vec3 c, float grass, vec4 lm) {
    // level ground only (not the cliffs and walls)
    float gm = grass * (1.0 - lm.a) * smoothstep(0.6, 0.85, up_n);
    float patchy = noise(w_pos.xz * 0.012) * 0.6 + noise(w_pos.xz * 0.05) * 0.4 + 0.3 * (1.0 - lm.g);
    // above 1 the frost's slot carries the snow (fx_winter.rs): 1 + 2 x snow
    float snow = max(fx2.z - 1.0, 0.0) * 0.5;
    // a full frost lies as an even pale sheen; as the morning warms it melts back into the hollows and the shade, in
    // patches, before it goes (the port's own)
    float fr = min(fx2.z, 1.0);
    float f = gm * smoothstep(0.92 - fr, 1.25 - fr, patchy) * smoothstep(0.0, 0.25, fr);
    float l = dot(c, vec3(0.299, 0.587, 0.114));
    // rime: a fine grain of brighter crystals over the sheen
    float rime = hash(floor(w_pos.xz * 0.7));
    c = mix(c, vec3(0.84, 0.89, 0.94) * (0.58 + 0.6 * l), f * (0.30 + 0.14 * rime));
    if (snow > 0.0) {
        // under snow the grass is a dull winter green, pale and grey
        float lv = (1.0 - lm.a) * smoothstep(0.5, 0.85, up_n);
        float winter = min(snow * 2.0, 1.0) * lv;
        c = mix(c, vec3(l) * vec3(0.92, 0.98, 0.9) + vec3(0.04), winter * 0.55);
        // snow on the level ground (not the cliffs and walls, thinner on slopes), settling first in the hollows and the
        // shade, in drifts from smooth noise with a fine grain at their edges, spreading as it deepens
        float drift = noise(w_pos.xz * 0.015) * 0.45 + noise(w_pos.xz * 0.045) * 0.3 + noise(w_pos.xz * 0.16) * 0.25;
        float grain = hash(floor(w_pos.xz * 0.5));
        float lie = drift + 0.3 * (1.0 - lm.g) + 0.15 * (1.0 - smoothstep(0.75, 0.9, up_n)) + 0.18 * (grain - 0.5);
        float cov = lv * smoothstep(1.05 - 0.95 * snow, 1.17 - 0.95 * snow, lie);
        // near white whatever lies under it: the course's own light and shadow on it, a little blue in the shade
        vec3 lit = min(light(lm) * 1.12, vec3(1.0));
        float shade = dot(lit, vec3(0.333));
        vec3 white = mix(vec3(0.72, 0.8, 0.94), vec3(0.98, 0.99, 1.0), smoothstep(0.35, 0.9, shade)) * (0.62 + 0.45 * shade);
        white *= 0.96 + 0.06 * grain;
        c = mix(c, min(white, vec3(1.0)), cov * 0.97);
    }
    // (0.6 dropped the dew's twinkling white dots: on screen they read as flickering pixels, not dew)
    return c;
}
// wet ground: darker and a little glossy, with puddles mirroring the sky (rain rings in them while it rains)
vec3 wetted(vec3 c, float pot, vec4 lm) {
    float land = 1.0 - lm.a;
    float wet = fx1.x * land;
    land *= smoothstep(0.6, 0.85, up_n);
    // the map's potential, its edge broken up by a finer noise so the puddles' outlines are round and irregular
    pot += (noise(w_pos.xz * 0.09) - 0.5) * 0.10 + (noise(w_pos.xz * 0.23) - 0.5) * 0.04;
    float pud = smoothstep(fx1.y, fx1.y + 0.035, pot) * land;
    vec3 n = vec3((noise(w_pos.xz * 0.05) - 0.5) * 0.08, 1.0, (noise(w_pos.xz * 0.05 + 9.0) - 0.5) * 0.08);
    if (fx1.z > 0.0 && pud > 0.0) {
        vec2 q = w_pos.xz * 0.06;
        vec2 cell = floor(q);
        vec2 f = q - cell;
        float hc = hash(cell);
        vec2 ctr = vec2(hash(cell + 7.1), hash(cell + 3.3)) * 0.6 + 0.2;
        float ph = fract(fx1.w * 0.9 + hc);
        vec2 dv = f - ctr;
        float d = length(dv);
        float ring = (1.0 - smoothstep(0.0, 0.05, abs(d - ph * 0.35))) * (1.0 - ph);
        n.xz += dv / max(d, 0.001) * ring * 0.4 * fx1.z;
    }
    n = normalize(n);
    vec3 r = reflect(-eye_w, n);
    vec3 sky = mix(sky_low, sky_top, clamp((r.y - 0.55) * 2.0, 0.0, 1.0));
    float fres = clamp(1.0 - dot(n, eye_w), 0.0, 1.0);
    c *= 1.0 - 0.24 * wet;
    c = mix(c, sky, wet * (0.05 + 0.12 * fres));
    float rim = smoothstep(fx1.y - 0.08, fx1.y, pot) * (1.0 - pud) * land;
    c *= 1.0 - 0.18 * rim * min(fx1.x * 2.0, 1.0);
    vec3 pc = mix(c * 0.42, sky * 0.78, 0.42 + 0.3 * fres);
    if (fx3.x > 0.5 && pud > 0.0) {
        // Reflections in the puddles (fx_reflect.rs): what stands by the puddle, mirrored about its feet, rippled by the
        // rain rings and the surface's slight unevenness, a little darker than itself
        vec4 rf = texture2D(prefl, gl_FragCoord.xy * cover.zw + n.xz * vec2(0.06, 0.04));
        pc = mix(pc, rf.rgb * 0.7 + sky * 0.22, rf.a * 0.62);
    }
    vec3 hv = normalize(light_w + eye_w);
    pc += light_spec * pow(max(dot(n, hv), 0.0), 60.0) * 0.8 * cloud_sun();
    return mix(c, pc, pud);
}
// a soft square wave across bands `wd` wide (-1 .. 1), eased to nothing as a band gets near a pixel or two across
float bands(float x, float wd, float aa) {
    float s = sin(x * 3.14159 / wd);
    float k = clamp(aa * 3.0 / wd, 0.02, 1.0);
    return clamp(s / k, -1.0, 1.0) * (1.0 - smoothstep(0.12, 0.35, aa / wd));
}
// the art's own colour with its stripes evened out: the original's fairway tiles carry three light and dark bands across
// a tile (its greens four, finer), so four samples half a band apart along both of the tile's axes cancel them, whichever
// way the tile is turned; the alpha (the blend tiles' edges) is the art's own, and the samples are weighted by it
vec3 evened(float off) {
    vec4 a = texture2D(tex, uv);
    vec4 b = texture2D(tex, fract(uv + vec2(off, 0.0)));
    vec4 c2 = texture2D(tex, fract(uv + vec2(0.0, off)));
    vec4 d = texture2D(tex, fract(uv + vec2(off, off)));
    // weighted by their alpha: a blend tile's clear part has no colour of its own to take
    vec3 sum = a.rgb * a.a + b.rgb * b.a + c2.rgb * c2.a + d.rgb * d.a;
    return sum / max(a.a + b.a + c2.a + d.a, 0.001) * color.rgb;
}
// mowing stripes (fx_mow.rs): the fairways and tees in bands along their hole's line, the greens in a checkerboard; on
// the grass's green pixels only, stronger as the view looks along them, as laid grass catches the light. `reflt` is the
// mowing map here (the terrain does not read the reflections): rg the direction, b fairway, a green. fx4 = (strength,
// 1 / the map's width and depth, world units a pixel).
vec3 mown(vec3 c) {
    vec2 q = w_pos.xz * fx4.yz + 0.5;
    vec4 m = texture2D(reflt, q);
    if (m.b + m.a < 0.02) return c;
    // the direction of the tile's own hole, from its texel's centre (one texel a tile of 100 world units): blended between
    // two holes' tiles the bands would swirl
    vec2 n = 1.0 / (fx4.yz * 100.0);
    vec2 dir = texture2D(reflt, (floor(q * n) + 0.5) / n).rg;
    if (water.w < 0.5) {
        // (curved.rs evens its own pictures)
        c = mix(c, evened(1.0 / 6.0), m.b);
        c = mix(c, evened(0.125), m.a);
    }
    vec2 d = dir * 2.0 - 1.0;
    d = d / max(length(d), 0.001);
    vec2 p = vec2(dot(w_pos.xz, d), dot(w_pos.xz, vec2(-d.y, d.x)));
    float fw = bands(p.y, 22.0, fx4.w);
    float gr = bands(p.x, 14.0, fx4.w) * bands(p.y, 14.0, fx4.w);
    float v = fw * m.b + gr * m.a * 0.8;
    vec2 e = eye_w.xz / max(length(eye_w.xz), 0.001);
    v *= 0.55 + 0.45 * abs(dot(e, d));
    float gm = clamp((c.g - max(c.r, c.b)) * 10.0, 0.0, 1.0) * smoothstep(0.6, 0.85, up_n);
    return c * (1.0 + fx4.x * v * gm);
}
// the bunkers' bowls (fx_bunker.rs): `shmask` is their map here (the terrain does not read the cast shadows): rg the lean,
// b the depth, a the ground in reach of sand. shade = (towards the light along the ground, 1 / the map's width and
// depth).
void bunker() {
    vec2 q = w_pos.xz * shade.zw + 0.5;
    vec4 m = texture2D(shmask, q);
    if (m.a < 0.004) return;
    // the sun's height; near the horizon it is taken a little higher, so the far side of a bowl always keeps its light
    float rise = max(light_w.y / max(length(light_w.xz), 0.001), 0.36);
    float t = dot((m.rg - 128.0 / 255.0) * 2.0 * BOWL_LEAN, shade.xy) / rise;
    // (a high sun lights the level sand nearly full already: its bright side gains less)
    lean = clamp(1.0 + 0.6 * t * (t > 0.0 ? 0.36 * 0.8 / rise : 1.0), 0.44, 1.48);
    // up from here towards the sun: the lip stands between where the ground on the way is higher than the ray
    float reach = BOWL_DEPTH * m.b / rise;
    float over = 0.0;
    for (int i = 1; i <= 8; i++) {
        float s = reach * float(i) / 8.0;
        float d = texture2D(shmask, q + shade.xy * s * shade.zw).b;
        over = max(over, (m.b - d) * BOWL_DEPTH - s * rise);
    }
    lip = 1.0 - 0.8 * params.y * smoothstep(0.0, 12.0, over);
}
void main() {
    vec4 lm = texture2D(lmap, lm_uv);
    if (shade.z > 0.0) bunker();
    vec4 c = texture2D(tex, uv) * color;
    if (c.a <= params.w) discard;
    if (fx4.x > 0.0) c.rgb = mown(c.rgb);
    vec4 dm = vec4(0.0);
    if (fx1.x + fx2.x + fx2.y + fx2.z + fx2.w > 0.0) {
        dm = texture2D(fxmap, lm_uv);
        if (fx2.x + fx2.y > 0.0) c.rgb = seasonal(c.rgb, dm.g);
    }
    vec3 raw = c.rgb;
    c.rgb *= light(lm);
    // a pack's molten rock (app.rs `molten`) keeps its own light, whatever the hour
    if (water.z > 0.0) c.rgb = mix(c.rgb, max(c.rgb, raw), water.z * smoothstep(0.42, 0.68, raw.r - raw.b) * smoothstep(0.55, 0.8, raw.r));
    if (fx2.z + fx2.w > 0.0) c.rgb = frosty(c.rgb, dm.g, lm);
    if (fx1.x > 0.0) c.rgb = wetted(c.rgb, dm.r, lm);
    if (fx3.z > 1.5 && lm.b < 0.5) {
        // the shoreline (the port's own): the ground a little darker in a narrow, uneven band where the water wets it
        float far = (0.5 - lm.b) * 6.0;
        float band = 1.0 - smoothstep(0.03, 0.16 + 0.10 * noise(w_pos.xz * 0.04), far);
        c.rgb *= 1.0 - 0.15 * band * (1.0 - lm.a);
    }
    c.rgb = misty(c.rgb, lm);
    gl_FragColor = c;
}
"#
    )
}

pub fn water_fs() -> String {
    format!(
        "{FRAG_HEAD}{GROUND_FS_HEAD}{}",
        r#"// the slope of the surface (world units; a tile is 100): a few travelling waves, their crests bent by noise so they do not
// line up, and finer noise ripples
// (`far` 0..1 each: how much of the two finest is too small for the screen's pixels, and left out)
vec2 waves(vec2 p, float t, vec2 far) {
    vec2 q = p + (vec2(noise(p * 0.011 + t * 0.05), noise(p * 0.011 + 31.0 - t * 0.04)) - 0.5) * 90.0;
    vec2 g = vec2(0.0);
    vec2 d1 = vec2(0.80, 0.60); g += d1 * cos(dot(d1, q) * 0.047 + t * 1.1) * 0.055;
    vec2 d2 = vec2(-0.45, 0.89); g += d2 * cos(dot(d2, q) * 0.071 + t * 1.6) * 0.045;
    vec2 d3 = vec2(0.97, -0.24); g += d3 * cos(dot(d3, q) * 0.113 - t * 2.1) * 0.035;
    vec2 d4 = vec2(-0.70, -0.71); g += d4 * cos(dot(d4, q) * 0.191 + t * 2.7) * 0.025;
    vec2 r = p * 0.09;
    g += (vec2(noise(r + vec2(t * 0.35, 0.0)), noise(r + vec2(13.0, -t * 0.3))) - 0.5) * 0.10 * (1.0 - far.x);
    g += (vec2(noise(r * 2.7 - t * 0.5), noise(r * 2.7 + 5.0 + t * 0.45)) - 0.5) * 0.06 * (1.0 - far.y);
    return g;
}
// The port's own water options (OpenSGolf 0.4, docs/ENHANCED.md "Water"), each skipped while its uniform is 0:
// fx1 = (rain rings, the painterly waves' strength, ice, caustics); params.w the wind's heading (radians, world x towards z);
// |fx3.w| the waves' size in world units, fx3.w above 0 the truer colour with depth; water.w the distance haze the colour
// makes up for (fx_light.rs draws the haze over the frame); fx3.z 2 the shoreline (1 the reflections' lapping).

// a wave's crest as a painter dabs it: in each cell (`q` in cells, x along the wind) now and then a short crescent of light
// lying across the wind, its trough a little darker on the upwind side; it swells, drifts downwind and fades
float crest(vec2 q, float t, float salt, out float tr) {
    vec2 cell = floor(q);
    vec2 f = q - cell - 0.5;
    float h1 = hash(cell + salt);
    float h2 = hash(cell + salt + 19.7);
    float ph = fract(t + h1);
    vec2 d = f - (vec2(h1, h2) - 0.5) * 0.45 - vec2((ph - 0.5) * 0.4, 0.0);
    // bent a little, as a brush stroke is
    d.x += d.y * d.y * (h2 - 0.5) * 1.6;
    float e1 = length(d * vec2(3.4, 1.0));
    float e2 = length((d + vec2(0.07, 0.0)) * vec2(3.4, 1.12));
    float life = sin(ph * 3.14159) * step(0.42, h2) * (0.6 + 0.4 * h1);
    tr = (1.0 - smoothstep(0.18, 0.34, e2)) * life;
    return (1.0 - smoothstep(0.26, 0.40, e1)) * smoothstep(0.22, 0.34, e2) * life;
}
// rings opening where raindrops fall, in three staggered layers of cells (`s` cells per world unit); a ring is never drawn
// thinner than a pixel, but fainter instead
float rings(vec2 p, float t, float s, float k) {
    float r = 0.0;
    float thin = max(0.06, 1.2 * fx4.w * s);
    for (int i = 0; i < 3; i++) {
        float fi = float(i);
        vec2 q = p * s + vec2(fi * 0.5, fi * 0.37);
        vec2 cell = floor(q);
        vec2 f = q - cell;
        float hc = hash(cell + fi * 17.0);
        float ph = fract(t * 0.9 + hc);
        float on = step(hash(cell + vec2(floor(t * 0.9 + hc), fi * 5.0)), k);
        vec2 ctr = vec2(hash(cell + 7.1 + fi), hash(cell + 3.3 + fi)) * 0.6 + 0.2;
        float d = length(f - ctr);
        r += (1.0 - smoothstep(0.0, thin, abs(d - ph * 0.42))) * (1.0 - ph) * on;
    }
    return min(r * 0.06 / thin, 1.0);
}
// the lamps and lit windows mirrored in the water (fx_lamplight.rs draws them into `prefl`; fx4.y how much of it shows, fx4.z
// the target's pixels to a world unit, fx2 the part of the screen they reach, from its lower left to its upper right). A wave leaning towards or from the viewer (`g` the slope) mirrors what is higher or
// lower, one leaning aside what is beside it but far less, so a light is drawn out into a streak down the screen, broken into
// bars where the waves lie across it
vec3 lamplit(vec2 g, float t) {
    vec2 at = gl_FragCoord.xy * cover.zw;
    vec2 px = fx4.z * cover.zw;
    vec2 v = normalize(eye_w.xz + vec2(0.0001));
    vec2 side = vec2(v.y, -v.x);
    vec2 q = vec2(dot(w_pos.xz, side) * 0.035, dot(w_pos.xz, v) * 0.13);
    float n1 = noise(q + vec2(t * 0.15, t * 0.55));
    float n2 = noise(q * 2.1 - vec2(t * 0.2, -t * 0.8));
    // (and its sides are ragged)
    vec2 lean = vec2(dot(g, side) * 38.0 + (n2 - 0.5) * 16.0, dot(g, v) * 60.0);
    vec3 l = texture2D(prefl, at + lean * 0.5 * px).rgb * 0.30;
    l += texture2D(prefl, at + (lean * 0.8 + vec2(0.0, 9.0)) * px).rgb * 0.24;
    l += texture2D(prefl, at + (lean + vec2(0.0, 19.0)) * px).rgb * 0.18;
    l += texture2D(prefl, at + (lean * 1.2 + vec2(0.0, 31.0)) * px).rgb * 0.13;
    l += texture2D(prefl, at + (lean * 1.4 + vec2(0.0, 45.0)) * px).rgb * 0.10;
    l += texture2D(prefl, at + (lean * 0.8 - vec2(0.0, 9.0)) * px).rgb * 0.12;
    float bars = n1 * 0.65 + n2 * 0.35;
    return l * (0.22 + 1.05 * smoothstep(0.30, 0.68, bars));
}
void main() {
    vec4 lm = texture2D(lmap, lm_uv);
    vec4 tc = texture2D(tex, uv);
    // fx4.x 1: the water in the Curved ground extra's pictures (curved.rs), its strength in their alpha, over the ground
    bool own = fx4.x > 0.5;
    if (own && tc.a < 0.01) discard;
    vec4 c = tc * color;
    // the hollows' shade (the occlusion) is the bed's: the surface over it is level and open to the sky; and the land's own
    // shadow, as every shadow, is fainter on water
    float hill = lm.r;
    lm.rg = mix(lm.rg, vec2(1.0), vec2(0.55, 0.85) * clamp((lm.b - 0.5) * 12.0, 0.0, 1.0));
    // a cloud's shadow hardly dims the water's own colour, most of which is the sky's; the sparkle goes under it (below)
    cloud_k = 0.45;
    c.rgb *= light(lm);
    cloud_k = 1.0;
    // where the picture is the water itself and not its bank (rocks, grass, sand drawn into the edge pieces): close to the
    // texture's own middle colour, read from a small mip level
    vec3 ref = texture2D(tex, vec2(0.5, 0.5), 5.0).rgb;
    float wet = own ? 1.0 : 1.0 - smoothstep(0.10, 0.26, length(tc.rgb - ref));
    // a frozen property's lake (fx_winter.rs `FROZEN`): its tiles are drawn as ice, so it is lit as the land is, dry
    bool solid = fx1.z > 1.0;
    if (solid) wet = 0.0;
    float sd = (lm.b - 0.5) * 6.0; // tiles into the water from the shore (fx.rs: up to three)
    float t = water.x;
    bool truer = fx3.w > 0.0;
    float wsize = abs(fx3.w);
    vec2 wd = vec2(cos(params.w), sin(params.w));
    // everything on the water keeps its place and size on the course at every zoom; what gets too fine for the pixels
    // (fx4.w world units each) fades out, where it would otherwise turn into flickering dots
    float upx = fx4.w;
    vec2 g = waves(w_pos.xz, t, vec2(smoothstep(5.0, 11.0, upx), smoothstep(2.0, 5.0, upx)));
    float wk = fx1.y;
    float ice = 0.0;
    float reach = 0.0;
    float edge = 0.0;
    if (fx1.z > 0.0) {
        // the ice reaches in from the shore: a small pond (the light map's alpha just under 1, fx.rs `small_ponds`) freezes
        // over as the cold snap deepens; a larger water gets a thin rim, under half a tile, its edge notched and broken into
        // loose plates
        bool pond = lm.a < 0.999;
        reach = fx1.z * (pond ? 1.6 : 0.42);
        edge = sd + (noise(w_pos.xz * 0.022) - 0.5) * (pond ? 0.5 : 0.26) + (noise(w_pos.xz * 0.09) - 0.5) * 0.14
             + (noise(w_pos.xz * 0.23) - 0.5) * 0.06;
        ice = 1.0 - smoothstep(reach - 0.025, reach, edge);
        float floe = smoothstep(0.64, 0.67, noise(w_pos.xz * 0.075 + 3.7)) * (1.0 - smoothstep(reach, reach + 0.22, edge));
        ice = max(ice, floe * step(0.05, reach));
    }
    float hi = 0.0;
    float lo = 0.0;
    if (wk > 0.0) {
        // the waves follow the wind: their slope grows with it (calm water at dawn, choppy in a storm)
        g *= 0.45 + 0.9 * wk;
        vec2 q = vec2(dot(w_pos.xz, wd), dot(w_pos.xz, vec2(-wd.y, wd.x)) * 0.7) / wsize;
        float tr1;
        float tr2;
        float c1 = crest(q, t * (0.10 + 0.14 * wk), 0.0, tr1);
        float c2 = crest(q * 1.6 + vec2(0.5, 0.31), t * (0.14 + 0.18 * wk), 7.0, tr2);
        // fewer and fainter crests on calm water
        float many = smoothstep(0.15, 0.75, wk + 0.3 * (noise(w_pos.xz / (wsize * 6.0)) - 0.5));
        float amp = (0.12 + 0.88 * wk) * (1.0 - ice) * (1.0 - smoothstep(8.0, 22.0, upx));
        hi = (c1 * (0.4 + 0.6 * many) + 0.7 * c2 * many) * amp;
        lo = (tr1 * (0.4 + 0.6 * many) + 0.7 * tr2 * many) * amp;
        g += wd * (hi - lo) * 0.10;
    }
    // the shadows cast on the water (fx_shadow.rs): softer than on the ground and bent by the ripples. They dim the water's
    // own colour, most in the shallows where the bottom shows and hardly out where it is deep, and not the sky mirrored in
    // it; the sun's web and sparkle are gone inside them, and what lies on the surface (foam, ice) takes them whole
    vec3 taken = vec3(1.0); // what fx_cast_shade is going to multiply this pixel by
    vec3 lies = vec3(1.0);
    float open = 1.0;
    if (shade.w > 0.0) {
        vec2 at = gl_FragCoord.xy * cover.zw;
        taken = mix(shade.rgb, vec3(1.0), texture2D(shmask, at).r);
        vec2 px = shade.w * cover.zw;
        vec2 s = at + g * 48.0 * px;
        vec2 o = 5.0 * px;
        open = 0.25 * (texture2D(shmask, s + vec2(o.x, 0.4 * o.y)).r + texture2D(shmask, s + vec2(-0.4 * o.x, o.y)).r
                     + texture2D(shmask, s - vec2(o.x, 0.4 * o.y)).r + texture2D(shmask, s - vec2(-0.4 * o.x, o.y)).r);
        lies = mix(shade.rgb, vec3(1.0), open);
        float seen = mix(0.8, 0.4, smoothstep(0.0, 1.6, sd));
        c.rgb *= mix(vec3(1.0), lies, seen * wet);
    }
    vec3 n = normalize(vec3(-g.x, 1.0, -g.y));
    vec3 r = reflect(-eye_w, n);
    // calm water reflects the pale sky low down; only slopes turned up catch the deeper colour above
    vec3 sky = mix(sky_low, sky_top, clamp((r.y - 0.62) * 2.5, 0.0, 1.0));
    float fres = clamp(1.0 - dot(n, eye_w), 0.0, 1.0);
    float refl = water.y * (0.55 + 0.9 * fres * fres);
    float sun = mix(1.0, hill, params.y) * cloud_sun() * open;
    if (truer) {
        // the theme's own water colour kept: lighter and greener in the shallows, a deeper blue out in the middle, a
        // little richer; the sky it mirrors is the sky's own blue, not its pale horizon, and weaker, so the water does not
        // go grey
        float deep = smoothstep(0.25, 2.6, sd);
        // the shallows lighter and, where the art is a deep blue, turned towards turquoise (the tropics' water is already)
        float blue = clamp((c.b - c.g) * 3.0, 0.0, 1.0);
        vec3 shallow = c.rgb * mix(vec3(1.06, 1.08, 1.04), vec3(0.98, 1.14, 1.05), blue) + vec3(0.0, 0.03, 0.03) * blue;
        vec3 depths = c.rgb * mix(vec3(0.93, 0.97, 1.02), vec3(0.97, 1.0, 1.08), blue) + vec3(0.0, 0.01, 0.02) * blue;
        vec3 tinted = mix(shallow, depths, deep);
        float l = dot(tinted, vec3(0.299, 0.587, 0.114));
        // and brighter, as the original's water is
        tinted = max(mix(vec3(l), tinted, 1.06), vec3(0.0)) * 1.1;
        c.rgb = mix(c.rgb, tinted, wet);
        // the sky mirrored as a brighter wash of the water's own colour, a little of the sky's in it
        sky = mix(c.rgb * 1.45, mix(sky_top, sky_low, 0.4), 0.3);
        refl *= 0.6;
    }
    c.rgb = mix(c.rgb, sky, refl * wet);
    // what stands round the water mirrored in it (fx_reflect.rs: drawn flipped into `reflt`), rippled by the waves
    if (fx3.x > 0.0) {
        vec4 rf = texture2D(reflt, gl_FragCoord.xy * cover.zw + g * vec2(21.0, 10.6) * cover.zw / max(upx, 0.01));
        float k = fx3.x * wet * (1.0 - ice);
        c.rgb = c.rgb * (1.0 - rf.a * k) + rf.rgb * k;
    }
    if (fx1.w > 0.0) {
        // caustics: the sun's light rippling over the bottom of shallow water (fx1.w: how sunny it is)
        vec2 cp = w_pos.xz / (wsize * 0.55);
        float a1 = noise(cp + vec2(t * 0.23, t * 0.15));
        float a2 = noise(cp * 1.41 + vec2(-t * 0.19, t * 0.21) + 5.0);
        float web = smoothstep(0.55, 1.0, 1.0 - abs(a1 - a2) * 2.6);
        float shallow = (1.0 - smoothstep(0.2, 1.4, sd)) * smoothstep(0.02, 0.15, sd);
        web *= 1.0 - smoothstep(6.0, 16.0, upx);
        c.rgb += vec3(0.95, 1.0, 0.86) * web * web * shallow * fx1.w * 0.11 * sun * wet * (1.0 - ice);
    }
    if (wk > 0.0) {
        // the waves' painterly light: crests catch the sky's light, the troughs behind them a little darker
        vec3 lit = mix(sky_low, vec3(1.0), 0.35) * min(light(lm) * 1.2, vec3(1.0)) * lies;
        c.rgb = mix(c.rgb, lit, clamp(hi * 0.36, 0.0, 0.6) * wet);
        c.rgb *= 1.0 - 0.12 * clamp(lo, 0.0, 1.0) * wet;
    }
    if (fx1.x > 0.0) {
        // rain: rings opening across the surface, more of them the harder it rains
        float rr = rings(w_pos.xz, t, 1.0 / (wsize * 0.42), fx1.x * 0.75) * (1.0 - ice);
        c.rgb = mix(c.rgb, mix(sky_low, vec3(1.0), 0.5) * light(lm), rr * 0.5 * wet);
    }
    // sparkle: the decoded light's highlight. The sun is never behind the water in this view, so a mirror highlight would not
    // show; instead the facets that the waves turn towards the half vector (more than calm water is) glint, broken up by noise
    vec3 h = normalize(light_w + eye_w);
    float lift = dot(n, h) - h.y;
    float sheen = smoothstep(0.0, 0.10, lift);
    float glint = smoothstep(0.70, 0.95, noise(w_pos.xz * 0.45 + vec2(t * 1.3, -t * 0.9)))
                * smoothstep(0.60, 0.90, noise(w_pos.xz * 0.21 - vec2(t * 0.4, t * 0.6)));
    glint = mix(glint, 0.012, smoothstep(1.8, 5.0, upx));
    c.rgb += (light_spec * 0.5 + 0.5) * (0.10 * sheen * min(water.z, 1.0) + 0.9 * glint * sheen * water.z) * sun * wet * (1.0 - ice);
    // foam along the shore: bands drifting in, broken by noise
    float band = 1.0 - smoothstep(0.03, 0.28, sd);
    float wash = 0.5 + 0.5 * sin(sd * 38.0 - t * 1.6 + noise(w_pos.xz * 0.05) * 6.0);
    float foam = band * smoothstep(0.45, 0.95, wash * (0.6 + 0.6 * noise(w_pos.xz * 0.12 + t * 0.2)));
    float wetfoam = own ? 1.0 : 1.0 - smoothstep(0.14, 0.40, length(tc.rgb - ref));
    c.rgb = mix(c.rgb, vec3(0.94, 0.97, 1.0) * light(lm) * lies, foam * 0.55 * wetfoam * step(0.0, sd) * (1.0 - ice));
    if (fx3.z > 1.5) {
        // the shoreline: two lines of water lapping in and out, the nearer one bright, a wet sheen behind them, and the
        // bank's own sand and grass a little darker where it is wet
        float lw = 0.07 + 0.05 * sin(t * 1.1 + noise(w_pos.xz * 0.02) * 6.28);
        float lw2 = 0.20 + 0.05 * sin(t * 1.1 - 1.9 + noise(w_pos.xz * 0.02 + 4.0) * 6.28);
        float on = step(0.0, sd) * wetfoam * (1.0 - ice);
        float lap = (1.0 - smoothstep(0.015, 0.05, abs(sd - lw))) * on;
        float lap2 = (1.0 - smoothstep(0.01, 0.04, abs(sd - lw2))) * on * (0.5 + 0.5 * noise(w_pos.xz * 0.08 + t * 0.3));
        vec3 white = vec3(0.96, 0.99, 1.0) * min(light(lm) * 1.1, vec3(1.0)) * lies;
        c.rgb = mix(c.rgb, white, lap * 0.72 + lap2 * 0.38);
        c.rgb += (1.0 - smoothstep(0.0, lw, sd)) * on * 0.09;
        c.rgb *= 1.0 - 0.14 * (1.0 - wetfoam) * (1.0 - smoothstep(0.0, 0.45, sd));
    } else if (fx3.z > 0.0) {
        // the water lapping at the shore: a thin line running up and back, the wet sheen behind it
        float lw = 0.06 + 0.045 * sin(t * 1.25 + noise(w_pos.xz * 0.02) * 6.28);
        float on = step(0.0, sd) * wetfoam;
        float lap = (1.0 - smoothstep(0.0, 0.04, abs(sd - lw))) * on;
        c.rgb = mix(c.rgb, vec3(0.95, 0.98, 1.0) * light(lm) * lies, lap * fx3.z * 0.6);
        c.rgb += (1.0 - smoothstep(0.0, lw, sd)) * on * 0.07 * fx3.z;
    }
    if (solid) {
        // only the sheen, as below
        float sheen_i = smoothstep(0.55, 0.85, noise(w_pos.xz * vec2(0.007, 0.022) + vec2(t * 0.002, 0.0)));
        c.rgb = mix(c.rgb, mix(sky_low, vec3(1.0), 0.5) * min(light(lm), vec3(1.0)), sheen_i * 0.16);
    } else if (ice > 0.0) {
        // ice: pale and see-through, thicker and whiter towards the bank, patches of clear dark ice and of a dusting of
        // snow, a broad sheen, a few cracks, and a thin broken lip of light where it meets the open water
        vec3 lit = min(light(lm) * 1.2 + 0.08, vec3(1.0)) * lies;
        float thick = clamp((reach - edge) / max(reach, 0.3), 0.0, 1.0);
        float dust = smoothstep(0.45, 0.8, noise(w_pos.xz * 0.035 + 9.1) * 0.7 + noise(w_pos.xz * 0.11) * 0.3);
        float clear = smoothstep(0.55, 0.75, noise(w_pos.xz * 0.016 + 2.3)) * (1.0 - dust);
        float streak = noise(w_pos.xz * vec2(0.012, 0.05)) * 0.6 + noise(w_pos.xz * 0.03) * 0.4;
        vec3 pale = vec3(0.86, 0.92, 0.97) * (0.94 + 0.10 * streak);
        vec3 iced = mix(c.rgb, pale * lit, 0.52 + 0.26 * thick + 0.18 * dust - 0.26 * clear);
        // the sheen: a soft band of the sky's light lying across the ice
        float sheen_i = smoothstep(0.55, 0.85, noise(w_pos.xz * vec2(0.007, 0.022) + vec2(t * 0.002, 0.0)));
        iced = mix(iced, mix(sky_low, vec3(1.0), 0.5) * lit, sheen_i * 0.22 * (1.0 - dust));
        // cracks: wandering dark lines where the water shows through, with a pale edge beside them
        float r1 = abs(noise(w_pos.xz * 0.028 + 5.3) - 0.5);
        float r2 = abs(noise(w_pos.xz * 0.075 + 1.7) - 0.5);
        float gate = smoothstep(0.4, 0.6, noise(w_pos.xz * 0.013 + 4.4));
        float crack = (1.0 - smoothstep(0.0, 0.018, r1)) * gate
                    + (1.0 - smoothstep(0.0, 0.012, r2)) * 0.6 * smoothstep(0.5, 0.7, noise(w_pos.xz * 0.02 + 8.2));
        float crack_lit = smoothstep(0.018, 0.03, r1) * (1.0 - smoothstep(0.03, 0.045, r1)) * gate;
        iced = mix(iced, c.rgb * 0.88, clamp(crack, 0.0, 1.0) * 0.55 * (1.0 - dust * 0.6));
        iced = mix(iced, vec3(0.97, 0.99, 1.0) * lit, crack_lit * 0.25);
        // the lip of the ice at the open water, broken, and frost along the bank
        float lip = smoothstep(reach - 0.09, reach - 0.02, edge) * smoothstep(0.35, 0.6, noise(w_pos.xz * 0.06 + 6.6));
        float frost = 1.0 - smoothstep(0.01, 0.07, sd);
        iced = mix(iced, vec3(0.97, 0.99, 1.0) * lit, clamp(lip * 0.6 + frost * 0.45, 0.0, 0.8));
        c.rgb = mix(c.rgb, iced, ice * wetfoam);
    }
    if (truer && water.w > 0.0) {
        // the distance haze drawn over the frame (fx_light.rs) pales the water towards the top of the screen more than the
        // land; part of it is made up for here, so a lake keeps its blue up there
        float y = gl_FragCoord.y * cover.w;
        float a = water.w * pow(smoothstep(0.3, 1.0, y), 1.4);
        float k = a * 0.6 / max(1.0 - a, 0.2);
        // (less in a shadow, which it would turn black)
        k *= 0.3 + 0.7 * sun;
        c.rgb = clamp(c.rgb + (c.rgb - sky_low) * k * wet, 0.0, 1.0);
    }
    vec2 sc = gl_FragCoord.xy * cover.zw;
    if (fx4.y > 0.0 && sc.x > fx2.x && sc.y > fx2.y && sc.x < fx2.z && sc.y < fx2.w) c.rgb += lamplit(g, t) * (1.0 - 0.45 * c.rgb) * fx4.y * wet * (1.0 - 0.6 * ice);
    c.rgb = misty(c.rgb, lm);
    if (shade.w > 0.0) {
        // the whole frame's ground is multiplied by the shadows later, what floats on the water and crosses it included: made
        // up for here where it is the water itself (its colour kept where it would grow brighter than white)
        vec3 full = c.rgb / max(taken, vec3(0.05));
        full /= max(max(full.r, max(full.g, full.b)), 1.0);
        c.rgb = mix(c.rgb, full, wet);
    }
    gl_FragColor = c;
}
"#
    )
}

// ---- post-processing ------------------------------------------------------------------------------------------------------

/// A full-screen pass: in_pos is in clip space, in_uv the source's coordinates.
pub const POST_VS: &str = r#"#version 100
attribute vec3 in_pos;
attribute vec2 in_uv;
varying highp vec2 uv;
void main() {
    gl_Position = vec4(in_pos, 1.0);
    uv = in_uv;
}
"#;

/// Downsampling: a 4 x 4 box from four bilinear taps; `p.z` > 0.5 keeps only what is brighter than the threshold p.w (the
/// bloom's bright pass). p.xy is one source texel.
pub fn down_fs() -> String {
    format!(
        "{FRAG_HEAD}{}",
        r#"varying highp vec2 uv;
uniform sampler2D src;
uniform vec4 p;
void main() {
    vec2 o = p.xy;
    vec3 c = (texture2D(src, uv + vec2(-o.x, -o.y)).rgb + texture2D(src, uv + vec2(o.x, -o.y)).rgb
            + texture2D(src, uv + vec2(-o.x, o.y)).rgb + texture2D(src, uv + vec2(o.x, o.y)).rgb) * 0.25;
    if (p.z > 0.5) {
        float l = max(c.r, max(c.g, c.b));
        c *= smoothstep(p.w, p.w + 0.25, l);
    }
    gl_FragColor = vec4(c, 1.0);
}
"#
    )
}

/// A separable 9-tap Gaussian in five bilinear fetches along p.xy (one texel in the blur's direction).
pub fn blur_fs() -> String {
    format!(
        "{FRAG_HEAD}{}",
        r#"varying highp vec2 uv;
uniform sampler2D src;
uniform vec4 p;
void main() {
    vec2 d = p.xy;
    vec3 c = texture2D(src, uv).rgb * 0.2270270;
    c += (texture2D(src, uv + d * 1.3846154).rgb + texture2D(src, uv - d * 1.3846154).rgb) * 0.3162162;
    c += (texture2D(src, uv + d * 3.2307692).rgb + texture2D(src, uv - d * 3.2307692).rgb) * 0.0702703;
    gl_FragColor = vec4(c, 1.0);
}
"#
    )
}

/// The composite: the course, the tilt-shift blur by screen height (tilt = strength, focus centre, focus half height, 0),
/// the bloom (glow.x), the colour grade (grade = contrast, vibrance, texel w, texel h; tint multiplies), the vignette
/// (glow.y; glow.z the aspect ratio) and the contrast-adaptive sharpening (glow.w its strength, 0 off).
pub fn composite_fs() -> String {
    format!(
        "{FRAG_HEAD}{}",
        r#"varying highp vec2 uv;
uniform sampler2D scene;
uniform sampler2D blurred;
uniform sampler2D bloom;
uniform vec4 tilt;
uniform vec4 glow;
uniform vec4 grade;
uniform vec4 tint;
void main() {
    vec3 c = texture2D(scene, uv).rgb;
    if (glow.w > 0.0) {
        // contrast-adaptive sharpening (after AMD's CAS): the four neighbours pulled away, less where the local contrast is
        // already high, so edges get no halo and flat areas no noise
        vec3 n = texture2D(scene, uv + vec2(0.0, grade.w)).rgb;
        vec3 s = texture2D(scene, uv - vec2(0.0, grade.w)).rgb;
        vec3 e = texture2D(scene, uv + vec2(grade.z, 0.0)).rgb;
        vec3 w = texture2D(scene, uv - vec2(grade.z, 0.0)).rgb;
        vec3 mn = min(c, min(min(n, s), min(e, w)));
        vec3 mx = max(c, max(max(n, s), max(e, w)));
        vec3 amp = sqrt(clamp(min(mn, 1.0 - mx) / max(mx, vec3(0.0001)), 0.0, 1.0));
        vec3 wt = -amp * mix(0.08, 0.2, glow.w);
        c = clamp((c + (n + s + e + w) * wt) / (1.0 + 4.0 * wt), mn, mx);
    }
    if (tilt.x > 0.0) {
        // uv.y runs up the screen in a render target
        float k = smoothstep(tilt.z, tilt.z + 0.28, abs(uv.y - tilt.y)) * tilt.x;
        c = mix(c, texture2D(blurred, uv).rgb, k);
    }
    if (glow.x > 0.0) c += texture2D(bloom, uv).rgb * glow.x;
    if (grade.x > 0.0) {
        c = (c - 0.5) * grade.x + 0.5;
        float l = dot(c, vec3(0.299, 0.587, 0.114));
        float sat = max(c.r, max(c.g, c.b)) - min(c.r, min(c.g, c.b));
        c = mix(vec3(l), c, 1.0 + grade.y * (1.0 - sat));
        c *= tint.rgb;
    }
    if (glow.y > 0.0) {
        vec2 q = (uv - 0.5) * vec2(glow.z, 1.0);
        c *= 1.0 - glow.y * smoothstep(0.35, 1.05, length(q));
    }
    gl_FragColor = vec4(clamp(c, 0.0, 1.0), 1.0);
}
"#
    )
}

/// The cast shadows' composite's full-screen quad, at the far end of the depth range: drawn with the depth test "greater",
/// it shades only where the ground was drawn (not the sky or the black beyond the map).
pub const SHADE_VS: &str = r#"#version 100
attribute vec3 in_pos;
attribute vec2 in_uv;
varying highp vec2 uv;
void main() {
    gl_Position = vec4(in_pos.xy, 0.9999, 1.0);
    uv = in_uv;
}
"#;

/// The cast shadows' composite (fx_shadow.rs): the frame multiplied by the shadow mask (`mask` holds the light left: white
/// where nothing casts, darker under the silhouettes), the shade tinted by `tint` (the colour of full shadow).
pub fn shade_fs() -> String {
    format!(
        "{FRAG_HEAD}{}",
        r#"varying highp vec2 uv;
uniform sampler2D mask;
uniform vec4 tint;
void main() {
    float m = texture2D(mask, uv).r;
    gl_FragColor = vec4(mix(tint.rgb, vec3(1.0), m), 1.0);
}
"#
    )
}
