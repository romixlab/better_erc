struct Place {
    // The top left pixel of the canvas on the screen
    origin: vec2<i32>,
    // 1 for a target that turns linear values into sRGB itself
    is_linear: u32,
    unused: u32,
}

@group(0) @binding(0) var<uniform> place: Place;
@group(0) @binding(1) var picture: texture_2d<f32>;

// One triangle over the whole viewport
@vertex
fn corner(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32(i32(i & 1u) * 4 - 1);
    let y = f32(i32(i >> 1u) * 4 - 1);
    return vec4<f32>(x, y, 0.0, 1.0);
}

fn linear(c: vec3<f32>) -> vec3<f32> {
    let low = c / 12.92;
    let high = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(high, low, c <= vec3<f32>(0.04045));
}

@fragment
fn pixel(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    let c = textureLoad(picture, vec2<i32>(at.xy) - place.origin, 0);
    if place.is_linear == 0u || c.a == 0.0 {
        return c;
    }
    return vec4<f32>(linear(c.rgb / c.a) * c.a, c.a);
}
