//! Direct3D 11 offscreen pipeline. A single device services all of a pet's
//! surfaces. Read back one resolved BGRA image for GPUI and the native hit mask.
use super::{
    Model, mesh,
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
const CAT_CPU: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/cat-cpu.ps"));
const COLOR: DXGI_FORMAT = DXGI_FORMAT_B8G8R8A8_UNORM;
const DEPTH: DXGI_FORMAT = DXGI_FORMAT_D24_UNORM_S8_UINT;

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

    fn read(&self, context: &ID3D11DeviceContext, bounds: [usize; 4]) -> Result<Vec<u8>> {
        let side = self.side as usize;
        let pitch = side * 4;
        let mut bgra = vec![0u8; pitch * side];
        let [left, top, right, bottom] = bounds;
        if left >= right || top >= bottom {
            return Ok(bgra);
        }
        assert!(right <= side && bottom <= side);
        let width = (right - left) * 4;
        let region = D3D11_BOX {
            left: left as u32,
            top: top as u32,
            right: right as u32,
            bottom: bottom as u32,
            front: 0,
            back: 1,
        };
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        // The scissor is authoritative for both coverage and picking. Copy
        // its rows to staging origin (0,0), leaving all other bytes unread.
        // The mapped row pitch includes driver padding.
        unsafe {
            let source = if let Some(resolved) = &self.resolved {
                context.ResolveSubresource(resolved, 0, &self.color, 0, COLOR);
                resolved
            } else {
                &self.color
            };
            context.CopySubresourceRegion(&self.staging, 0, 0, 0, 0, source, 0, Some(&region));
            context.Map(&self.staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            for y in 0..bottom - top {
                let ptr = mapped.pData.cast::<u8>().add(y * mapped.RowPitch as usize);
                let out = bgra.as_mut_ptr().add((y + top) * pitch + left * 4);
                std::ptr::copy_nonoverlapping(ptr, out, width);
            }
            context.Unmap(&self.staging, 0);
        }
        Ok(bgra)
    }
}
fn immutable<T: bytemuck::Pod>(
    device: &ID3D11Device,
    kind: D3D11_BIND_FLAG,
    values: &[T],
) -> Result<ID3D11Buffer> {
    let desc = D3D11_BUFFER_DESC {
        ByteWidth: size_of_val(values) as u32,
        Usage: D3D11_USAGE_IMMUTABLE,
        BindFlags: kind.0 as u32,
        ..Default::default()
    };
    let data = D3D11_SUBRESOURCE_DATA {
        pSysMem: values.as_ptr().cast(),
        ..Default::default()
    };
    // CreateBuffer copies the entire slice before returning.
    create(|out| unsafe { device.CreateBuffer(&desc, Some(&data), Some(out)) })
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
    index_count: u32,
    scene: Buffer,
    mesh_vs: ID3D11VertexShader,
    mesh_ps: ID3D11PixelShader,
    layout: ID3D11InputLayout,
    cat_vs: ID3D11VertexShader,
    cat_ps: ID3D11PixelShader,
    cat_cpu: Option<ID3D11PixelShader>,
    cat_u: Buffer,
    cat_bones: Buffer,
    samples: u32,
    software: bool,
}

#[derive(Default)]
pub struct SurfaceBuffer(Option<Targets>, [usize; 4]);

impl SurfaceBuffer {
    pub fn bounds(&self) -> [usize; 4] {
        self.1
    }

    /// Convert only the submitted pixels. Pixels outside the scissor were
    /// zeroed on allocation and never cross the GPU readback boundary.
    pub fn straighten(&self, pixels: &mut [u8]) {
        let [left, top, right, bottom] = self.1;
        let Some(target) = self.0.as_ref() else {
            return;
        };
        let pitch = target.side as usize * 4;
        assert_eq!(pixels.len(), pitch * target.side as usize);
        for row in pixels[top * pitch..bottom * pitch].chunks_exact_mut(pitch) {
            Renderer::straighten(&mut row[left * 4..right * 4]);
        }
    }
}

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
            let elements = [D3D11_INPUT_ELEMENT_DESC {
                SemanticName: s!("POSITION"),
                Format: DXGI_FORMAT_R32G32B32_FLOAT,
                InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                ..Default::default()
            }];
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
            let (points, triangles) = mesh::sphere();
            let vertices = immutable(&device, D3D11_BIND_VERTEX_BUFFER, &points)?;
            let indices = immutable(&device, D3D11_BIND_INDEX_BUFFER, &triangles)?;
            let scene = Buffer::new(&device, D3D11_BIND_CONSTANT_BUFFER, size_of::<[f32; 4]>())?;
            let cat_vs = create(|out| device.CreateVertexShader(CAT_VERTEX, None, Some(out)))?;
            let cat_ps = create(|out| device.CreatePixelShader(CAT_PIXEL, None, Some(out)))?;
            let cat_cpu = software
                .then(|| create(|out| device.CreatePixelShader(CAT_CPU, None, Some(out))))
                .transpose()?;
            let cat_u = Buffer::new(&device, D3D11_BIND_CONSTANT_BUFFER, size_of::<Uniforms>())?;
            let cat_bones = Buffer::new(
                &device,
                D3D11_BIND_CONSTANT_BUFFER,
                CAPACITY * size_of::<Prim>(),
            )?;
            // The private context retains the bound state and geometry.
            context.RSSetState(&raster);
            context.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            context.IASetVertexBuffers(
                0,
                1,
                Some(&Some(vertices)),
                Some(&(size_of::<[f32; 3]>() as u32)),
                Some(&0),
            );
            context.IASetIndexBuffer(&indices, DXGI_FORMAT_R16_UINT, 0);
            Ok(Self {
                device,
                context,
                index_count: triangles.len() as u32,
                scene,
                mesh_vs: vs,
                mesh_ps: ps,
                layout,
                cat_vs,
                cat_ps,
                cat_cpu,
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
        buffer.straighten(&mut pixels);
        Ok(pixels)
    }

    /// Windows GDI+ and layered windows both operate on premultiplied BGRA.
    pub fn draw_premultiplied(
        &mut self,
        buffer: &mut SurfaceBuffer,
        model: &Model,
        side: u32,
    ) -> Result<Vec<u8>> {
        self.draw_desktop(buffer, model, side, false)
    }

    // The WARP rasterizer evaluates every primitive in its constant buffer
    // for each pixel. Batch nearby bones in stable order for small regions,
    // retaining the original projection and the full physical resolution.
    fn draw_tiles(&self, model: &Model, side: u32, [l, t, r, b]: [i32; 4]) -> Result<()> {
        let ctx = &self.context;
        let mut u = model.cat.for_target(side);
        let mut active = [Prim::default(); CAPACITY];
        let stride = (side / 16).max(20) as i32;
        for top in (t..b).step_by(stride as usize) {
            let bottom = (top + stride).min(b);
            for left in (l..r).step_by(stride as usize) {
                let right = (left + stride).min(r);
                let area = [left, side as i32 - bottom, right, side as i32 - top]
                    .map(|v| v as f32 / u.view[0]);
                let count = model.cat.tile(area, &mut active);
                if count == 0 {
                    continue;
                }
                u.view[2] = count as f32;
                self.cat_u.upload(ctx, std::slice::from_ref(&u))?;
                self.cat_bones.upload(ctx, &active[..count])?;
                unsafe {
                    ctx.RSSetScissorRects(Some(&[RECT {
                        left,
                        top,
                        right,
                        bottom,
                    }]));
                    ctx.Draw(3, 0);
                }
            }
        }
        Ok(())
    }

    /// Keep the normal sample pattern on hardware and in high quality
    /// renders. WARP can use a cheaper analytic sample per desktop pixel.
    pub fn draw_desktop(
        &mut self,
        buffer: &mut SurfaceBuffer,
        model: &Model,
        side: u32,
        conserve_cpu: bool,
    ) -> Result<Vec<u8>> {
        if !(1..=4096).contains(&side) {
            return Err(Error::from(E_INVALIDARG));
        }
        let ctx = &self.context;
        let mesh = model.cat.prims.is_empty();
        let tiles = self.software && conserve_cpu && !mesh;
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
            self.scene.upload(ctx, &model.spin.to_array())?;
            [0, 0, side as i32, side as i32]
        } else {
            let u = model.cat.for_target(side);
            if !tiles {
                self.cat_u.upload(ctx, std::slice::from_ref(&u))?;
                self.cat_bones.upload(ctx, &model.cat.prims)?;
            }
            model.cat.bounds(u.view[0], side as i32)
        };
        let [left, top, right, bottom] = bounds;
        unsafe {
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
                ctx.DrawIndexedInstanced(self.index_count, 2, 0, 0, 0);
            } else {
                // A single triangle covers the scissored viewport.
                ctx.IASetInputLayout(None);
                ctx.VSSetShader(&self.cat_vs, None);
                let shader = self
                    .cat_cpu
                    .as_ref()
                    .filter(|_| conserve_cpu)
                    .unwrap_or(&self.cat_ps);
                ctx.PSSetShader(shader, None);
                ctx.PSSetConstantBuffers(
                    0,
                    Some(&[
                        Some(self.cat_u.data.clone()),
                        Some(self.cat_bones.data.clone()),
                    ]),
                );
                if tiles {
                    self.draw_tiles(model, side, bounds)?;
                } else {
                    ctx.Draw(3, 0);
                }
            }
            ctx.OMSetRenderTargets(None, None);
        }
        buffer.1 = bounds.map(|v| v as usize);
        target.read(ctx, buffer.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{behavior::Action, rig::Rig};

    #[test]
    fn westie_tricks_keep_the_same_fur_and_shadow_across_software_tiles() {
        use crate::behavior::{Retrieve, Trick};
        let mut gpu = Renderer::software().unwrap();
        let mut target = SurfaceBuffer::default();
        let mut model = Model::default();
        let actions = Trick::ALL
            .map(Action::Dog)
            .into_iter()
            .chain([Retrieve::PickUp, Retrieve::Carry, Retrieve::Give].map(Action::Fetch));
        for (i, action) in actions.enumerate() {
            let rig = Rig::still(action, 0.53, -2.48);
            for (angle, side) in [(0., 180), (-1.4, 90), (i as f32 * 0.77, 361)] {
                model.kitten(&rig, angle);
                let tiled = gpu.draw_desktop(&mut target, &model, side, true).unwrap();
                std::mem::swap(&mut gpu.cat_ps, gpu.cat_cpu.as_mut().unwrap());
                let full = gpu.draw_premultiplied(&mut target, &model, side).unwrap();
                std::mem::swap(&mut gpu.cat_ps, gpu.cat_cpu.as_mut().unwrap());
                assert!(tiled == full, "WARP {action:?} {side}px view {angle}");
            }
        }
    }

    #[test]
    fn software_tiles_preserve_the_full_analytic_frame_at_edges_and_seams() {
        let mut gpu = Renderer::software().unwrap();
        let mut target = SurfaceBuffer::default();
        let mut model = Model::default();
        for k in 0..9 {
            for side in [91, 180, 225, 360, 543] {
                for (i, action) in [
                    Action::Watch,
                    Action::Belly,
                    Action::Run,
                    Action::Peek,
                    Action::Peek,
                    Action::Drape,
                    Action::Pounce,
                    Action::Sleep,
                    Action::Roll,
                    Action::Wash,
                    Action::Loaf,
                    Action::Held,
                    Action::Knead,
                    Action::Chase,
                    Action::Reach,
                    Action::Stretch,
                ]
                .into_iter()
                .enumerate()
                {
                    let mut rig = Rig::still(
                        action,
                        (0.17 + i as f32 * 0.38 + k as f32 * 0.27) % 3.2,
                        -2.3,
                    );
                    if action == Action::Peek {
                        rig.peek = if i == 3 { -1. } else { 1. };
                    }
                    model.kitten(&rig, i as f32 * 1.62 + k as f32 * 0.699);
                    let tiled = gpu.draw_desktop(&mut target, &model, side, true).unwrap();
                    // Run the same pixel shader once with the complete skeleton.
                    let swap = |gpu: &mut Renderer| {
                        std::mem::swap(&mut gpu.cat_ps, gpu.cat_cpu.as_mut().unwrap());
                    };
                    swap(&mut gpu);
                    let full = gpu.draw_premultiplied(&mut target, &model, side).unwrap();
                    swap(&mut gpu);
                    assert!(tiled == full, "WARP {action:?} {side}px view {k}");
                }
            }
        }
    }

    #[test]
    fn clipped_staging_matches_full_texture_including_padded_rows_and_peeks() {
        let mut gpu = Renderer::software().unwrap();
        let mut target = SurfaceBuffer::default();
        let mut model = Model::default();
        let mut saved = 0;
        for side in [91, 180, 317, 541] {
            for (i, a) in [
                Action::Belly,
                Action::Watch,
                Action::Peek,
                Action::Peek,
                Action::Run,
            ]
            .into_iter()
            .enumerate()
            {
                let mut rig = Rig::still(a, 0.62, -2.3);
                if a == Action::Peek {
                    rig.peek = if i == 2 { 1. } else { -1. };
                }
                model.kitten(&rig, i as f32 * 1.25);
                let mut clipped = gpu.draw_premultiplied(&mut target, &model, side).unwrap();
                let n = side as usize;
                let mut full = target
                    .0
                    .as_ref()
                    .unwrap()
                    .read(&gpu.context, [0, 0, n, n])
                    .unwrap();
                assert!(clipped == full, "readback {a:?} {n}");
                Renderer::straighten(&mut full);
                target.straighten(&mut clipped);
                assert!(clipped == full, "straight alpha {a:?} {n}");
                let [l, t, r, b] = target.bounds();
                saved += n * n - (r - l) * (b - t);
            }
        }
        assert!(saved > 100_000);
    }
}
