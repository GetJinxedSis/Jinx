// Dual-Kawase 2-pass backdrop blur for Jinx Carbon frosted-glass overlay panels.
// Compiled offline via DXC to glass_vs.dxil, glass_down.dxil, and glass_up.dxil.

cbuffer BlurParams : register(b0) {
    float2 rcp_src;
    float offset;
    float _pad;
};

Texture2D<float4> src_tex : register(t0);
SamplerState linear_clamp : register(s0);

struct VsOut {
    float4 pos : SV_Position;
    float2 uv  : TEXCOORD0;
};

VsOut vs_main(uint vid : SV_VertexID) {
    VsOut o;
    float2 p = float2((vid << 1) & 2, vid & 2);
    o.pos = float4(p * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
    o.uv = p;
    return o;
}

float4 ps_down(VsOut i) : SV_Target {
    float2 hp = rcp_src * offset;
    float4 sum = src_tex.Sample(linear_clamp, i.uv) * 4.0;
    sum += src_tex.Sample(linear_clamp, i.uv - hp);
    sum += src_tex.Sample(linear_clamp, i.uv + hp);
    sum += src_tex.Sample(linear_clamp, i.uv + float2(hp.x, -hp.y));
    sum += src_tex.Sample(linear_clamp, i.uv - float2(hp.x, -hp.y));
    return sum * (1.0 / 8.0);
}

float4 ps_up(VsOut i) : SV_Target {
    float2 hp = rcp_src * offset;
    float4 sum = 0.0;
    sum += src_tex.Sample(linear_clamp, i.uv + float2(-hp.x * 2.0, 0.0));
    sum += src_tex.Sample(linear_clamp, i.uv + float2(-hp.x, hp.y)) * 2.0;
    sum += src_tex.Sample(linear_clamp, i.uv + float2(0.0, hp.y * 2.0));
    sum += src_tex.Sample(linear_clamp, i.uv + float2(hp.x, hp.y)) * 2.0;
    sum += src_tex.Sample(linear_clamp, i.uv + float2(hp.x * 2.0, 0.0));
    sum += src_tex.Sample(linear_clamp, i.uv + float2(hp.x, -hp.y)) * 2.0;
    sum += src_tex.Sample(linear_clamp, i.uv + float2(0.0, -hp.y * 2.0));
    sum += src_tex.Sample(linear_clamp, i.uv + float2(-hp.x, -hp.y)) * 2.0;
    return sum * (1.0 / 12.0);
}
