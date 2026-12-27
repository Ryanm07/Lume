//! Desenha as telas com Direct3D 11, que já vem no Windows. Gasta uma fração da memória do OpenGL.
use egui::{
    ClippedPrimitive, TextureFilter, TextureId, TextureOptions, TextureWrapMode, TexturesDelta,
    epaint::{ImageData, ImageDelta, Primitive, Vertex},
};
use std::collections::HashMap;
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{
            Direct3D::*,
            Direct3D11::*,
            Dxgi::{Common::*, *},
        },
    },
    core::*,
};

struct Texture {
    image: ID3D11Texture2D,
    view: ID3D11ShaderResourceView,
    sampler: ID3D11SamplerState,
}
mod world;
pub struct Gpu {
    world: Option<world::Pipeline>,
    vertex: ID3D11VertexShader,
    pixel: ID3D11PixelShader,
    layout: ID3D11InputLayout,
    device: ID3D11Device,
    ctx: ID3D11DeviceContext,
    chain: IDXGISwapChain1,
    target: Option<ID3D11RenderTargetView>,
    size: (u32, u32),
    screen: ID3D11Buffer,
    vertices: (Option<ID3D11Buffer>, usize),
    indices: (Option<ID3D11Buffer>, usize),
    textures: HashMap<TextureId, Texture>,
}
impl Drop for Gpu {
    fn drop(&mut self) {
        // Sem isto o Direct3D solta a janela só mais tarde.
        self.target = None;
        unsafe {
            self.ctx.ClearState();
            self.ctx.Flush()
        }
    }
}
/// Preenche uma saída do Direct3D.
fn out<T>(f: impl FnOnce(Option<*mut Option<T>>) -> Result<()>) -> Result<T> {
    let mut x = None;
    f(Some(&mut x))?;
    x.ok_or_else(|| Error::from(E_FAIL))
}

impl Gpu {
    pub fn new(hwnd: isize, size: (u32, u32)) -> Result<Self> {
        // Sem placa de vídeo utilizável, o próprio Windows desenha pelo processador.
        Self::with(D3D_DRIVER_TYPE_HARDWARE, hwnd, size).or_else(|_| Self::with(D3D_DRIVER_TYPE_WARP, hwnd, size))
    }
    fn with(kind: D3D_DRIVER_TYPE, hwnd: isize, size: (u32, u32)) -> Result<Self> {
        let size = (size.0.max(1), size.1.max(1));
        unsafe {
            let (mut device, mut ctx) = (None, None);
            D3D11CreateDevice(None, kind, HMODULE::default(), D3D11_CREATE_DEVICE_SINGLETHREADED | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut ctx))?;
            let (device, ctx) = (device.ok_or(Error::from(E_FAIL))?, ctx.ok_or(Error::from(E_FAIL))?);
            let dxgi: IDXGIDevice1 = device.cast()?;
            dxgi.SetMaximumFrameLatency(1)?;
            let adapter = dxgi.GetAdapter()?;
            if let Ok(d) = adapter.GetDesc() {
                let name = String::from_utf16_lossy(&d.Description);
                *crate::mood::CARD.lock().unwrap() = Some(crate::mood::Card { name: name.trim_end_matches('\0').trim().into(), memory: d.DedicatedVideoMemory as u64, soft: kind == D3D_DRIVER_TYPE_WARP })
            }
            let factory: IDXGIFactory2 = adapter.GetParent()?;
            let hwnd = HWND(hwnd as _);
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: size.0,
                Height: size.1,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_NONE,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                ..Default::default()
            };
            let chain = factory.CreateSwapChainForHwnd(&device, hwnd, &desc, None, None)?;
            factory.MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER | DXGI_MWA_NO_WINDOW_CHANGES)?;

            let (vs, ps) = (include_bytes!(concat!(env!("OUT_DIR"), "/vs.bin")), include_bytes!(concat!(env!("OUT_DIR"), "/ps.bin")));
            let vertex = out(|o| device.CreateVertexShader(vs, None, o))?;
            let pixel = out(|o| device.CreatePixelShader(ps, None, o))?;
            let part = |name, format, at| D3D11_INPUT_ELEMENT_DESC { SemanticName: name, SemanticIndex: 0, Format: format, InputSlot: 0, AlignedByteOffset: at, InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA, InstanceDataStepRate: 0 };
            let parts = [part(s!("POSITION"), DXGI_FORMAT_R32G32_FLOAT, 0), part(s!("TEXCOORD"), DXGI_FORMAT_R32G32_FLOAT, 8), part(s!("COLOR"), DXGI_FORMAT_R8G8B8A8_UNORM, 16)];
            let layout = out(|o| device.CreateInputLayout(&parts, vs, o))?;
            let screen = out(|o| device.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: 16, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() }, None, o))?;
            let mut blend = D3D11_BLEND_DESC::default();
            blend.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_ONE,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_INV_DEST_ALPHA,
                DestBlendAlpha: D3D11_BLEND_ONE,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            let blend = out(|o| device.CreateBlendState(&blend, o))?;
            let raster = out(|o| device.CreateRasterizerState(&D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, ScissorEnable: true.into(), DepthClipEnable: true.into(), ..Default::default() }, o))?;
            // Nada disto muda entre um quadro e outro.
            ctx.IASetInputLayout(&layout);
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            ctx.VSSetShader(&vertex, None);
            ctx.PSSetShader(&pixel, None);
            ctx.VSSetConstantBuffers(0, Some(&[Some(screen.clone())]));
            ctx.OMSetBlendState(&blend, None, u32::MAX);
            ctx.RSSetState(&raster);
            Ok(Self { world: None, vertex, pixel, layout, device, ctx, chain, target: None, size, screen, vertices: (None, 0), indices: (None, 0), textures: HashMap::new() })
        }
    }
    /// Desenha e mostra um quadro. Um erro aqui quer dizer que a placa foi reiniciada: é preciso criar outra `Gpu`.
    pub fn paint(&mut self, size: (u32, u32), scale: f32, meshes: &[ClippedPrimitive], delta: &TexturesDelta, photo: bool) -> Result<Option<egui::ColorImage>> {
        for (id, all) in &delta.set {
            for d in all {
                self.upload(*id, d)?
            }
        }
        let size = (size.0.max(1), size.1.max(1));
        if size != self.size {
            self.target = None;
            unsafe {
                self.ctx.OMSetRenderTargets(None, None);
                self.chain.ResizeBuffers(0, size.0, size.1, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?
            }
            self.size = size
        }
        self.draw(scale, meshes)?;
        let photo = if photo { Some(self.photo()?) } else { None };
        for id in &delta.free {
            self.textures.remove(id);
        }
        unsafe { self.chain.Present(1, DXGI_PRESENT(0)).ok()? }
        Ok(photo)
    }
    fn draw(&mut self, scale: f32, meshes: &[ClippedPrimitive]) -> Result<()> {
        let list = || {
            meshes.iter().filter_map(|c| match &c.primitive {
                Primitive::Mesh(m) if !m.is_empty() => Some((c.clip_rect, m)),
                _ => None,
            })
        };
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        unsafe {
            if self.target.is_none() {
                let back: ID3D11Texture2D = self.chain.GetBuffer(0)?;
                self.target = Some(out(|o| self.device.CreateRenderTargetView(&back, None, o))?)
            }
            let (nv, ni) = list().fold((0, 0), |a, (_, m)| (a.0 + m.vertices.len(), a.1 + m.indices.len()));
            fill(&self.device, &self.ctx, &mut self.vertices, D3D11_BIND_VERTEX_BUFFER, nv, list().map(|x| &x.1.vertices[..]))?;
            fill(&self.device, &self.ctx, &mut self.indices, D3D11_BIND_INDEX_BUFFER, ni, list().map(|x| &x.1.indices[..]))?;
            let points = [w / scale, h / scale, 0., 0.];
            self.ctx.UpdateSubresource(&self.screen, 0, None, points.as_ptr().cast(), 0, 0);
            self.ctx.OMSetRenderTargets(Some(std::slice::from_ref(&self.target)), None);
            self.ctx.ClearRenderTargetView(self.target.as_ref().unwrap(), &[0.03, 0.03, 0.03, 1.]);
            self.ctx.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: w, Height: h, MaxDepth: 1., ..Default::default() }]));
            self.ctx.IASetVertexBuffers(0, 1, Some(&self.vertices.0), Some(&(size_of::<Vertex>() as u32)), Some(&0));
            self.ctx.IASetIndexBuffer(self.indices.0.as_ref(), DXGI_FORMAT_R32_UINT, 0);
            let (mut v, mut i, mut last) = (0, 0, None);
            let mut used = false;
            for part in meshes {
                let clip = part.clip_rect;
                let m = match &part.primitive {
                    Primitive::Callback(cb) => {
                        if let Some(frame) = cb.callback.downcast_ref::<crate::planet::Frame>() {
                            if self.world.is_none() {
                                self.world = Some(world::Pipeline::new(&self.device)?);
                            }
                            let rect = cb.rect * scale;
                            self.world.as_mut().unwrap().draw(&self.device, &self.ctx, &self.target, rect, clip * scale, *frame)?;
                            used = true;
                            self.ctx.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: w, Height: h, MaxDepth: 1., ..Default::default() }]));
                            self.ctx.IASetInputLayout(&self.layout);
                            self.ctx.IASetIndexBuffer(self.indices.0.as_ref(), DXGI_FORMAT_R32_UINT, 0);
                            self.ctx.VSSetShader(&self.vertex, None);
                            self.ctx.PSSetShader(&self.pixel, None);
                            self.ctx.VSSetConstantBuffers(0, Some(&[Some(self.screen.clone())]));
                            last = None;
                        }
                        continue;
                    }
                    Primitive::Mesh(m) if !m.is_empty() => m,
                    _ => continue,
                };
                let edge = |x: f32, max: f32| (x * scale).round().clamp(0., max) as i32;
                let cut = RECT { left: edge(clip.min.x, w), top: edge(clip.min.y, h), right: edge(clip.max.x, w), bottom: edge(clip.max.y, h) };
                if cut.right > cut.left
                    && cut.bottom > cut.top
                    && let Some(t) = self.textures.get(&m.texture_id)
                {
                    if last != Some(m.texture_id) {
                        self.ctx.PSSetShaderResources(0, Some(&[Some(t.view.clone())]));
                        self.ctx.PSSetSamplers(0, Some(&[Some(t.sampler.clone())]));
                        last = Some(m.texture_id)
                    }
                    self.ctx.RSSetScissorRects(Some(&[cut]));
                    self.ctx.DrawIndexed(m.indices.len() as u32, i, v)
                }
                v += m.vertices.len() as i32;
                i += m.indices.len() as u32
            }
            if !used {
                self.world = None;
            }
        }
        Ok(())
    }
    fn upload(&mut self, id: TextureId, d: &ImageDelta) -> Result<()> {
        let ImageData::Color(im) = &d.image;
        let [w, h] = im.size.map(|x| x as u32);
        if w == 0 || h == 0 {
            return Ok(());
        }
        let data = im.pixels.as_ptr().cast();
        unsafe {
            if let Some([x, y]) = d.pos.map(|p| p.map(|x| x as u32)) {
                if let Some(t) = self.textures.get(&id) {
                    self.ctx.UpdateSubresource(&t.image, 0, Some(&D3D11_BOX { left: x, top: y, front: 0, right: x + w, bottom: y + h, back: 1 }), data, w * 4, 0)
                }
                return Ok(());
            }
            let desc = D3D11_TEXTURE2D_DESC {
                Width: w,
                Height: h,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                ..Default::default()
            };
            let first = D3D11_SUBRESOURCE_DATA { pSysMem: data, SysMemPitch: w * 4, SysMemSlicePitch: 0 };
            let image = out(|o| self.device.CreateTexture2D(&desc, Some(&first), o))?;
            let view = out(|o| self.device.CreateShaderResourceView(&image, None, o))?;
            let sampler = self.sampler(d.options)?;
            self.textures.insert(id, Texture { image, view, sampler });
        }
        Ok(())
    }
    fn sampler(&self, o: TextureOptions) -> Result<ID3D11SamplerState> {
        let filter = match (o.minification, o.magnification) {
            (TextureFilter::Linear, TextureFilter::Linear) => D3D11_FILTER_MIN_MAG_MIP_LINEAR,
            (TextureFilter::Linear, _) => D3D11_FILTER_MIN_LINEAR_MAG_MIP_POINT,
            (_, TextureFilter::Linear) => D3D11_FILTER_MIN_POINT_MAG_LINEAR_MIP_POINT,
            _ => D3D11_FILTER_MIN_MAG_MIP_POINT,
        };
        let edge = match o.wrap_mode {
            TextureWrapMode::ClampToEdge => D3D11_TEXTURE_ADDRESS_CLAMP,
            TextureWrapMode::Repeat => D3D11_TEXTURE_ADDRESS_WRAP,
            TextureWrapMode::MirroredRepeat => D3D11_TEXTURE_ADDRESS_MIRROR,
        };
        out(|x| unsafe { self.device.CreateSamplerState(&D3D11_SAMPLER_DESC { Filter: filter, AddressU: edge, AddressV: edge, AddressW: edge, MaxAnisotropy: 1, ComparisonFunc: D3D11_COMPARISON_NEVER, MaxLOD: f32::MAX, ..Default::default() }, x) })
    }
    /// Copia o quadro desenhado, para os testes de tela.
    fn photo(&self) -> Result<egui::ColorImage> {
        unsafe {
            let back: ID3D11Texture2D = self.chain.GetBuffer(0)?;
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            back.GetDesc(&mut desc);
            (desc.Usage, desc.BindFlags, desc.CPUAccessFlags, desc.MiscFlags) = (D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32, 0);
            let copy = out(|o| self.device.CreateTexture2D(&desc, None, o))?;
            self.ctx.CopyResource(&copy, &back);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(&copy, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            let (w, h) = (desc.Width as usize, desc.Height as usize);
            let rows = std::slice::from_raw_parts(m.pData.cast::<u8>(), m.RowPitch as usize * (h - 1) + w * 4);
            let b: Vec<u8> = rows.chunks(m.RowPitch as usize).flat_map(|r| &r[..w * 4]).copied().collect();
            self.ctx.Unmap(&copy, 0);
            Ok(egui::ColorImage::from_rgba_premultiplied([w, h], &b))
        }
    }
}
/// Junta os pedaços em um só bloco da placa, que cresce quando precisa.
unsafe fn fill<'a, T: Copy + 'a>(device: &ID3D11Device, ctx: &ID3D11DeviceContext, to: &mut (Option<ID3D11Buffer>, usize), kind: D3D11_BIND_FLAG, n: usize, parts: impl Iterator<Item = &'a [T]>) -> Result<()> {
    if n == 0 {
        return Ok(());
    }
    unsafe {
        if to.0.is_none() || to.1 < n {
            let room = n.next_power_of_two().max(1024);
            let desc = D3D11_BUFFER_DESC { ByteWidth: (room * size_of::<T>()) as u32, Usage: D3D11_USAGE_DYNAMIC, BindFlags: kind.0 as u32, CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32, ..Default::default() };
            *to = (Some(out(|o| device.CreateBuffer(&desc, None, o))?), room)
        }
        let b = to.0.as_ref().unwrap();
        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
        ctx.Map(b, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut m))?;
        let mut p = m.pData.cast::<T>();
        for part in parts {
            p.copy_from_nonoverlapping(part.as_ptr(), part.len());
            p = p.add(part.len())
        }
        ctx.Unmap(b, 0)
    }
    Ok(())
}
