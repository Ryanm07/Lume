// Desenho das telas. As cores são multiplicadas como estão gravadas, igual ao resto da interface.
cbuffer Screen : register(b0) { float2 size; float2 unused; };
struct In { float2 pos : POSITION; float2 uv : TEXCOORD0; float4 color : COLOR0; };
struct Mid { float4 pos : SV_POSITION; float2 uv : TEXCOORD0; float4 color : COLOR0; };
Texture2D image : register(t0);
SamplerState filter : register(s0);

Mid vs(In v) {
    Mid o;
    o.pos = float4(2 * v.pos.x / size.x - 1, 1 - 2 * v.pos.y / size.y, 0, 1);
    o.uv = v.uv;
    o.color = v.color;
    return o;
}
float4 ps(Mid p) : SV_TARGET {
    float4 c = p.color * image.Sample(filter, p.uv);
    // Um ruído mínimo evita faixas nos degradês.
    float n = frac(52.9829189 * frac(0.06711056 * p.pos.x + 0.00583715 * p.pos.y));
    c.rgb += (n - 0.5) * 0.95 / 255;
    return c;
}
