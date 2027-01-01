// The glow around lights, held still against the small beat in it (src/render/steady_glow.rs has why).
//
//   dxc -T cs_6_0 -E main -Fo glow_steady.dxil glow_steady.hlsl
//
// How bright it is around a point follows a slow mean of itself along the movement of the picture, but never further than `band` of itself away:
// what really changes, comes, goes or moves shows at once, only what trembles less than that is evened out. Each point of the glow is changed by
// what its surroundings are, so that its shape and its colours stay.
cbuffer Constants : register(b0) {
    uint2 size;
    float2 one_over;
    float band;     // the furthest from now's brightness, as a part of it
    float share;    // of now's brightness in the mean
    uint valid;     // there is a picture before
};
Texture2D<float> before : register(t0);
Texture2D<float2> moves : register(t1);
Texture2D<float> around : register(t2);
SamplerState even : register(s0);
RWTexture2D<float3> glow : register(u0);
RWTexture2D<float> after : register(u1);

// To the nearest the glow's short floats can hold. (Left to the card, each is cut off: all of the glow would get darker by half a step.)
float3 whole(float3 v) {
    return asfloat((asuint(v) + uint3(0x10000, 0x10000, 0x20000)) & ~uint3(0x1ffff, 0x1ffff, 0x3ffff));
}

[numthreads(8, 8, 1)]
void main(uint2 p : SV_DispatchThreadID) {
    if (any(p >= size)) return;
    const float bright = around[p];
    float kept = bright;
    const float2 at = (float2(p) + 0.5) * one_over;
    const float2 from = at + moves.SampleLevel(even, at, 0);
    if (valid != 0 && bright > 0.0 && all(from >= 0.0) && all(from <= 1.0)) {
        const float mean = lerp(before.SampleLevel(even, from, 0), bright, share);
        kept = clamp(mean, bright * (1.0 - band), bright * (1.0 + band));
        const float3 now = glow[p];
        if (all(now >= 0.0) && all(now < 50000.0))
            glow[p] = whole(now * (kept / bright));
    }
    after[p] = kept;
}
