//! GPU 2-pass Dual-Kawase frosted-glass backdrop blur for Jinx Carbon overlay panels (`F9`, `F1`/`F10`).
//!
//! Blurs the swap-chain backbuffer behind each visible `Pane` bounding rectangle before `screen.rs`
//! composites the translucent Carbon panel on top. Blur targets are allocated lazily (64 px-aligned
//! half and quarter resolution) and automatically released after 5 seconds with no visible panes so
//! steady-state gameplay VRAM overhead is **0 bytes**.

use std::mem::ManuallyDrop;
use std::sync::Arc;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_SAMPLE_DESC};
use windows::core::Interface;

use crate::d3d::err;
use crate::panels::Pane;

const VS_DXIL: &[u8] = include_bytes!("../../shaders/glass_vs.dxil");
const DOWN_DXIL: &[u8] = include_bytes!("../../shaders/glass_down.dxil");
const UP_DXIL: &[u8] = include_bytes!("../../shaders/glass_up.dxil");

const IDLE_RELEASE: Duration = Duration::from_secs(5);

type BarrierState = (D3D12_BARRIER_SYNC, D3D12_BARRIER_ACCESS, D3D12_BARRIER_LAYOUT);

const ST_RT: BarrierState = (D3D12_BARRIER_SYNC_RENDER_TARGET, D3D12_BARRIER_ACCESS_RENDER_TARGET, D3D12_BARRIER_LAYOUT_RENDER_TARGET);
const ST_COPY_SRC: BarrierState = (D3D12_BARRIER_SYNC_COPY, D3D12_BARRIER_ACCESS_COPY_SOURCE, D3D12_BARRIER_LAYOUT_COPY_SOURCE);
const ST_COPY_DST: BarrierState = (D3D12_BARRIER_SYNC_COPY, D3D12_BARRIER_ACCESS_COPY_DEST, D3D12_BARRIER_LAYOUT_COPY_DEST);
const ST_SRV: BarrierState = (D3D12_BARRIER_SYNC_PIXEL_SHADING, D3D12_BARRIER_ACCESS_SHADER_RESOURCE, D3D12_BARRIER_LAYOUT_SHADER_RESOURCE);

struct Pipelines {
    format: DXGI_FORMAT,
    root: ID3D12RootSignature,
    down: ID3D12PipelineState,
    up: ID3D12PipelineState,
}

struct Targets {
    format: DXGI_FORMAT,
    full_size: [u32; 2],
    half_size: [u32; 2],
    quarter_size: [u32; 2],
    /// Copy of the backbuffer (SRV slot 0) so we never read and write the swapchain buffer at once.
    snap: ID3D12Resource,
    /// Half-resolution Kawase target (RTV 0, SRV 1).
    half: ID3D12Resource,
    /// Quarter-resolution Kawase target (RTV 1, SRV 2).
    quarter: ID3D12Resource,
    rtv_heap: ID3D12DescriptorHeap,
    srv_heap: ID3D12DescriptorHeap,
    rtv_inc: usize,
    srv_inc: usize,
}

pub(super) struct Glass {
    enabled: bool,
    pipes: Option<Arc<Pipelines>>,
    targets: Option<Arc<Targets>>,
    last_used: Option<Instant>,
    logged_err: bool,
}

impl Glass {
    pub(super) fn new() -> Self {
        let enabled = !jinx_native_core::switch::env_var("JINX_NATIVE_GLASS")
            .ok()
            .is_some_and(|v| v.trim() == "0" || v.trim().eq_ignore_ascii_case("off"));
        Self { enabled, pipes: None, targets: None, last_used: None, logged_err: false }
    }

    /// Blurs the backbuffer regions behind `panes` (which must be in `RENDER_TARGET` state on entry
    /// and is restored to `RENDER_TARGET` state on exit). When `panes` is empty for `>= 5 s`, all
    /// blur targets are dropped (`0 B` VRAM). Resources used by the recorded commands are retained
    /// in `keeps` until the command list fence completes on the GPU.
    ///
    /// # Safety
    /// `list` must be an open graphics command list and `backbuffer` must currently be in
    /// `D3D12_BARRIER_LAYOUT_RENDER_TARGET` with `backbuffer_rtv` valid for `backbuffer`.
    #[allow(clippy::too_many_arguments)]
    pub(super) unsafe fn blur_panes(
        &mut self,
        device: &ID3D12Device,
        list: &ID3D12GraphicsCommandList7,
        backbuffer: &ID3D12Resource,
        backbuffer_rtv: D3D12_CPU_DESCRIPTOR_HANDLE,
        format: DXGI_FORMAT,
        shown: [u32; 2],
        panes: &[Arc<Pane>],
        keeps: &mut Vec<Box<dyn std::any::Any + Send>>,
    ) {
        if !self.enabled {
            return;
        }
        if panes.is_empty() {
            if let Some(last) = self.last_used
                && last.elapsed() >= IDLE_RELEASE
                && self.targets.is_some()
            {
                self.targets = None;
                tracing::debug!("overlay glass: released idle Kawase blur targets (0 B VRAM)");
            }
            return;
        }
        if shown[0] < 64 || shown[1] < 64 {
            return;
        }
        self.last_used = Some(Instant::now());

        let result = unsafe { self.record(device, list, backbuffer, backbuffer_rtv, format, shown, panes, keeps) };
        if let Err(why) = result
            && !self.logged_err
        {
            self.logged_err = true;
            tracing::warn!("overlay glass: falling back to plain alpha panels ({why})");
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn record(
        &mut self,
        device: &ID3D12Device,
        list: &ID3D12GraphicsCommandList7,
        backbuffer: &ID3D12Resource,
        backbuffer_rtv: D3D12_CPU_DESCRIPTOR_HANDLE,
        format: DXGI_FORMAT,
        shown: [u32; 2],
        panes: &[Arc<Pane>],
        keeps: &mut Vec<Box<dyn std::any::Any + Send>>,
    ) -> Result<(), String> {
        if self.pipes.as_ref().is_none_or(|p| p.format != format) {
            self.pipes = Some(Arc::new(create_pipelines(device, format)?));
        }
        if self.targets.as_ref().is_none_or(|t| t.format != format || t.full_size != shown) {
            self.targets = Some(Arc::new(create_targets(device, format, shown)?));
        }
        let pipes = Arc::clone(self.pipes.as_ref().unwrap());
        let t = Arc::clone(self.targets.as_ref().unwrap());
        // Keep pipelines, targets, and descriptor heaps alive until this flight finishes on the GPU.
        keeps.push(Box::new(Arc::clone(&pipes)));
        keeps.push(Box::new(Arc::clone(&t)));

        // SAFETY: all resources and descriptor heaps belong to `device` and are retained in `keeps`
        // until the command list completes on the GPU.
        unsafe {
            // 1. Copy backbuffer (RENDER_TARGET -> COPY_SOURCE) into `snap` (SHADER_RESOURCE -> COPY_DEST).
            barrier(list, backbuffer, ST_RT, ST_COPY_SRC);
            barrier(list, &t.snap, ST_SRV, ST_COPY_DST);
            list.CopyResource(&t.snap, backbuffer);
            barrier(list, &t.snap, ST_COPY_DST, ST_SRV);
            barrier(list, backbuffer, ST_COPY_SRC, ST_RT);

            list.SetGraphicsRootSignature(&pipes.root);
            list.SetDescriptorHeaps(&[Some(t.srv_heap.clone())]);
            list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);

            let srv_base = t.srv_heap.GetGPUDescriptorHandleForHeapStart().ptr;
            let rtv_base = t.rtv_heap.GetCPUDescriptorHandleForHeapStart().ptr;
            let srv = |idx: usize| D3D12_GPU_DESCRIPTOR_HANDLE { ptr: srv_base + (idx * t.srv_inc) as u64 };
            let rtv = |idx: usize| D3D12_CPU_DESCRIPTOR_HANDLE { ptr: rtv_base + idx * t.rtv_inc };

            // 2. Pass 1 (Downsample full -> half)
            barrier(list, &t.half, ST_SRV, ST_RT);
            let half_rtv = rtv(0);
            list.OMSetRenderTargets(1, Some(&half_rtv), false, None);
            set_vp_scissor(list, t.half_size);
            list.SetPipelineState(&pipes.down);
            let p1 = [1.0f32 / shown[0] as f32, 1.0f32 / shown[1] as f32, 1.25f32, 0.0f32];
            list.SetGraphicsRoot32BitConstants(0, 4, p1.as_ptr().cast(), 0);
            list.SetGraphicsRootDescriptorTable(1, srv(0));
            list.DrawInstanced(3, 1, 0, 0);
            barrier(list, &t.half, ST_RT, ST_SRV);

            // 3. Pass 2 (Downsample half -> quarter)
            barrier(list, &t.quarter, ST_SRV, ST_RT);
            let q_rtv = rtv(1);
            list.OMSetRenderTargets(1, Some(&q_rtv), false, None);
            set_vp_scissor(list, t.quarter_size);
            let p2 = [1.0f32 / t.half_size[0] as f32, 1.0f32 / t.half_size[1] as f32, 1.5f32, 0.0f32];
            list.SetGraphicsRoot32BitConstants(0, 4, p2.as_ptr().cast(), 0);
            list.SetGraphicsRootDescriptorTable(1, srv(1));
            list.DrawInstanced(3, 1, 0, 0);
            barrier(list, &t.quarter, ST_RT, ST_SRV);

            // 4. Pass 3 (Upsample quarter -> half)
            barrier(list, &t.half, ST_SRV, ST_RT);
            list.OMSetRenderTargets(1, Some(&half_rtv), false, None);
            set_vp_scissor(list, t.half_size);
            list.SetPipelineState(&pipes.up);
            let p3 = [1.0f32 / t.quarter_size[0] as f32, 1.0f32 / t.quarter_size[1] as f32, 1.5f32, 0.0f32];
            list.SetGraphicsRoot32BitConstants(0, 4, p3.as_ptr().cast(), 0);
            list.SetGraphicsRootDescriptorTable(1, srv(2));
            list.DrawInstanced(3, 1, 0, 0);
            barrier(list, &t.half, ST_RT, ST_SRV);

            // 5. Pass 4 (Upsample half -> backbuffer, scissored strictly to each Pane's rectangle)
            list.OMSetRenderTargets(1, Some(&backbuffer_rtv), false, None);
            let vp = D3D12_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: shown[0] as f32,
                Height: shown[1] as f32,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            };
            list.RSSetViewports(&[vp]);
            let p4 = [1.0f32 / t.half_size[0] as f32, 1.0f32 / t.half_size[1] as f32, 1.25f32, 0.0f32];
            list.SetGraphicsRoot32BitConstants(0, 4, p4.as_ptr().cast(), 0);
            list.SetGraphicsRootDescriptorTable(1, srv(1));
            for pane in panes {
                let left = pane.at[0].min(shown[0]) as i32;
                let top = pane.at[1].min(shown[1]) as i32;
                let right = pane.at[0].saturating_add(pane.size[0]).min(shown[0]) as i32;
                let bottom = pane.at[1].saturating_add(pane.size[1]).min(shown[1]) as i32;
                if right > left && bottom > top {
                    list.RSSetScissorRects(&[RECT { left, top, right, bottom }]);
                    list.DrawInstanced(3, 1, 0, 0);
                }
            }
            // Restore full scissor for subsequent pane compositing.
            list.RSSetScissorRects(&[RECT { left: 0, top: 0, right: shown[0] as i32, bottom: shown[1] as i32 }]);
        }
        Ok(())
    }
}

unsafe fn set_vp_scissor(list: &ID3D12GraphicsCommandList7, size: [u32; 2]) {
    let vp = D3D12_VIEWPORT {
        TopLeftX: 0.0,
        TopLeftY: 0.0,
        Width: size[0] as f32,
        Height: size[1] as f32,
        MinDepth: 0.0,
        MaxDepth: 1.0,
    };
    let sc = RECT { left: 0, top: 0, right: size[0] as i32, bottom: size[1] as i32 };
    unsafe {
        list.RSSetViewports(&[vp]);
        list.RSSetScissorRects(&[sc]);
    }
}

/// Enhanced texture barrier matching `screen.rs::turn` so legacy and enhanced barriers are never mixed.
unsafe fn barrier(
    list: &ID3D12GraphicsCommandList7,
    res: &ID3D12Resource,
    (sync_before, access_before, layout_before): BarrierState,
    (sync_after, access_after, layout_after): BarrierState,
) {
    let one = [D3D12_TEXTURE_BARRIER {
        SyncBefore: sync_before,
        SyncAfter: sync_after,
        AccessBefore: access_before,
        AccessAfter: access_after,
        LayoutBefore: layout_before,
        LayoutAfter: layout_after,
        // SAFETY: borrowed pointer the barrier never releases.
        pResource: unsafe { std::mem::transmute_copy(res) },
        Subresources: D3D12_BARRIER_SUBRESOURCE_RANGE { IndexOrFirstMipLevel: u32::MAX, ..Default::default() },
        Flags: D3D12_TEXTURE_BARRIER_FLAG_NONE,
    }];
    let group = [D3D12_BARRIER_GROUP {
        Type: D3D12_BARRIER_TYPE_TEXTURE,
        NumBarriers: 1,
        Anonymous: D3D12_BARRIER_GROUP_0 { pTextureBarriers: one.as_ptr() },
    }];
    unsafe {
        list.Barrier(&group);
    }
}

fn create_pipelines(device: &ID3D12Device, format: DXGI_FORMAT) -> Result<Pipelines, String> {
    let range = D3D12_DESCRIPTOR_RANGE {
        RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
        NumDescriptors: 1,
        BaseShaderRegister: 0,
        RegisterSpace: 0,
        OffsetInDescriptorsFromTableStart: 0,
    };
    let params = [
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
            Anonymous: D3D12_ROOT_PARAMETER_0 {
                Constants: D3D12_ROOT_CONSTANTS { ShaderRegister: 0, RegisterSpace: 0, Num32BitValues: 4 },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
        },
        D3D12_ROOT_PARAMETER {
            ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
            Anonymous: D3D12_ROOT_PARAMETER_0 {
                DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE { NumDescriptorRanges: 1, pDescriptorRanges: &range },
            },
            ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
        },
    ];
    let sampler = D3D12_STATIC_SAMPLER_DESC {
        Filter: D3D12_FILTER_MIN_MAG_MIP_LINEAR,
        AddressU: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        AddressV: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        AddressW: D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        ComparisonFunc: D3D12_COMPARISON_FUNC_NEVER,
        ShaderRegister: 0,
        RegisterSpace: 0,
        ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
        MaxLOD: f32::MAX,
        ..Default::default()
    };
    let desc = D3D12_ROOT_SIGNATURE_DESC {
        NumParameters: params.len() as u32,
        pParameters: params.as_ptr(),
        NumStaticSamplers: 1,
        pStaticSamplers: &sampler,
        Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE,
    };
    let mut blob = None;
    let mut error = None;
    // SAFETY: valid root signature descriptor on stack.
    unsafe { D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, Some(&mut error)) }
        .map_err(err("glass root sig serialize"))?;
    let blob = blob.ok_or("glass root sig blob missing")?;
    let bytes = unsafe { std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize()) };
    let root: ID3D12RootSignature = unsafe { device.CreateRootSignature(0, bytes) }.map_err(err("glass root sig"))?;

    let make_pso = |ps: &[u8]| -> Result<ID3D12PipelineState, String> {
        let mut pso_desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
            pRootSignature: ManuallyDrop::new(Some(root.clone())),
            VS: D3D12_SHADER_BYTECODE { pShaderBytecode: VS_DXIL.as_ptr().cast(), BytecodeLength: VS_DXIL.len() },
            PS: D3D12_SHADER_BYTECODE { pShaderBytecode: ps.as_ptr().cast(), BytecodeLength: ps.len() },
            BlendState: D3D12_BLEND_DESC {
                RenderTarget: [
                    D3D12_RENDER_TARGET_BLEND_DESC {
                        RenderTargetWriteMask: D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8,
                        ..Default::default()
                    },
                    Default::default(), Default::default(), Default::default(),
                    Default::default(), Default::default(), Default::default(), Default::default(),
                ],
                ..Default::default()
            },
            SampleMask: u32::MAX,
            RasterizerState: D3D12_RASTERIZER_DESC {
                FillMode: D3D12_FILL_MODE_SOLID,
                CullMode: D3D12_CULL_MODE_NONE,
                ..Default::default()
            },
            PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
            NumRenderTargets: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            ..Default::default()
        };
        pso_desc.RTVFormats[0] = format;
        let pso = unsafe { device.CreateGraphicsPipelineState::<ID3D12PipelineState>(&pso_desc) };
        // SAFETY: drops the cloned reference taken above exactly once regardless of PSO success/failure.
        unsafe { ManuallyDrop::drop(&mut pso_desc.pRootSignature) };
        pso.map_err(err("glass pso"))
    };

    let down = make_pso(DOWN_DXIL)?;
    let up = make_pso(UP_DXIL)?;
    Ok(Pipelines { format, root, down, up })
}

fn create_targets(device: &ID3D12Device, format: DXGI_FORMAT, full_size: [u32; 2]) -> Result<Targets, String> {
    let device10: ID3D12Device10 = device.cast().map_err(err("glass device10"))?;
    let align = |n: u32| n.max(64).next_multiple_of(64);
    let half_size = [align(full_size[0] / 2), align(full_size[1] / 2)];
    let quarter_size = [align(full_size[0] / 4), align(full_size[1] / 4)];

    let heap_props = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let make_tex = |size: [u32; 2], flags: D3D12_RESOURCE_FLAGS| -> Result<ID3D12Resource, String> {
        let desc = D3D12_RESOURCE_DESC1 {
            Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
            Width: u64::from(size[0]),
            Height: size[1],
            DepthOrArraySize: 1,
            MipLevels: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
            Flags: flags,
            ..Default::default()
        };
        let mut out: Option<ID3D12Resource> = None;
        unsafe {
            device10.CreateCommittedResource3(
                &heap_props,
                D3D12_HEAP_FLAG_NONE,
                &desc,
                D3D12_BARRIER_LAYOUT_SHADER_RESOURCE,
                None,
                None,
                None,
                &mut out,
            )
        }
        .map_err(err("glass target"))?;
        out.ok_or_else(|| "glass target null".into())
    };

    let snap = make_tex(full_size, D3D12_RESOURCE_FLAG_NONE)?;
    let half = make_tex(half_size, D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET)?;
    let quarter = make_tex(quarter_size, D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET)?;

    let rtv_heap: ID3D12DescriptorHeap = unsafe {
        device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
            Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
            NumDescriptors: 2,
            Flags: D3D12_DESCRIPTOR_HEAP_FLAG_NONE,
            NodeMask: 0,
        })
    }
    .map_err(err("glass rtv heap"))?;
    let srv_heap: ID3D12DescriptorHeap = unsafe {
        device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
            Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
            NumDescriptors: 3,
            Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
            NodeMask: 0,
        })
    }
    .map_err(err("glass srv heap"))?;

    let rtv_inc = unsafe { device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV) } as usize;
    let srv_inc = unsafe { device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) } as usize;
    let rtv_base = unsafe { rtv_heap.GetCPUDescriptorHandleForHeapStart() }.ptr;
    let srv_base = unsafe { srv_heap.GetCPUDescriptorHandleForHeapStart() }.ptr;

    unsafe {
        device.CreateRenderTargetView(&half, None, D3D12_CPU_DESCRIPTOR_HANDLE { ptr: rtv_base });
        device.CreateRenderTargetView(&quarter, None, D3D12_CPU_DESCRIPTOR_HANDLE { ptr: rtv_base + rtv_inc });
        for (i, res) in [&snap, &half, &quarter].into_iter().enumerate() {
            let srv_desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: format,
                ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                    Texture2D: D3D12_TEX2D_SRV { MipLevels: 1, ..Default::default() },
                },
            };
            device.CreateShaderResourceView(res, Some(&srv_desc), D3D12_CPU_DESCRIPTOR_HANDLE { ptr: srv_base + i * srv_inc });
        }
    }

    Ok(Targets { format, full_size, half_size, quarter_size, snap, half, quarter, rtv_heap, srv_heap, rtv_inc, srv_inc })
}
