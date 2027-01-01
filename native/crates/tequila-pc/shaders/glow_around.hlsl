// How bright it is around each point of the glow's first picture: the mean of the eight by eight texels there (src/render/steady_glow.rs).
//
//   dxc -T cs_6_0 -E main -Fo glow_around.dxil glow_around.hlsl
cbuffer Constants : register(b0) {
    uint2 size;
    float2 one_over;
};
Texture2D<float3> glow : register(t0);
SamplerState even : register(s0);
RWTexture2D<float> around : register(u0);

[numthreads(8, 8, 1)]
void main(uint2 p : SV_DispatchThreadID) {
    if (any(p >= size)) return;
    float3 sum = 0.0;
    [unroll] for (int y = -3; y <= 3; y += 2)
        [unroll] for (int x = -3; x <= 3; x += 2)
            sum += glow.SampleLevel(even, (float2(p) + 0.5 + float2(x, y)) * one_over, 0);
    // (Something that is no number, or beyond the glow's: nought, which the next program leaves alone.)
    const float bright = dot(sum, float3(0.2125, 0.7154, 0.0721) / 16.0);
    around[p] = bright > 0.0 && bright < 65000.0 ? bright : 0.0;
}
