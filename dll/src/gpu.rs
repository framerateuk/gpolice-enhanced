//! Direct3D 11 behind the game's Direct3D: two buffers that keep their contents, drawn in the game's order without a depth buffer.

use std::mem::size_of;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::core::{Interface, PCSTR, Result, s};

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Vertex {
    pub pos: [f32; 4],
    pub colour: [f32; 4],
    /// Added colour; its fourth: how much of the picture is left of the haze.
    pub more: [f32; 4],
    pub uv: [f32; 2],
    /// The part of the texture (in its dots) that a flat piece may show: left, top, right, bottom.
    pub part: [f32; 4],
}
pub const ALL: [f32; 4] = [-1e9, -1e9, 1e9, 1e9];

/// `cbuffer Draw` of the shader.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Default)]
pub struct Shade {
    /// textured, its blending (D3DTBLEND), filter (0 near, 1 smooth, 2 whole dots), smooth cut-outs: 1 the alpha, 2 the colour
    pub mode: [u32; 4],
    /// has holes, haze on, added colour on, (1 in `ps_copy`: square pixels)
    pub more: [u32; 4],
    /// of the texture; the card's gamma
    pub size: [f32; 4],
    pub fog: [f32; 4],
}

#[derive(Clone, Copy, PartialEq, Default)]
pub struct Draw {
    pub shade: Shade,
    /// D3DBLEND of the new colour and of what is there; (0, 0): not mixed.
    pub blend: (u8, u8),
    /// From `new_texture`; -1: none.
    pub texture: i32,
}

type Seen = (ID3D11Texture2D, ID3D11ShaderResourceView);
struct Buffer {
    tex: ID3D11Texture2D,
    to: ID3D11RenderTargetView,
}
struct Targets {
    /// Two in turn, and one for the pictures between the game's.
    colour: [Buffer; 3],
    flat: Seen,
}

/// What stays the same while triangles are collected.
struct Batch {
    draw: Draw,
    picture: Option<ID3D11ShaderResourceView>,
}

/// How the picture is shown. `at`: where in the window; `part`: what of the picture; `near`: square pixels.
#[derive(Clone, Copy)]
pub struct Look {
    pub window: (u32, u32),
    pub part: [f32; 4],
    pub at: [f32; 4],
    pub near: bool,
    pub gamma: f32,
}
/// A picture of ours (premultiplied BGRA) and its place in the window.
pub struct Over {
    pub size: (u32, u32),
    pub pixels: Vec<[u8; 4]>,
    pub at: [f32; 4],
}

pub struct Gpu {
    dev: ID3D11Device,
    ctx: ID3D11DeviceContext,
    swap: IDXGISwapChain1,
    window: (u32, u32),
    size: (u32, u32),
    samples: u32,
    targets: Option<Targets>,
    back: usize,
    kept: usize,
    ps: ID3D11PixelShader,
    copy: ID3D11PixelShader,
    vb: ID3D11Buffer,
    cb: ID3D11Buffer,
    no_depth: ID3D11DepthStencilState,
    blends: std::collections::HashMap<(u8, u8), ID3D11BlendState>,
    /// For our own pictures: colours already multiplied by their cover.
    over_blend: ID3D11BlendState,
    over: ID3D11PixelShader,
    textures: Vec<Option<Seen>>,
    /// Pictures the game writes by hand, in turn: none is written again while it is still drawn.
    hands: Vec<((u32, u32), Seen)>,
    hand: usize,
    small: Option<((u32, u32), ID3D11Texture2D, ID3D11RenderTargetView, ID3D11Texture2D)>,
    verts: Vec<Vertex>,
    batch: Option<Batch>,
    /// The next free place in `vb`; what `cb` holds; what is set for the world: buffer, blending.
    at: usize,
    sent: Option<Shade>,
    bound: Option<(usize, (u8, u8))>,
    pub draws: u32,
    pub clock: Clock,
    pub crt: crt::Stage,
    /// The picture for a CRT filter, at the size of its lines.
    for_crt: Option<((u32, u32), ID3D11RenderTargetView, ID3D11ShaderResourceView)>,
    start: std::time::Instant,
    /// Set again after a filter.
    vs: Option<ID3D11VertexShader>,
    samplers: [Option<ID3D11SamplerState>; 3],
    layout: Option<ID3D11InputLayout>,
    raster: Option<ID3D11RasterizerState>,
}

/// How long the pictures take, in milliseconds: the processor's part (until handed over) and the card's; sum, longest, number.
#[derive(Default)]
pub struct Clock {
    from: Option<std::time::Instant>,
    pub cpu: [f32; 3],
    pub card: [f32; 3],
    /// Whole span, first and last moment; asked for in turn, read when ready.
    asks: Vec<[ID3D11Query; 3]>,
    turn: usize,
    open: bool,
}
fn note(to: &mut [f32; 3], ms: f32) {
    *to = [to[0] + ms, to[1].max(ms), to[2] + 1.0];
}
impl Clock {
    unsafe fn begin(&mut self, dev: &ID3D11Device, ctx: &ID3D11DeviceContext) {
        unsafe {
            self.from = Some(std::time::Instant::now());
            if self.asks.is_empty() {
                let ask = |q| {
                    let mut o = None;
                    dev.CreateQuery(&D3D11_QUERY_DESC { Query: q, MiscFlags: 0 }, Some(&mut o)).ok().and(o)
                };
                self.asks = (0..6).filter_map(|_| Some([ask(D3D11_QUERY_TIMESTAMP_DISJOINT)?, ask(D3D11_QUERY_TIMESTAMP)?, ask(D3D11_QUERY_TIMESTAMP)?])).collect();
            }
            if self.asks.len() < 6 {
                return;
            }
            let [span, first, last] = &self.asks[self.turn % 6];
            if self.turn >= 6 {
                let (mut s, mut a, mut b) = (D3D11_QUERY_DATA_TIMESTAMP_DISJOINT::default(), 0u64, 0u64);
                let ready = |q: &ID3D11Query, to: *mut std::ffi::c_void, n: usize| ctx.GetData(q, Some(to), n as u32, D3D11_ASYNC_GETDATA_DONOTFLUSH.0 as u32).is_ok();
                if ready(span, (&raw mut s).cast(), size_of_val(&s)) && ready(first, (&raw mut a).cast(), 8) && ready(last, (&raw mut b).cast(), 8) && !s.Disjoint.as_bool() && s.Frequency > 0 && b > a {
                    note(&mut self.card, (b - a) as f32 * 1000.0 / s.Frequency as f32);
                }
            }
            ctx.Begin(span);
            ctx.End(first);
            self.open = true;
        }
    }
    unsafe fn end(&mut self, ctx: &ID3D11DeviceContext) {
        if let Some(t) = self.from.take() {
            note(&mut self.cpu, t.elapsed().as_secs_f32() * 1000.0);
        }
        if std::mem::take(&mut self.open) {
            let [span, _, last] = &self.asks[self.turn % 6];
            unsafe {
                ctx.End(last);
                ctx.End(span);
            }
            self.turn += 1;
        }
    }
}

const FORMAT: DXGI_FORMAT = DXGI_FORMAT_R8G8B8A8_UNORM;
const MOST: usize = 65536 * 3;

fn compile(entry: PCSTR, model: PCSTR) -> Result<ID3DBlob> {
    let src = include_str!("shader.hlsl");
    let (mut code, mut errors) = (None, None);
    unsafe {
        let r = D3DCompile(src.as_ptr().cast(), src.len(), None, None, None, entry, model, 0, 0, &mut code, Some(&mut errors));
        if let (Err(_), Some(e)) = (&r, &errors) {
            let text = std::slice::from_raw_parts(e.GetBufferPointer() as *const u8, e.GetBufferSize());
            crate::log(&format!("shader: {}", String::from_utf8_lossy(text)));
        }
        r?;
    }
    Ok(code.unwrap())
}
fn bytes(b: &ID3DBlob) -> &[u8] {
    unsafe { std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()) }
}
fn port(x: f32, y: f32, w: f32, h: f32) -> [D3D11_VIEWPORT; 1] {
    [D3D11_VIEWPORT { TopLeftX: x, TopLeftY: y, Width: w, Height: h, MinDepth: 0.0, MaxDepth: 1.0 }]
}

impl Gpu {
    pub fn new(hwnd: HWND, window: (u32, u32), size: (u32, u32), samples: u32, crt: crt::SharedCrt) -> Result<Gpu> {
        unsafe {
            let (mut dev, mut ctx) = (None, None);
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_FLAG(0), Some(&[D3D_FEATURE_LEVEL_11_0]), D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx))?;
            let (dev, ctx) = (dev.unwrap(), ctx.unwrap());
            dev.cast::<IDXGIDevice1>()?.SetMaximumFrameLatency(1)?;
            let factory: IDXGIFactory2 = dev.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: window.0,
                Height: window.1,
                Format: FORMAT,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                ..Default::default()
            };
            let swap = factory.CreateSwapChainForHwnd(&dev, hwnd, &desc, None, None)?;
            factory.MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER | DXGI_MWA_NO_WINDOW_CHANGES)?;

            let vsc = compile(s!("vs_main"), s!("vs_5_0"))?;
            let (mut vs, mut ps, mut copy, mut layout) = (None, None, None, None);
            dev.CreateVertexShader(bytes(&vsc), None, Some(&mut vs))?;
            dev.CreatePixelShader(bytes(&compile(s!("ps_main"), s!("ps_5_0"))?), None, Some(&mut ps))?;
            dev.CreatePixelShader(bytes(&compile(s!("ps_copy"), s!("ps_5_0"))?), None, Some(&mut copy))?;
            let el = |name, format, at| D3D11_INPUT_ELEMENT_DESC { SemanticName: name, Format: format, AlignedByteOffset: at, ..Default::default() };
            dev.CreateInputLayout(
                &[el(s!("POSITION"), DXGI_FORMAT_R32G32B32A32_FLOAT, 0), el(s!("COLOR"), DXGI_FORMAT_R32G32B32A32_FLOAT, 16), el(s!("MORE"), DXGI_FORMAT_R32G32B32A32_FLOAT, 32), el(s!("TEXCOORD"), DXGI_FORMAT_R32G32_FLOAT, 48), el(s!("PART"), DXGI_FORMAT_R32G32B32A32_FLOAT, 56)],
                bytes(&vsc),
                Some(&mut layout),
            )?;
            let mut raster = None;
            dev.CreateRasterizerState(&D3D11_RASTERIZER_DESC { FillMode: D3D11_FILL_SOLID, CullMode: D3D11_CULL_NONE, DepthClipEnable: false.into(), MultisampleEnable: true.into(), ..Default::default() }, Some(&mut raster))?;
            let mut bd = D3D11_BLEND_DESC::default();
            bd.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_ONE,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_ZERO,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: 15,
            };
            let (mut over_blend, mut over) = (None, None);
            dev.CreateBlendState(&bd, Some(&mut over_blend))?;
            dev.CreatePixelShader(bytes(&compile(s!("ps_over"), s!("ps_5_0"))?), None, Some(&mut over))?;
            let mut no_depth = None;
            dev.CreateDepthStencilState(&D3D11_DEPTH_STENCIL_DESC { DepthEnable: false.into(), ..Default::default() }, Some(&mut no_depth))?;
            let sampler = |filter, to| -> Result<Option<ID3D11SamplerState>> {
                let mut s = None;
                dev.CreateSamplerState(&D3D11_SAMPLER_DESC { Filter: filter, AddressU: to, AddressV: to, AddressW: to, MaxAnisotropy: 16, MaxLOD: f32::MAX, ..Default::default() }, Some(&mut s))?;
                Ok(s)
            };
            let samplers = [sampler(D3D11_FILTER_ANISOTROPIC, D3D11_TEXTURE_ADDRESS_WRAP)?, sampler(D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_TEXTURE_ADDRESS_CLAMP)?, sampler(D3D11_FILTER_MIN_MAG_MIP_POINT, D3D11_TEXTURE_ADDRESS_WRAP)?];
            let dynamic = |len: usize, bind: D3D11_BIND_FLAG| -> Result<ID3D11Buffer> {
                let mut b = None;
                dev.CreateBuffer(&D3D11_BUFFER_DESC { ByteWidth: len as u32, Usage: D3D11_USAGE_DYNAMIC, BindFlags: bind.0 as u32, CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32, ..Default::default() }, None, Some(&mut b))?;
                Ok(b.unwrap())
            };
            let vb = dynamic(MOST * size_of::<Vertex>(), D3D11_BIND_VERTEX_BUFFER)?;
            let cb = dynamic(size_of::<Shade>(), D3D11_BIND_CONSTANT_BUFFER)?;
            let g = Gpu { dev, ctx, swap, window, size, samples, targets: None, back: 0, kept: 0, ps: ps.unwrap(), copy: copy.unwrap(), vb, cb, no_depth: no_depth.unwrap(), blends: Default::default(), over_blend: over_blend.unwrap(), over: over.unwrap(), textures: Vec::new(), hands: Vec::new(), hand: 0, small: None, verts: Vec::new(), batch: None, at: 0, sent: None, bound: None, draws: 0, clock: Clock::default(), crt: crt::Stage::new(Some(crt)), for_crt: None, start: std::time::Instant::now(), vs, samplers, layout, raster };
            g.set_up();
            Ok(g)
        }
    }

    unsafe fn set_up(&self) {
        unsafe {
            self.ctx.IASetVertexBuffers(0, 1, Some(&Some(self.vb.clone())), Some(&(size_of::<Vertex>() as u32)), Some(&0));
            self.ctx.PSSetConstantBuffers(0, Some(&[Some(self.cb.clone())]));
            self.ctx.IASetInputLayout(self.layout.as_ref());
            self.ctx.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            self.ctx.RSSetState(self.raster.as_ref());
            self.ctx.VSSetShader(self.vs.as_ref(), None);
            self.ctx.PSSetSamplers(0, Some(&self.samplers));
        }
    }

    fn texture(&self, (w, h): (u32, u32), mips: u32, samples: u32, bind: u32, format: DXGI_FORMAT, staging: bool) -> Result<ID3D11Texture2D> {
        let mut desc = D3D11_TEXTURE2D_DESC { Width: w, Height: h, MipLevels: mips, ArraySize: 1, Format: format, SampleDesc: DXGI_SAMPLE_DESC { Count: samples, Quality: 0 }, Usage: D3D11_USAGE_DEFAULT, BindFlags: bind, ..Default::default() };
        if staging {
            desc.Usage = D3D11_USAGE_STAGING;
            desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        }
        let mut t = None;
        unsafe { self.dev.CreateTexture2D(&desc, None, Some(&mut t))? };
        Ok(t.unwrap())
    }
    fn seen(&self, t: ID3D11Texture2D) -> Result<Seen> {
        let mut v = None;
        unsafe { self.dev.CreateShaderResourceView(&t, None, Some(&mut v))? };
        Ok((t, v.unwrap()))
    }

    fn make_targets(&mut self) -> Result<()> {
        if self.targets.is_some() {
            return Ok(());
        }
        unsafe {
            let samples = (0..4).map(|i| self.samples >> i).find(|n| *n <= 1 || self.dev.CheckMultisampleQualityLevels(FORMAT, *n).is_ok_and(|q| q > 0)).unwrap_or(1).max(1);
            let one = || -> Result<Buffer> {
                let tex = self.texture(self.size, 1, samples, D3D11_BIND_RENDER_TARGET.0 as u32, FORMAT, false)?;
                let mut to = None;
                self.dev.CreateRenderTargetView(&tex, None, Some(&mut to))?;
                self.ctx.ClearRenderTargetView(to.as_ref().unwrap(), &[0.0, 0.0, 0.0, 1.0]);
                Ok(Buffer { tex, to: to.unwrap() })
            };
            let colour = [one()?, one()?, one()?];
            let flat = self.seen(self.texture(self.size, 1, 1, D3D11_BIND_SHADER_RESOURCE.0 as u32, FORMAT, false)?)?;
            self.targets = Some(Targets { colour, flat });
            crate::log(&format!("drawn at {}x{}, {samples} samples", self.size.0, self.size.1));
        }
        Ok(())
    }

    /// Another size to draw at.
    pub fn resize(&mut self, size: (u32, u32), samples: u32) {
        self.flush();
        (self.size, self.samples, self.targets, self.bound) = (size, samples, None, None);
    }

    pub fn drop_textures(&mut self) {
        self.flush();
        self.textures.clear();
    }
    pub fn new_texture(&mut self) -> i32 {
        self.textures.push(None);
        self.textures.len() as i32 - 1
    }

    /// Other pixels for a part (x, y, w, h) of a texture's full size.
    pub fn change_texture(&mut self, id: usize, [x, y, w, h]: [u32; 4], from: &[[u8; 4]]) {
        self.flush();
        if let Some(Some((t, _))) = self.textures.get(id) {
            let part = D3D11_BOX { left: x, top: y, front: 0, right: x + w, bottom: y + h, back: 1 };
            unsafe { self.ctx.UpdateSubresource(t, 0, Some(&part), from.as_ptr().cast(), w * 4, 0) };
        }
    }

    pub fn samples(&self) -> u32 {
        self.samples
    }
    pub fn has(&self, id: i32) -> bool {
        id >= 0 && self.textures.get(id as usize).is_some_and(|t| t.is_some())
    }
    /// RGBA pixels of any size (alpha 0: a hole); smaller sizes are made here, colours weighted by cover.
    pub fn load_texture(&mut self, id: usize, (w, h): (usize, usize), from: &[[u8; 4]]) {
        if id >= self.textures.len() {
            return;
        }
        if self.batch.as_ref().is_some_and(|b| b.draw.texture == id as i32) {
            self.flush();
        }
        let mips = w.max(h).ilog2() + 1;
        self.textures[id] = self.texture((w as u32, h as u32), mips, 1, D3D11_BIND_SHADER_RESOURCE.0 as u32, FORMAT, false).and_then(|t| self.seen(t)).ok();
        let Some((t, _)) = &self.textures[id] else { return };
        let (mut w, mut h) = (w, h);
        let mut level = from.to_vec();
        for mip in 0..mips {
            unsafe { self.ctx.UpdateSubresource(t, mip, None, level.as_ptr().cast(), w as u32 * 4, 0) };
            let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
            level = (0..nw * nh)
                .map(|i| {
                    let (x, y) = (i % nw * 2, i / nw * 2);
                    let at = |x: usize, y: usize| level[y.min(h - 1) * w + x.min(w - 1)];
                    let p = [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)];
                    std::array::from_fn(|c| ((p[0][c] as u32 + p[1][c] as u32 + p[2][c] as u32 + p[3][c] as u32 + 2) / 4) as u8)
                })
                .collect();
            (w, h) = (nw, nh);
        }
    }

    pub fn add(&mut self, draw: &Draw, verts: &[Vertex]) {
        if self.verts.len() + verts.len() > MOST || self.batch.as_ref().is_none_or(|b| b.picture.is_some() || b.draw != *draw) {
            self.flush();
            self.batch = Some(Batch { draw: *draw, picture: None });
        }
        self.verts.extend_from_slice(verts);
    }

    pub fn flush(&mut self) {
        let Some(mut b) = self.batch.take() else { return };
        if self.verts.is_empty() || self.make_targets().is_err() {
            self.verts.clear();
            return;
        }
        let texture = b.picture.clone().or_else(|| self.textures.get(b.draw.texture.max(0) as usize).and_then(|t| t.as_ref()).filter(|_| b.draw.texture >= 0).map(|t| t.1.clone()));
        b.draw.shade.mode[0] = texture.is_some() as u32;
        let Ok(blend) = self.blend(b.draw.blend) else { return self.verts.clear() };
        unsafe {
            let new = (self.back, b.draw.blend);
            let old = self.bound.replace(new);
            if old.is_none_or(|o| o.0 != new.0) {
                let t = self.targets.as_ref().unwrap();
                self.ctx.OMSetRenderTargets(Some(&[Some(t.colour[self.back].to.clone())]), None);
                self.ctx.RSSetViewports(Some(&port(0.0, 0.0, self.size.0 as f32, self.size.1 as f32)));
                self.ctx.OMSetDepthStencilState(&self.no_depth, 0);
                self.ctx.PSSetShader(&self.ps, None);
            }
            if old.is_none_or(|o| o.1 != new.1) {
                self.ctx.OMSetBlendState(&blend, None, u32::MAX);
            }
            self.ctx.PSSetShaderResources(0, Some(&[texture]));
            let _ = self.send(&b.draw.shade);
        }
        self.verts.clear();
        self.draws += 1;
    }
    /// D3DBLEND and D3D11_BLEND number the first eleven alike; 12 and 13 stand for a pair.
    fn blend(&mut self, which: (u8, u8)) -> Result<ID3D11BlendState> {
        if let Some(b) = self.blends.get(&which) {
            return Ok(b.clone());
        }
        let (src, dst) = match which {
            (12, _) => (5, 6),
            (13, _) => (6, 5),
            (0, 0) => (5, 6),
            o => o,
        };
        // (the alpha of the picture itself is never looked at: kept at 1)
        let mut bd = D3D11_BLEND_DESC::default();
        bd.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
            BlendEnable: true.into(),
            SrcBlend: D3D11_BLEND(src as i32),
            DestBlend: D3D11_BLEND(dst as i32),
            BlendOp: D3D11_BLEND_OP_ADD,
            SrcBlendAlpha: D3D11_BLEND_ZERO,
            DestBlendAlpha: D3D11_BLEND_ONE,
            BlendOpAlpha: D3D11_BLEND_OP_ADD,
            RenderTargetWriteMask: 15,
        };
        let mut b = None;
        unsafe { self.dev.CreateBlendState(&bd, Some(&mut b))? };
        self.blends.insert(which, b.clone().unwrap());
        Ok(b.unwrap())
    }
    /// Draws `verts` with what is set.
    unsafe fn send(&mut self, shade: &Shade) -> Result<()> {
        unsafe {
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            if self.sent.as_ref() != Some(shade) {
                self.ctx.Map(&self.cb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut m))?;
                *(m.pData as *mut Shade) = *shade;
                self.ctx.Unmap(&self.cb, 0);
                self.sent = Some(*shade);
            }
            // One after the other in the same memory; new memory (all of it, megabytes) only when it is full.
            let n = self.verts.len();
            let how = if self.at + n > MOST || self.at == 0 {
                self.at = 0;
                D3D11_MAP_WRITE_DISCARD
            } else {
                D3D11_MAP_WRITE_NO_OVERWRITE
            };
            self.ctx.Map(&self.vb, 0, how, 0, Some(&mut m))?;
            std::ptr::copy_nonoverlapping(self.verts.as_ptr(), (m.pData as *mut Vertex).add(self.at), n);
            self.ctx.Unmap(&self.vb, 0);
            self.ctx.Draw(n as u32, self.at as u32);
            self.at += n;
        }
        Ok(())
    }

    pub fn clear(&mut self, colour: [f32; 3]) {
        self.flush();
        if self.make_targets().is_ok() {
            unsafe { self.ctx.ClearRenderTargetView(&self.targets.as_ref().unwrap().colour[self.back].to, &[colour[0], colour[1], colour[2], 1.0]) };
        }
    }

    /// A picture (RGBA, alpha 0: a hole) over the buffer; `corners`: left, top, right, bottom in -1 to 1.
    pub fn picture(&mut self, size: (u32, u32), pixels: &[[u8; 4]], [l, t, r, b]: [f32; 4], filter: u32) {
        self.flush();
        self.hand = (self.hand + 1) % 32;
        while self.hands.len() <= self.hand || self.hands[self.hand].0 != size {
            let Ok(h) = self.texture(size, 1, 1, D3D11_BIND_SHADER_RESOURCE.0 as u32, FORMAT, false).and_then(|t| self.seen(t)) else { return };
            if self.hands.len() <= self.hand {
                self.hands.push((size, h));
            } else {
                self.hands[self.hand] = (size, h);
            }
        }
        let (tex, v) = self.hands[self.hand].1.clone();
        unsafe { self.ctx.UpdateSubresource(&tex, 0, None, pixels.as_ptr().cast(), size.0 * 4, 0) };
        let v4 = |x, y, u, v| Vertex { pos: [x, y, 0.0, 1.0], colour: [1.0; 4], more: [0.0, 0.0, 0.0, 1.0], uv: [u, v], part: ALL };
        let (p, q, s, w) = (v4(l, t, 0.0, 0.0), v4(r, t, 1.0, 0.0), v4(r, b, 1.0, 1.0), v4(l, b, 0.0, 1.0));
        let shade = Shade { mode: [1, 1, filter, 1], more: [1, 0, 0, 0], size: [size.0 as f32, size.1 as f32, 1.0, 0.0], fog: [0.0; 4] };
        self.batch = Some(Batch { draw: Draw { shade, blend: (0, 0), texture: -1 }, picture: Some(v) });
        self.verts.extend_from_slice(&[p, q, s, p, s, w]);
        self.flush();
    }

    fn whole(&mut self, part: [f32; 4]) {
        let [l, t, r, b] = part;
        let v4 = |x, y, u, v| Vertex { pos: [x, y, 0.0, 1.0], colour: [1.0; 4], more: [0.0; 4], uv: [u, v], part: ALL };
        let (p, q, s, w) = (v4(-1.0, 1.0, l, t), v4(1.0, 1.0, r, t), v4(1.0, -1.0, r, b), v4(-1.0, -1.0, l, b));
        self.verts.clear();
        self.verts.extend_from_slice(&[p, q, s, p, s, w]);
    }
    /// `flat` = this buffer with one sample a pixel.
    fn resolve(&mut self, which: usize) {
        self.bound = None;
        let t = self.targets.as_ref().unwrap();
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe {
            self.ctx.OMSetRenderTargets(None, None);
            t.colour[which].tex.GetDesc(&mut desc);
            if desc.SampleDesc.Count > 1 {
                self.ctx.ResolveSubresource(&t.flat.0, 0, &t.colour[which].tex, 0, FORMAT);
            } else {
                self.ctx.CopyResource(&t.flat.0, &t.colour[which].tex);
            }
        }
    }

    /// The buffer being drawn (or the one shown), as the game's own screen of `size`, 565. `part`: the middle that is the game's screen.
    pub fn read(&mut self, shown: bool, size: (u32, u32), to: &mut [u16], part: [f32; 4]) -> Result<()> {
        self.flush();
        self.make_targets()?;
        self.resolve(if shown { 1 - self.back } else { self.back });
        if self.small.as_ref().is_none_or(|s| s.0 != size) {
            let t = self.texture(size, 1, 1, D3D11_BIND_RENDER_TARGET.0 as u32, FORMAT, false)?;
            let mut v = None;
            unsafe { self.dev.CreateRenderTargetView(&t, None, Some(&mut v))? };
            self.small = Some((size, t, v.unwrap(), self.texture(size, 1, 1, 0, FORMAT, true)?));
        }
        let (_, small, view, staging) = self.small.clone().unwrap();
        self.whole(part);
        unsafe {
            self.blit(&view, 1.0, [0.0, 0.0, size.0 as f32, size.1 as f32], false);
            self.ctx.CopyResource(&staging, &small);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            for y in 0..size.1 as usize {
                let row = std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize) as *const [u8; 4], size.0 as usize);
                for (d, p) in to[y * size.0 as usize..].iter_mut().zip(row) {
                    *d = (p[0] as u16 >> 3) << 11 | (p[1] as u16 >> 2) << 5 | p[2] as u16 >> 3;
                }
            }
            self.ctx.Unmap(&staging, 0);
        }
        Ok(())
    }
    /// `flat` onto `to`, `verts` made by `whole`.
    unsafe fn blit(&mut self, to: &ID3D11RenderTargetView, gamma: f32, at: [f32; 4], near: bool) {
        self.bound = None;
        unsafe {
            self.ctx.OMSetRenderTargets(Some(&[Some(to.clone())]), None);
            self.ctx.OMSetDepthStencilState(&self.no_depth, 0);
            self.ctx.OMSetBlendState(None, None, u32::MAX);
            self.ctx.RSSetViewports(Some(&port(at[0], at[1], at[2], at[3])));
            self.ctx.PSSetShader(&self.copy, None);
            self.ctx.PSSetShaderResources(0, Some(&[Some(self.targets.as_ref().unwrap().flat.1.clone())]));
            let s = Shade { size: [0.0, 0.0, gamma, 0.0], more: [0, 0, 0, near as u32], ..Default::default() };
            let _ = self.send(&s);
            self.ctx.PSSetShaderResources(0, Some(&[None]));
        }
        self.verts.clear();
    }

    /// The back buffer becomes the front one and is shown.
    /// `wait`: for how many of the display's pictures the one before stays.
    pub fn show(&mut self, look: &Look, over: &[Over], wait: u32, shot: Option<&str>) -> Result<()> {
        self.flush();
        self.back = 1 - self.back;
        self.again(look, over, wait, shot)
    }
    /// Until `end_between` all goes into the third buffer, over the picture that is finished in the back one.
    pub fn begin_between(&mut self) -> bool {
        self.flush();
        if self.make_targets().is_err() {
            return false;
        }
        let t = self.targets.as_ref().unwrap();
        unsafe {
            self.ctx.OMSetRenderTargets(None, None);
            self.ctx.CopyResource(&t.colour[2].tex, &t.colour[self.back].tex);
        }
        self.bound = None;
        self.kept = std::mem::replace(&mut self.back, 2);
        true
    }
    /// It is shown.
    pub fn end_between(&mut self, look: &Look, over: &[Over], wait: u32, shot: Option<&str>) -> Result<()> {
        self.flush();
        self.back = self.kept;
        self.present(2, look, over, wait, shot)
    }
    /// The front buffer is shown (once more).
    pub fn again(&mut self, look: &Look, over: &[Over], wait: u32, shot: Option<&str>) -> Result<()> {
        self.present(1 - self.back, look, over, wait, shot)
    }
    fn present(&mut self, which: usize, look: &Look, over: &[Over], wait: u32, shot: Option<&str>) -> Result<()> {
        let Look { window, part, at, near, gamma } = *look;
        self.make_targets()?;
        unsafe {
            if window != self.window {
                self.ctx.OMSetRenderTargets(None, None);
                self.swap.ResizeBuffers(0, window.0, window.1, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
                self.window = window;
            }
            self.resolve(which);
            let back: ID3D11Texture2D = self.swap.GetBuffer(0)?;
            let mut view = None;
            self.dev.CreateRenderTargetView(&back, None, Some(&mut view))?;
            let view = view.unwrap();
            self.ctx.ClearRenderTargetView(&view, &[0.0, 0.0, 0.0, 1.0]);
            let mut filtered = false;
            if let Some(size) = self.crt.input_size((at[2] as u32, at[3] as u32)) {
                if self.for_crt.as_ref().is_none_or(|f| f.0 != size) {
                    let (t, seen) = self.seen(self.texture(size, 1, 1, (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32, FORMAT, false)?)?;
                    let mut to = None;
                    self.dev.CreateRenderTargetView(&t, None, Some(&mut to))?;
                    self.for_crt = Some((size, to.unwrap(), seen));
                }
                let (_, to, seen) = self.for_crt.clone().unwrap();
                self.whole(part);
                self.blit(&to, gamma, [0.0, 0.0, size.0 as f32, size.1 as f32], false);
                self.ctx.OMSetRenderTargets(None, None);
                let [x, y, w, h] = at.map(|v| v as u32);
                filtered = self.crt.draw(&self.dev, &self.ctx, &seen, size, &view, &back, window, (x, y, w, h), 1.0, self.start.elapsed().as_secs_f64());
                // (the stage leaves the context set up for itself)
                self.set_up();
                self.bound = None;
            }
            for line in self.crt.take_log() {
                crate::log(&line);
            }
            if !filtered {
                self.whole(part);
                self.blit(&view, gamma, at, near);
            }
            for o in over {
                self.lay_over(&view, o)?;
            }
            if let Some(path) = shot {
                self.shot(&back, path)?;
            }
            self.clock.end(&self.ctx);
            let shown = self.swap.Present(wait, DXGI_PRESENT(0)).ok();
            self.clock.begin(&self.dev, &self.ctx);
            shown
        }
    }

    /// A picture of ours over the finished one, still set to `to`.
    unsafe fn lay_over(&mut self, to: &ID3D11RenderTargetView, o: &Over) -> Result<()> {
        self.bound = None;
        unsafe {
            let (t, seen) = self.seen(self.texture(o.size, 1, 1, D3D11_BIND_SHADER_RESOURCE.0 as u32, DXGI_FORMAT_B8G8R8A8_UNORM, false)?)?;
            self.ctx.UpdateSubresource(&t, 0, None, o.pixels.as_ptr().cast(), o.size.0 * 4, 0);
            self.whole([0.0, 0.0, 1.0, 1.0]);
            self.ctx.OMSetRenderTargets(Some(&[Some(to.clone())]), None);
            self.ctx.OMSetBlendState(&self.over_blend, None, u32::MAX);
            self.ctx.RSSetViewports(Some(&port(o.at[0], o.at[1], o.at[2], o.at[3])));
            self.ctx.PSSetShader(&self.over, None);
            self.ctx.PSSetShaderResources(0, Some(&[Some(seen)]));
            let r = self.send(&Draw::default().shade);
            self.ctx.PSSetShaderResources(0, Some(&[None]));
            self.verts.clear();
            r
        }
    }

    fn shot(&self, back: &ID3D11Texture2D, path: &str) -> Result<()> {
        unsafe {
            let t = self.texture(self.window, 1, 1, 0, FORMAT, true)?;
            self.ctx.CopyResource(&t, back);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx.Map(&t, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            let (w, h) = (self.window.0 as usize, self.window.1 as usize);
            let mut out = Vec::with_capacity(54 + w * h * 4);
            out.extend_from_slice(b"BM");
            for v in [(54 + w * h * 4) as u32, 0, 54, 40, w as u32, (h as u32).wrapping_neg(), 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            for y in 0..h {
                for p in std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), w * 4).chunks_exact(4) {
                    out.extend_from_slice(&[p[2], p[1], p[0], 255]);
                }
            }
            self.ctx.Unmap(&t, 0);
            let _ = std::fs::write(path, out);
        }
        Ok(())
    }
}
