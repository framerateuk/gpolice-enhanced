// What the game's Direct3D 3 card did: colour = texture and the corners' colour, holes, haze from the corners.
cbuffer Draw : register(b0) {
    uint4 mode;    // textured, its blending, filter (0 near, 1 smooth, 2 whole dots), smooth cut-outs (1: the alpha, 2: the colour)
    uint4 more;    // has holes, haze, added colour, square pixels (ps_copy)
    float4 size;   // of the texture; z: gamma (ps_copy)
    float4 fog;
};
Texture2D tex : register(t0);
SamplerState wrap_at : register(s0);
SamplerState clamp_at : register(s1);
SamplerState near_at : register(s2);

struct V { float4 pos : POSITION; float4 colour : COLOR; float4 more : MORE; float2 uv : TEXCOORD; nointerpolation float4 part : PART; };
struct P { float4 pos : SV_Position; float4 colour : COLOR; float4 more : MORE; float2 uv : TEXCOORD; nointerpolation float4 part : PART; };

P vs_main(V v) { P p; p.pos = v.pos; p.colour = v.colour; p.more = v.more; p.uv = v.uv; p.part = v.part; return p; }

float4 ps_main(P p) : SV_Target {
    float4 c = saturate(p.colour);
    float cover = 1;
    if (mode.x) {
        float4 t;
        if (mode.z == 2) {
            // whole dots, with an edge one screen pixel wide
            float2 at = p.uv * size.xy, d = max(fwidth(at), 1e-4), e = floor(at - 0.5) + 0.5;
            // (a flat piece ends with its own last dot: what is beside it in the texture is not to be seen)
            t = tex.SampleLevel(wrap_at, clamp(e + saturate((at - e - 0.5) / d + 0.5), p.part.xy, p.part.zw) / size.xy, 0);
        } else t = mode.z ? tex.SampleGrad(wrap_at, clamp(p.uv * size.xy, p.part.xy, p.part.zw) / size.xy, ddx(p.uv), ddy(p.uv)) : tex.SampleLevel(near_at, p.uv, 0);
        // (the smaller sizes and the smooth filter have the colours multiplied by their cover)
        if (more.x) {
            float w = max(fwidth(t.a), 0.02);
            if (t.a > 0) t.rgb /= t.a;
            cover = saturate((t.a - 0.5) / w + 0.5);
            if (cover <= 0) discard;
            t.a = 1;
        }
        switch (mode.y) {
            case 1: case 7: c = t; break;                                          // as it is
            case 3: c.rgb = lerp(c.rgb, t.rgb, t.a); break;
            case 4: c *= t; break;
            case 8: c.rgb += t.rgb; break;
            default: c = float4(c.rgb * t.rgb, more.x ? c.a : t.a * c.a); break;
        }
    }
    if (more.z) c.rgb += p.more.rgb;
    if (more.y) c.rgb = lerp(fog.rgb, c.rgb, saturate(p.more.a));
    if (mode.w == 2) c.rgb *= cover; else c.a *= cover;
    return saturate(c);
}

// A finished buffer onto the screen.
float4 ps_copy(P p) : SV_Target {
    float3 c = more.w ? tex.SampleLevel(near_at, p.uv, 0).rgb : tex.SampleLevel(clamp_at, p.uv, 0).rgb;
    return float4(pow(c, 1 / size.z), 1);
}

// Our own pictures (the menu) over it.
float4 ps_over(P p) : SV_Target { return tex.SampleLevel(near_at, p.uv, 0); }
