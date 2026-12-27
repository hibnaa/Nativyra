// Every shape is one quad. The software renderer in paint.rs defines the same
// formulas and is compared with this file pixel by pixel.
struct Output {
    @builtin(position) pos: vec4f,
    @location(0) @interpolate(flat) rect: vec4f,
    // By shape: width or blur, 1 for vertical, or atlas offset and scale.
    @location(1) @interpolate(flat) numbers: vec4f,
    // By shape: second color, or first and last texel as x | y << 16.
    @location(2) @interpolate(flat) words: vec2u,
    @location(3) @interpolate(flat) color: vec4f,
    @location(4) @interpolate(flat) radius: f32,
    // Shape in the low byte, texture above it.
    @location(5) @interpolate(flat) shape: u32,
}

// Scene size in pixels. Uniform blocks are padded to 16 bytes.
@group(0) @binding(0) var<uniform> size: vec4f;
// Four pages of coverage followed by four of colors.
@group(0) @binding(1) var page0: texture_2d<f32>;
@group(0) @binding(2) var page1: texture_2d<f32>;
@group(0) @binding(3) var page2: texture_2d<f32>;
@group(0) @binding(4) var page3: texture_2d<f32>;
@group(0) @binding(5) var page4: texture_2d<f32>;
@group(0) @binding(6) var page5: texture_2d<f32>;
@group(0) @binding(7) var page6: texture_2d<f32>;
@group(0) @binding(8) var page7: texture_2d<f32>;

fn texel(page: u32, p: vec2i) -> vec4f {
    switch page {
        case 0u: { return textureLoad(page0,p,0); }
        case 1u: { return textureLoad(page1,p,0); }
        case 2u: { return textureLoad(page2,p,0); }
        case 3u: { return textureLoad(page3,p,0); }
        case 4u: { return textureLoad(page4,p,0); }
        case 5u: { return textureLoad(page5,p,0); }
        case 6u: { return textureLoad(page6,p,0); }
        default: { return textureLoad(page7,p,0); }
    }
}
fn coverage(p: vec2f, size: vec2f, radius: f32) -> f32 {
    let delta = max(abs(p - 0.5 * size) - 0.5 * size + radius, vec2f(0));
    return select(clamp(radius+0.5-length(delta),0.0,1.0),1.0,all(delta == vec2f(0)));
}
fn strip(d: f32, half_width: f32) -> f32 {
    return max(min(d + 0.5,half_width) - max(d - 0.5,-half_width),0.0);
}
// Bilinear between texel centers at whole numbers, with colors weighted by
// alpha. The texels stay inside the image or its tile.
fn filtered(page: u32, p: vec2f, words: vec2u) -> vec4f {
    let first = vec2i(vec2u(words.x & 0xffffu,words.x >> 16u));
    let last = vec2i(vec2u(words.y & 0xffffu,words.y >> 16u));
    let base = floor(p);
    let f = p - base;
    var sum = vec4f(0);
    for (var i = 0u; i < 4u; i++) {
        let corner = vec2f(f32(i & 1u),f32(i >> 1u));
        let share = mix(vec2f(1) - f,f,corner);
        let t = texel(page,clamp(vec2i(base + corner),first,last));
        let alpha = select(t.a,t.r,page < 4u) * share.x * share.y;
        sum += vec4f(t.rgb * alpha,alpha);
    }
    return vec4f(sum.rgb / max(sum.a,1e-6),sum.a);
}

@vertex
fn vertex(@builtin(vertex_index) i: u32, @location(0) rect: vec4f,
          @location(1) clip: vec4f, @location(2) numbers: vec4f,
          @location(3) words: vec2u, @location(4) color: vec4f,
          @location(5) radius: f32, @location(6) shape: u32) -> Output {
    let corners = array<vec2f,6>(vec2f(0,0), vec2f(1,0), vec2f(0,1),
                                vec2f(0,1), vec2f(1,0), vec2f(1,1));
    let p = clip.xy + clip.zw * corners[i];
    let ndc = p / size.xy * vec2f(2,-2) + vec2f(-1,1);
    return Output(vec4f(ndc,0,1),rect,numbers,words,color,radius,shape);
}

@fragment
fn fragment(in: Output) -> @location(0) vec4f {
    let p = in.pos.xy - in.rect.xy;
    let extent = in.rect.zw;
    let n = in.numbers;
    var color = in.color;
    switch in.shape & 255u {
        case 1u: { // Border
            let inner = coverage(p - n.x,extent - 2.0 * n.x,max(in.radius - n.x,0.0));
            color.a *= coverage(p,extent,in.radius) * (1.0 - inner);
        }
        case 2u: { // Gradient
            let t = select(p.x / extent.x,p.y / extent.y,n.x > 0.0);
            color = mix(color,unpack4x8unorm(in.words.x),clamp(t,0.0,1.0));
            color.a *= coverage(p,extent,in.radius);
        }
        case 3u: { // Shadow
            let q = abs(p - 0.5 * extent) - 0.5 * extent + in.radius;
            let distance = min(max(q.x,q.y),0.0) + length(max(q,vec2f(0))) - in.radius;
            let t = clamp((distance + n.x) / (2.0 * n.x),0.0,1.0);
            color.a *= 1.0 - t * t * (3.0 - 2.0 * t);
        }
        case 4u: { // Line
            let span = length(extent);
            let u = extent / span;
            color.a *= strip(p.x * u.y - p.y * u.x,0.5 * n.x)
                * strip(dot(p,u) - 0.5 * span,0.5 * span);
        }
        case 5u: { // Image at its own size
            let page = in.shape >> 8u;
            let t = texel(page,vec2i(p + n.xy));
            if page < 4u {
                color.a *= t.r;
            } else {
                color = vec4f(t.rgb,color.a * t.a);
            }
        }
        case 6u: { // Scaled image
            let page = in.shape >> 8u;
            let t = filtered(page,p * n.zw - 0.5 + n.xy,in.words);
            if page >= 4u {
                color = vec4f(t.rgb,color.a);
            }
            color.a *= t.a * coverage(p,extent,in.radius);
        }
        default: {
            color.a *= coverage(p,extent,in.radius);
        }
    }
    return color;
}
