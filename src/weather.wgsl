// What falls, drifts or rises over home. params: time, kind, how much it is enlarged, -, then the colour.
fn chance(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(0.1031, 0.1130));
    q += dot(q, q.yx + 33.33);
    return fract((q.x + q.y) * q.x * 7.13);
}
@fragment
fn fs_main(in: RuneShaderIn) -> @location(0) vec4<f32> {
    let t = rune_param(0u);
    let kind = u32(rune_param(1u) + 0.5);
    let at = in.uv * u_rune.size * rune_param(2u);
    var a = 0.0;
    for (var i = 0; i < 3; i++) {
        let n = f32(i);
        // Nearer layers are larger, quicker and clearer.
        let near = 0.55 + n * 0.3;
        var cell = vec2<f32>(90.0, 90.0);
        var go = vec2<f32>(6.0, 24.0);
        switch kind {
            case 0u: { cell = vec2<f32>(26.0, 120.0); go = vec2<f32>(-70.0, 520.0); }
            case 1u: { cell = vec2<f32>(52.0, 52.0); go = vec2<f32>(9.0, 26.0); }
            case 2u: { cell = vec2<f32>(110.0, 84.0); go = vec2<f32>(16.0, 24.0); }
            case 3u: { cell = vec2<f32>(150.0, 92.0); go = vec2<f32>(38.0, 20.0); }
            case 4u: { cell = vec2<f32>(84.0, 76.0); go = vec2<f32>(7.0, -20.0); }
            case 5u: { cell = vec2<f32>(62.0, 58.0); go = vec2<f32>(5.0, -7.0); }
            default: { cell = vec2<f32>(170.0, 26.0); go = vec2<f32>(150.0, 5.0); }
        }
        cell *= near;
        let q = at - go * near * t + vec2<f32>(n * 37.0, n * 71.0);
        let id = floor(q / cell);
        let r = chance(id + n * 19.0);
        let r2 = chance(id.yx + n * 47.0 + 5.0);
        let sway = vec2<f32>(sin(t * (0.6 + r) + r2 * 6.28), cos(t * (0.4 + r2) + r * 6.28)) * cell * 0.08;
        var v = q - (id + 0.25 + 0.5 * vec2<f32>(r, r2)) * cell;
        var one = 0.0;
        if (kind == 0u) {
            // A streak that leans the way it falls.
            v.x += v.y * 0.135;
            one = smoothstep(1.5, 0.0, abs(v.x)) * smoothstep(13.0 * near, 0.0, abs(v.y)) * 0.3;
        } else if (kind == 6u) {
            one = smoothstep(0.8, 0.1, abs(v.y)) * smoothstep(20.0 * near, 0.0, abs(v.x)) * 0.4;
        } else if (kind == 2u || kind == 3u) {
            // A petal or a leaf, turning as it goes.
            v -= sway;
            let turn = t * (0.5 + r) + r2 * 6.28;
            let c = cos(turn);
            let s = sin(turn);
            v = vec2<f32>(v.x * c + v.y * s, v.y * c - v.x * s);
            let flat = 0.35 + 0.65 * abs(sin(t * (0.7 + r2) + r * 6.28));
            let long = 4.2 * near;
            let d = length(vec2<f32>(v.x / long, v.y / (long * 0.55 * flat)));
            one = smoothstep(1.15, 0.8, d) * 0.85;
        } else {
            v -= sway;
            let size = select(1.9, 1.35, kind == 4u) * near * (0.7 + r * 0.7);
            let d = length(v);
            one = smoothstep(size + 0.7, size - 0.5, d) * 0.85;
            if (kind == 4u) {
                // An ember glows and gutters.
                one = (one + 0.28 * exp(-d * d / 16.0)) * (0.45 + 0.55 * sin(t * (2.0 + r * 3.0) + r2 * 6.28));
            }
        }
        // Not every cell holds something.
        a += max(one, 0.0) * step(0.35, chance(id + 11.0 + n)) * near;
    }
    if (kind == 7u) {
        // Marks of dots in columns, each falling at its own pace. The lowest is brightest, and they
        // keep changing.
        let grid = vec2<f32>(11.0, 14.0);
        let place = floor(at / grid);
        let r = chance(vec2<f32>(place.x, 3.0));
        let long = 190.0 + 170.0 * r;
        let fall = (place.y * grid.y - t * (46.0 + 70.0 * chance(vec2<f32>(place.x, 8.0)))) / long + r * 5.0;
        let dot = floor((at - place * grid) / 1.25);
        let mark = floor(t * 1.2 + chance(place) * 9.0) + place.y * 7.0 + place.x * 13.0;
        let inside = step(dot.x, 4.5) * step(dot.y, 6.5);
        a = inside * step(0.5, chance(dot * 3.0 + mark)) * pow(fract(fall), 5.0)
            * step(0.6, chance(vec2<f32>(place.x, floor(fall)))) * 0.8;
    }
    a = clamp(a, 0.0, 1.0) * smoothstep(1.0, 0.55, in.uv.y) * smoothstep(0.0, 0.12, in.uv.y);
    let c = rune_linear_to_srgb(vec3<f32>(rune_param(4u), rune_param(5u), rune_param(6u)));
    return rune_from_srgb(vec4<f32>(c, a * select(0.8, 0.5, kind == 1u || kind == 5u)));
}
