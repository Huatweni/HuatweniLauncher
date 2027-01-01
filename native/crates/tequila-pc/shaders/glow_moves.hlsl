// Where what a part of the picture shows was in the picture before, in parts of the picture (src/render/steady_glow.rs).
//
//   dxc -T cs_6_0 -E main -Fo glow_moves.dxil glow_moves.hlsl
cbuffer Constants : register(b0) {
    uint2 area;     // of the vectors, in texels
    float2 scale;   // what makes parts of the picture of them
    uint2 cells;
};
Texture2D<float4> vectors : register(t0);
RWTexture2D<float2> moves : register(u0);

[numthreads(8, 8, 1)]
void main(uint2 p : SV_DispatchThreadID) {
    if (any(p >= cells)) return;
    const float2 v = vectors.Load(int3((2 * p + 1) * area / (2 * cells), 0)).xy * scale;
    // (Not a number, or from outside the picture: from nowhere.)
    moves[p] = all(abs(v) <= 1.0) ? v : float2(2.0, 2.0);
}
