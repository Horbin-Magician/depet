//! Direct3D 11 offscreen pipeline. A single device services all of a pet's
//! surfaces. Read back one resolved BGRA image for GPUI and the native hit mask.
use super::{
    Model, Params,
    mesh::Vertex,
    midnight::{CAPACITY, Prim, Uniforms},
};
use windows::{
    Win32::{
        Foundation::{E_FAIL, E_INVALIDARG, HMODULE, RECT},
        Graphics::{Direct3D::*, Direct3D11::*, Dxgi::Common::*},
    },
    core::{Error, Result, s},
};

const VERTEX: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/props.vs"));
const PIXEL: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/props.ps"));
const CAT_VERTEX: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/cat.vs"));
const CAT_PIXEL: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/cat.ps"));
const COLOR: DXGI_FORMAT = DXGI_FORMAT_B8G8R8A8_UNORM;
const DEPTH: DXGI_FORMAT = DXGI_FORMAT_D24_UNORM_S8_UINT;
const MAX_VERTICES: usize = 2048;
const MAX_INDICES: usize = MAX_VERTICES * 6;

fn create<T>(make: impl FnOnce(*mut Option<T>) -> Result<()>) -> Result<T> {
    let mut out = None;
    make(&mut out)?;
    out.ok_or_else(|| Error::from(E_FAIL))
}

struct Targets {
    side: u32,
    color: ID3D11Texture2D,
    view: ID3D11RenderTargetView,
    depth: Option<ID3D11DepthStencilView>,
    resolved: Option<ID3D11Texture2D>,
    staging: ID3D11Texture2D,
}

impl Targets {
    fn new(device: &ID3D11Device, side: u32, samples: u32, mesh: bool) -> Result<Self> {
        let make = |format, bind: u32, n, read| {
            let desc = D3D11_TEXTURE2D_DESC {
                Width: side,
                Height: side,
                MipLevels: 1,
                ArraySize: 1,
                Format: format,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: n,
                    Quality: 0,
                },
                Usage: if read {
                    D3D11_USAGE_STAGING
                } else {
                    D3D11_USAGE_DEFAULT
                },
                BindFlags: bind,
                CPUAccessFlags: if read {
                    D3D11_CPU_ACCESS_READ.0 as u32
                } else {
                    0
                },
                MiscFlags: 0,
            };
            create(|out| unsafe { device.CreateTexture2D(&desc, None, Some(out)) })
        };
        let color = make(COLOR, D3D11_BIND_RENDER_TARGET.0 as u32, samples, false)?;
        let view = create(|out| unsafe { device.CreateRenderTargetView(&color, None, Some(out)) })?;
        let depth = if mesh {
            let z = make(DEPTH, D3D11_BIND_DEPTH_STENCIL.0 as u32, samples, false)?;
            Some(create(|out| unsafe {
                device.CreateDepthStencilView(&z, None, Some(out))
            })?)
        } else {
            None
        };
        Ok(Self {
            side,
            color,
            depth,
            view,
            resolved: (samples > 1)
                .then(|| make(COLOR, 0, 1, false))
                .transpose()?,
            staging: make(COLOR, 0, 1, true)?,
        })
    }

    fn read(&self, context: &ID3D11DeviceContext) -> Result<Vec<u8>> {
        let side = self.side as usize;
        let pitch = side * 4;
        let mut bgra = vec![0u8; pitch * side];
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        // Staging rows may be padded. The mapped pointer is used only until
        // Unmap, and no allocation or callback occurs during that interval.
        unsafe {
            if let Some(resolved) = &self.resolved {
                context.ResolveSubresource(resolved, 0, &self.color, 0, COLOR);
                context.CopyResource(&self.staging, resolved);
            } else {
                context.CopyResource(&self.staging, &self.color);
            }
            context.Map(&self.staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            for (y, row) in bgra.chunks_exact_mut(pitch).enumerate() {
                let ptr = mapped.pData.cast::<u8>().add(y * mapped.RowPitch as usize);
                std::ptr::copy_nonoverlapping(ptr, row.as_mut_ptr(), pitch);
            }
            context.Unmap(&self.staging, 0);
        }
        Ok(bgra)
    }
}
impl Renderer {
    pub fn straighten(bgra: &mut [u8]) {
        // cat.hlsl and the transparent MSAA resolve both emit premultiplied
        // BGRA. GPUI expects straight components for its texture sampling.
        for px in bgra.as_chunks_mut::<4>().0 {
            let a = px[3] as u16;
            if a != 0 && a < 255 {
                for c in &mut px[..3] {
                    *c = ((u16::from(*c) * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
    }
}

struct Buffer {
    data: ID3D11Buffer,
    capacity: usize,
}
impl Buffer {
    fn new(device: &ID3D11Device, kind: D3D11_BIND_FLAG, bytes: usize) -> Result<Self> {
        let desc = D3D11_BUFFER_DESC {
            ByteWidth: bytes as u32,
            Usage: D3D11_USAGE_DYNAMIC,
            BindFlags: kind.0 as u32,
            CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
            ..Default::default()
        };
        let data = create(|out| unsafe { device.CreateBuffer(&desc, None, Some(out)) })?;
        Ok(Self {
            data,
            capacity: bytes,
        })
    }
    fn upload<T: bytemuck::Pod>(&self, context: &ID3D11DeviceContext, values: &[T]) -> Result<()> {
        let bytes = bytemuck::cast_slice::<T, u8>(values);
        if bytes.len() > self.capacity || bytes.is_empty() {
            return Err(Error::from(E_INVALIDARG));
        }
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        // WRITE_DISCARD supplies at least the ByteWidth used above. The
        // exclusive upload lives entirely between the two D3D calls.
        unsafe {
            context.Map(&self.data, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped))?;
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), mapped.pData.cast(), bytes.len());
            context.Unmap(&self.data, 0);
        }
        Ok(())
    }
}

pub struct Renderer {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    vertices: Buffer,
    indices: Buffer,
    scene: Buffer,
    mesh_vs: ID3D11VertexShader,
    mesh_ps: ID3D11PixelShader,
    layout: ID3D11InputLayout,
    raster: ID3D11RasterizerState,
    cat_vs: ID3D11VertexShader,
    cat_ps: ID3D11PixelShader,
    cat_u: Buffer,
    cat_bones: Buffer,
    samples: u32,
    software: bool,
}

#[derive(Default)]
pub struct SurfaceBuffer(Option<Targets>);

impl Renderer {
    pub fn new() -> Result<Self> {
        Self::open(false).or_else(|_| Self::open(true))
    }
    pub fn software() -> Result<Self> {
        Self::open(true)
    }
    pub fn is_software(&self) -> bool {
        self.software
    }

    fn open(software: bool) -> Result<Self> {
        let driver = if software {
            D3D_DRIVER_TYPE_WARP
        } else {
            D3D_DRIVER_TYPE_HARDWARE
        };
        let mut immediate = None;
        // The two passes use separate shader pairs on the same private context.
        unsafe {
            let device = create(|out| {
                D3D11CreateDevice(
                    None,
                    driver,
                    HMODULE::default(),
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    Some(&[D3D_FEATURE_LEVEL_11_0]),
                    D3D11_SDK_VERSION,
                    Some(out),
                    None,
                    Some(&mut immediate),
                )
            })?;
            let context = immediate.ok_or_else(|| Error::from(E_FAIL))?;
            let vs = create(|out| device.CreateVertexShader(VERTEX, None, Some(out)))?;
            let ps = create(|out| device.CreatePixelShader(PIXEL, None, Some(out)))?;
            let element = |name, offset| D3D11_INPUT_ELEMENT_DESC {
                SemanticName: name,
                Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
                AlignedByteOffset: offset,
                InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                ..Default::default()
            };
            let elements = [
                element(s!("POSITION"), 0),
                element(s!("NORMAL"), 16),
                element(s!("TEXCOORD"), 32),
            ];
            let layout = create(|out| device.CreateInputLayout(&elements, VERTEX, Some(out)))?;
            let desc = D3D11_RASTERIZER_DESC {
                FillMode: D3D11_FILL_SOLID,
                CullMode: D3D11_CULL_NONE,
                DepthClipEnable: true.into(),
                MultisampleEnable: true.into(),
                ScissorEnable: true.into(),
                ..Default::default()
            };
            let raster = create(|out| device.CreateRasterizerState(&desc, Some(out)))?;
            let samples = [4, 2]
                .into_iter()
                .find(|&count| {
                    [DEPTH, COLOR]
                        .into_iter()
                        .all(|f| device.CheckMultisampleQualityLevels(f, count).unwrap_or(0) > 0)
                })
                .unwrap_or(1);
            let vertices = Buffer::new(
                &device,
                D3D11_BIND_VERTEX_BUFFER,
                MAX_VERTICES * size_of::<Vertex>(),
            )?;
            let indices = Buffer::new(
                &device,
                D3D11_BIND_INDEX_BUFFER,
                MAX_INDICES * size_of::<u32>(),
            )?;
            let scene = Buffer::new(&device, D3D11_BIND_CONSTANT_BUFFER, size_of::<Params>())?;
            let cat_vs = create(|out| device.CreateVertexShader(CAT_VERTEX, None, Some(out)))?;
            let cat_ps = create(|out| device.CreatePixelShader(CAT_PIXEL, None, Some(out)))?;
            let cat_u = Buffer::new(&device, D3D11_BIND_CONSTANT_BUFFER, size_of::<Uniforms>())?;
            let cat_bones = Buffer::new(
                &device,
                D3D11_BIND_CONSTANT_BUFFER,
                CAPACITY * size_of::<Prim>(),
            )?;
            context.RSSetState(&raster);
            context.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.IASetVertexBuffers(
                0,
                1,
                Some(&Some(vertices.data.clone())),
                Some(&(size_of::<Vertex>() as u32)),
                Some(&0),
            );
            context.IASetIndexBuffer(&indices.data, DXGI_FORMAT_R32_UINT, 0);
            Ok(Self {
                device,
                context,
                vertices,
                indices,
                scene,
                mesh_vs: vs,
                mesh_ps: ps,
                layout,
                raster,
                cat_vs,
                cat_ps,
                cat_u,
                cat_bones,
                samples,
                software,
            })
        }
    }

    /// Returns straight-alpha BGRA, tightly packed and top row first.
    pub fn draw(
        &mut self,
        buffer: &mut SurfaceBuffer,
        model: &Model,
        side: u32,
    ) -> Result<Vec<u8>> {
        let mut pixels = self.draw_premultiplied(buffer, model, side)?;
        Self::straighten(&mut pixels);
        Ok(pixels)
    }

    /// Windows GDI+ and layered windows both operate on premultiplied BGRA.
    pub fn draw_premultiplied(
        &mut self,
        buffer: &mut SurfaceBuffer,
        model: &Model,
        side: u32,
    ) -> Result<Vec<u8>> {
        if !(1..=4096).contains(&side) {
            return Err(Error::from(E_INVALIDARG));
        }
        let ctx = &self.context;
        let mesh = model.cat.prims.is_empty();
        if buffer
            .0
            .as_ref()
            .is_none_or(|t| t.side != side || t.depth.is_some() != mesh)
        {
            buffer.0 = Some(Targets::new(
                &self.device,
                side,
                if mesh { self.samples } else { 1 },
                mesh,
            )?);
        }
        let target = buffer.0.as_ref().unwrap();
        let viewport = D3D11_VIEWPORT {
            Width: side as f32,
            Height: side as f32,
            MaxDepth: 1.,
            ..Default::default()
        };
        let bounds = if mesh {
            self.vertices.upload(ctx, &model.mesh.vertices)?;
            self.indices.upload(ctx, &model.mesh.indices)?;
            self.scene
                .upload(ctx, std::slice::from_ref(&model.params))?;
            [0, 0, side as i32, side as i32]
        } else {
            let u = model.cat.for_target(side);
            self.cat_u.upload(ctx, std::slice::from_ref(&u))?;
            self.cat_bones.upload(ctx, &model.cat.prims)?;
            model.cat.bounds(u.view[0], side as i32)
        };
        let [left, top, right, bottom] = bounds;
        unsafe {
            ctx.RSSetState(&self.raster);
            ctx.RSSetViewports(Some(&[viewport]));
            ctx.RSSetScissorRects(Some(&[RECT {
                left,
                top,
                right,
                bottom,
            }]));
            ctx.OMSetRenderTargets(Some(&[Some(target.view.clone())]), target.depth.as_ref());
            ctx.ClearRenderTargetView(&target.view, &[0.; 4]);
            if let Some(depth) = target.depth.as_ref() {
                ctx.ClearDepthStencilView(depth, D3D11_CLEAR_DEPTH.0, 1., 0);
                ctx.VSSetConstantBuffers(0, Some(&[Some(self.scene.data.clone())]));
                ctx.IASetInputLayout(&self.layout);
                ctx.VSSetShader(&self.mesh_vs, None);
                ctx.PSSetShader(&self.mesh_ps, None);
                ctx.DrawIndexedInstanced(model.mesh.indices.len() as u32, 2, 0, 0, 0);
            } else {
                // A single triangle covers the viewport. The shader evaluates
                // the bone volumes, depth, outline and adaptive four-tap AA.
                ctx.IASetInputLayout(None);
                ctx.VSSetShader(&self.cat_vs, None);
                ctx.PSSetShader(&self.cat_ps, None);
                ctx.PSSetConstantBuffers(
                    0,
                    Some(&[
                        Some(self.cat_u.data.clone()),
                        Some(self.cat_bones.data.clone()),
                    ]),
                );
                ctx.Draw(3, 0);
            }
            ctx.OMSetRenderTargets(None, None);
        }
        target.read(ctx)
    }
}
