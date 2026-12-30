// Takes single bright rows out of DLSS's picture that are not in the one it was made of. Where road slides from the sun into the shadow of a car,
// its models J and K leave a row of the sunny road at the edges of the blocks they work in: thin bright lines that jump about in the shadow. They
// take no notice of the mask for it, and correcting how the road moved there takes away only a part of them.
// And puts falling rain back, which DLSS takes for noise: where the engine has marked a drop, the picture of now counts.
//
//   dxc -T cs_6_0 -E main -Fo rows.dxil rows.hlsl
cbuffer Constants : register(b0)
{
    uint out_width;
    uint out_height;
    uint width;
    uint height;
    float scale_x;
    float scale_y;
    uint flags;
};
static const uint RAIN = 1u;

Texture2D<float4> color : register(t0);
Texture2D<float2> vectors : register(t1);
/// Where the engine drew falling drops and their splashes.
Texture2D<float> drops : register(t2);
SamplerState even : register(s0);
RWTexture2D<float4> made : register(u0);

float light(float3 c)
{
    return dot(c, float3(0.2126, 0.7152, 0.0722));
}

[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    if (id.x < out_width && id.y < out_height && (flags & RAIN) != 0u)
    {
        uint2 whole;
        color.GetDimensions(whole.x, whole.y);
        float2 place = (float2(id.xy) + 0.5) * float2(width, height) / float2(out_width, out_height);
        place = min(place, float2(width, height) - 0.5) / float2(whole);
        drops.GetDimensions(whole.x, whole.y);
        float2 marked = min((float2(id.xy) + 0.5) * float2(width, height) / float2(out_width, out_height), float2(width, height) - 0.5) / float2(whole);
        float m = drops.SampleLevel(even, marked, 0);
        if (m > 0.004)
        {
            float4 was = made[id.xy];
            float3 now = color.SampleLevel(even, place, 0).rgb;
            float3 mixed = lerp(was.rgb, now, saturate(6.0 * m));
            if (all(isfinite(mixed)))
                made[id.xy] = float4(mixed, was.a);
            return;
        }
    }
    // (Two rows at the top and the bottom have no neighbours to go by.)
    if (id.x >= out_width || id.y < 2 || id.y + 2 >= out_height)
        return;
    float4 here = made[id.xy];
    float3 above = made[id.xy - uint2(0, 2)].rgb, below = made[id.xy + uint2(0, 2)].rgb;
    float l = light(here.rgb);
    // Written so that a number that is none leaves the texel as it is.
    if (!(l > 1.4 * max(light(above), light(below)) + 1e-4))
        return;
    int2 last = int2(width, height) - 1;
    int2 at = clamp(int2((float2(id.xy) + 0.5) * float2(width, height) / float2(out_width, out_height)), int2(0, 0), last);
    float2 moved = vectors.Load(int3(at, 0)) * float2(scale_x, scale_y);
    // What stands still is left to the model: a thin bright thing there may be missed by the picture of now.
    if (!(dot(moved, moved) > 1.0))
        return;
    float most = 0.0;
    for (int y = -2; y <= 2; y++)
        for (int x = -2; x <= 2; x++)
            most = max(most, light(color.Load(int3(clamp(at + int2(x, y), int2(0, 0), last), 0)).rgb));
    if (l > 1.4 * most + 1e-4)
        made[id.xy] = float4(0.5 * (above + below), here.a);
}
