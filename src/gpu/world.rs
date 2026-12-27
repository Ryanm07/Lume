//! Passagem isolada na ordem das primitivas egui. Recursos só enquanto visível.
use super::*;
pub(super) struct Pipeline {
    globe: ID3D11VertexShader,
    quad: ID3D11VertexShader,
    surface: ID3D11PixelShader,
    space: ID3D11PixelShader,
    debris: ID3D11PixelShader,
    noise: ID3D11ShaderResourceView,
    sampler: ID3D11SamplerState,
    params: ID3D11Buffer,
    grid: ID3D11Buffer,
    depth: Option<(u32, u32, ID3D11DepthStencilView)>,
}
impl Pipeline {
    pub fn new(d: &ID3D11Device) -> Result<Self> {
        unsafe {
            macro_rules! bin {
                ($id:literal) => {
                    include_bytes!(concat!(env!("OUT_DIR"), "/", $id, ".bin"))
                };
            }
            let mut seed = 381429u32;
            let noise: Vec<u8> = (0..64 * 64 * 64)
                .map(|_| {
                    seed ^= seed << 13;
                    seed ^= seed >> 17;
                    seed ^= seed << 5;
                    seed as u8
                })
                .collect();
            let data = D3D11_SUBRESOURCE_DATA { pSysMem: noise.as_ptr().cast(), SysMemPitch: 64, SysMemSlicePitch: 4096 };
            let volume = out(|o| {
                d.CreateTexture3D(&D3D11_TEXTURE3D_DESC { Width: 64, Height: 64, Depth: 64, MipLevels: 1, Format: DXGI_FORMAT_R8_UNORM, Usage: D3D11_USAGE_IMMUTABLE, BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as _, ..Default::default() }, Some(&data), o)
            })?;
            let sampler = out(|o| {
                d.CreateSamplerState(
                    &D3D11_SAMPLER_DESC {
                        Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                        AddressU: D3D11_TEXTURE_ADDRESS_WRAP,
                        AddressV: D3D11_TEXTURE_ADDRESS_WRAP,
                        AddressW: D3D11_TEXTURE_ADDRESS_WRAP,
                        ComparisonFunc: D3D11_COMPARISON_NEVER,
                        MaxAnisotropy: 1,
                        ..Default::default()
                    },
                    o,
                )
            })?;
            let mut grid = Vec::<u32>::new();
            for n in [96, 192] {
                for y in 0..n {
                    for x in 0..2 * n {
                        let a = y * (2 * n + 1) + x;
                        let b = a + 2 * n + 1;
                        grid.extend([a, b, a + 1, b, a + 1, b + 1])
                    }
                }
            }
            let init = D3D11_SUBRESOURCE_DATA { pSysMem: grid.as_ptr().cast(), ..Default::default() };
            Ok(Self {
                globe: out(|o| d.CreateVertexShader(bin!("globe"), None, o))?,
                quad: out(|o| d.CreateVertexShader(bin!("quad"), None, o))?,
                surface: out(|o| d.CreatePixelShader(bin!("surface"), None, o))?,
                space: out(|o| d.CreatePixelShader(bin!("space"), None, o))?,
                debris: out(|o| d.CreatePixelShader(bin!("debris"), None, o))?,
                noise: out(|o| d.CreateShaderResourceView(&volume, None, o))?,
                sampler,
                params: out(|o| d.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: size_of::<crate::planet::Frame>() as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as _, ..Default::default() }, None, o))?,
                grid: out(|o| d.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: grid.len() as u32 * 4, Usage: D3D11_USAGE_IMMUTABLE, BindFlags: D3D11_BIND_INDEX_BUFFER.0 as _, ..Default::default() }, Some(&init), o))?,
                depth: None,
            })
        }
    }
    pub fn draw(&mut self, d: &ID3D11Device, c: &ID3D11DeviceContext, target: &Option<ID3D11RenderTargetView>, r: egui::Rect, clip: egui::Rect, frame: crate::planet::Frame) -> Result<()> {
        unsafe {
            let mut p = frame.0;
            let (w, h) = (r.width(), r.height());
            if w < 1. || h < 1. {
                return Ok(());
            }
            p[0][0] = w / h;
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            let tex: ID3D11Texture2D = target.as_ref().unwrap().GetResource()?.cast()?;
            tex.GetDesc(&mut desc);
            if self.depth.as_ref().is_none_or(|(x, y, _)| (*x, *y) != (desc.Width, desc.Height)) {
                desc.BindFlags = D3D11_BIND_DEPTH_STENCIL.0 as _;
                desc.Format = DXGI_FORMAT_D16_UNORM;
                desc.MiscFlags = 0;
                let z = out(|o| d.CreateTexture2D(&desc, None, o))?;
                self.depth = Some((desc.Width, desc.Height, out(|o| d.CreateDepthStencilView(&z, None, o))?))
            }
            let z = &self.depth.as_ref().unwrap().2;
            c.ClearDepthStencilView(z, D3D11_CLEAR_DEPTH.0, 1., 0);
            c.UpdateSubresource(&self.params, 0, None, p.as_ptr().cast(), 0, 0);
            c.VSSetConstantBuffers(0, Some(&[Some(self.params.clone())]));
            c.PSSetConstantBuffers(0, Some(&[Some(self.params.clone())]));
            c.VSSetShaderResources(0, Some(&[Some(self.noise.clone())]));
            c.PSSetShaderResources(0, Some(&[Some(self.noise.clone())]));
            c.VSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            c.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            c.IASetInputLayout(None);
            c.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: r.min.x, TopLeftY: r.min.y, Width: w, Height: h, MaxDepth: 1., ..Default::default() }]));
            let q = r.intersect(clip);
            c.RSSetScissorRects(Some(&[RECT { left: q.left() as _, right: q.right() as _, top: q.top() as _, bottom: q.bottom() as _ }]));
            c.VSSetShader(&self.quad, None);
            c.PSSetShader(&self.space, None);
            c.Draw(3, 0);
            if p[1][1] >= 0. {
                c.OMSetRenderTargets(Some(std::slice::from_ref(target)), z);
                c.VSSetShader(&self.globe, None);
                c.PSSetShader(&self.surface, None);
                c.IASetIndexBuffer(&self.grid, DXGI_FORMAT_R32_UINT, 0);
                let count = 96 * 96 * 12;
                if p[1][3] > 0.5 {
                    c.DrawIndexed(count * 4, count, 0)
                } else {
                    c.DrawIndexed(count, 0, 0)
                }
                c.OMSetRenderTargets(Some(std::slice::from_ref(target)), None);
                c.VSSetShader(&self.quad, None);
                c.PSSetShader(&self.debris, None);
                c.Draw(3, 0);
            }
            c.VSSetShaderResources(0, Some(&[None]));
            c.PSSetShaderResources(0, Some(&[None]));
            c.VSSetSamplers(0, Some(&[None]));
            c.PSSetConstantBuffers(0, Some(&[None]));
            Ok(())
        }
    }
}
