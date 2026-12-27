struct Output {
    @builtin(position) pos: vec4f,
    @location(0) @interpolate(flat) rect: vec4f,
    @location(1) @interpolate(flat) color: vec4f,
    @location(2) @interpolate(flat) uv: vec2f,
    @location(3) @interpolate(flat) radius: f32,
    @location(4) @interpolate(flat) page: u32,
}

// Scene size in pixels. Uniform blocks are padded to 16 bytes.
@group(0) @binding(0) var<uniform> size: vec4f;
@group(0) @binding(1) var page0: texture_2d<f32>;
@group(0) @binding(2) var page1: texture_2d<f32>;
@group(0) @binding(3) var page2: texture_2d<f32>;
@group(0) @binding(4) var page3: texture_2d<f32>;

fn texel(page: u32, p: vec2i) -> vec4f {
    switch page {
        case 0u: { return textureLoad(page0,p,0); }
        case 1u: { return textureLoad(page1,p,0); }
        case 2u: { return textureLoad(page2,p,0); }
        default: { return textureLoad(page3,p,0); }
    }
}

@vertex
fn vertex(@builtin(vertex_index) i: u32, @location(0) rect: vec4f,
          @location(1) clip: vec4f, @location(2) uv: vec2f,
          @location(3) color: vec4f, @location(4) radius: f32,
          @location(5) page: u32) -> Output {
    let corners = array<vec2f,6>(vec2f(0,0), vec2f(1,0), vec2f(0,1),
                                vec2f(0,1), vec2f(1,0), vec2f(1,1));
    let p = clip.xy + clip.zw * corners[i];
    let ndc = p / size.xy * vec2f(2,-2) + vec2f(-1,1);
    return Output(vec4f(ndc,0,1),rect,color,uv,radius,page);
}

@fragment
fn fragment(in: Output) -> @location(0) vec4f {
    let p = in.pos.xy - in.rect.xy;
    if in.page > 0u {
        return texel(in.page - 1u,vec2i(p + in.uv));
    }
    let half_size = 0.5 * in.rect.zw;
    let delta = max(abs(p - half_size) - half_size + in.radius, vec2f(0));
    let coverage = select(clamp(in.radius+0.5-length(delta),0.0,1.0),1.0,all(delta == vec2f(0)));
    return vec4f(in.color.rgb,in.color.a * coverage);
}
