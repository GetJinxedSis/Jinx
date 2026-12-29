//! Real-time D3D12 Dual-Kawase backdrop blur & frosted glass compositor for overlays.
//!
//! Preserves the `overlay::record` contract: `back` enters and exits in
//! `D3D12_RESOURCE_STATE_COPY_DEST`. Intermediate targets are allocated lazily per
//! overlay slot and released automatically after 5 seconds with no overlays shown,
//! keeping idle gameplay VRAM at zero bytes.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::s;

use crate::host::{Host, transition};

const SOURCE: &str = r#"
Texture2D<float4> src_tex : register(t0);
ByteAddressBuffer picture : register(t1);
SamplerState lin_clamp : register(s0);

cbuffer Params : register(b0) {
    float2 uv_max;
    float2 texel_size;
    float2 uv_scale;
    float2 vis_origin;
    int left;
    int top;
    uint pitch;
    uint flags;
    uint wide;
    uint high;
    float paper_white;
    float fade_and_base;
};

static const float PQ_M1 = 0.1593017578125, PQ_M2 = 78.84375;
static const float PQ_C1 = 0.8359375, PQ_C2 = 18.8515625, PQ_C3 = 18.6875;
static const float3x3 BT709_TO_BT2020 = {
    0.6274039, 0.3292830, 0.0433131,
    0.0690973, 0.9195404, 0.0113623,
    0.0163914, 0.0880133, 0.8955953,
};

struct VsOut {
    float4 at : SV_Position;
    float2 uv : TEXCOORD0;
};

VsOut vs_quad(uint i : SV_VertexID) {
    VsOut o;
    o.uv = float2(float(i & 1), float(i >> 1)) * 2.0;
    o.at = float4(o.uv.x * 2.0 - 1.0, 1.0 - o.uv.y * 2.0, 0.0, 1.0);
    return o;
}

float4 ps_down(VsOut c) : SV_Target {
    float2 uv = clamp(c.uv, float2(0.0, 0.0), uv_max);
    float2 hp = texel_size;
    float3 sum = src_tex.SampleLevel(lin_clamp, uv, 0.0).rgb * 4.0;
    sum += src_tex.SampleLevel(lin_clamp, clamp(uv - hp, float2(0.0, 0.0), uv_max), 0.0).rgb;
    sum += src_tex.SampleLevel(lin_clamp, clamp(uv + hp, float2(0.0, 0.0), uv_max), 0.0).rgb;
    sum += src_tex.SampleLevel(lin_clamp, clamp(uv + float2(hp.x, -hp.y), float2(0.0, 0.0), uv_max), 0.0).rgb;
    sum += src_tex.SampleLevel(lin_clamp, clamp(uv + float2(-hp.x, hp.y), float2(0.0, 0.0), uv_max), 0.0).rgb;
    return float4(sum * 0.125, 1.0);
}

float4 ps_up(VsOut c) : SV_Target {
    float2 uv = clamp(c.uv, float2(0.0, 0.0), uv_max);
    float2 hp = texel_size * 0.5;
    float3 sum = 0.0;
    sum += src_tex.SampleLevel(lin_clamp, clamp(uv + float2(-hp.x * 2.0, 0.0), float2(0.0, 0.0), uv_max), 0.0).rgb;
    sum += src_tex.SampleLevel(lin_clamp, clamp(uv + float2(-hp.x, hp.y), float2(0.0, 0.0), uv_max), 0.0).rgb * 2.0;
    sum += src_tex.SampleLevel(lin_clamp, clamp(uv + float2(0.0, hp.y * 2.0), float2(0.0, 0.0), uv_max), 0.0).rgb;
    sum += src_tex.SampleLevel(lin_clamp, clamp(uv + float2(hp.x, hp.y), float2(0.0, 0.0), uv_max), 0.0).rgb * 2.0;
    sum += src_tex.SampleLevel(lin_clamp, clamp(uv + float2(hp.x * 2.0, 0.0), float2(0.0, 0.0), uv_max), 0.0).rgb;
    sum += src_tex.SampleLevel(lin_clamp, clamp(uv + float2(hp.x, -hp.y), float2(0.0, 0.0), uv_max), 0.0).rgb * 2.0;
    sum += src_tex.SampleLevel(lin_clamp, clamp(uv + float2(0.0, -hp.y * 2.0), float2(0.0, 0.0), uv_max), 0.0).rgb;
    sum += src_tex.SampleLevel(lin_clamp, clamp(uv + float2(-hp.x, -hp.y), float2(0.0, 0.0), uv_max), 0.0).rgb * 2.0;
    return float4(sum / 12.0, 1.0);
}

float4 ps_composite(VsOut v) : SV_Target {
    uint2 p = uint2(clamp(int2(v.at.xy) - int2(left, top), int2(0, 0), int2(wide, high) - 1));
    uint word = picture.Load(p.y * pitch + p.x * 4);
    float4 c = float4(word & 255, (word >> 8) & 255, (word >> 16) & 255, word >> 24) / 255.0;

    uint linear_light = flags & 1u;
    uint pq = flags & 2u;
    if (linear_light != 0u) {
        float3 lo = c.rgb / 12.92;
        float3 hi = pow(max((c.rgb + 0.055) / 1.055, 0.0), 2.4);
        c.rgb = lerp(hi, lo, step(c.rgb, 0.04045));
    }
    if (pq != 0u) {
        c.rgb = mul(BT709_TO_BT2020, pow(max(c.rgb, 0.0), 2.2)) * (paper_white / 10000.0);
        float3 q = pow(saturate(c.rgb), PQ_M1);
        c.rgb = pow((PQ_C1 + PQ_C2 * q) / (1.0 + PQ_C3 * q), PQ_M2);
    }

    float2 bg_uv = clamp((v.at.xy - vis_origin) * uv_scale, float2(0.0, 0.0), uv_max);
    float3 blurred_bg = src_tex.SampleLevel(lin_clamp, bg_uv, 0.0).rgb;

    float fade_alpha = f16tof32(asuint(fade_and_base) & 0xFFFFu);
    float glass_base_alpha = f16tof32(asuint(fade_and_base) >> 16);
    float mask = saturate(c.a / max(glass_base_alpha, 0.05));
    float tint_t = saturate(c.a / max(mask, 1e-4));
    float3 rgb = lerp(blurred_bg, c.rgb, tint_t);

    if (linear_light == 0u && pq == 0u) {
        float dither = (frac(sin(dot(v.at.xy, float2(12.9898, 78.233))) * 43758.5453) - 0.5) / 255.0;
        rgb = saturate(rgb + dither);
    } else {
        rgb = max(rgb, 0.0);
    }
    return float4(rgb, mask * fade_alpha);
}
"#;

/// SRV descriptor ring capacity (4 descriptors per overlay draw -> 16 frames with 4 active slots).
const SRV_SLOTS: u32 = 256;
/// RTV descriptor ring capacity (2 descriptors per overlay draw).
const RTV_SLOTS: u32 = 32;
/// Idle timeout before releasing cached blur render targets.
const IDLE_RELEASE_MS: u64 = 5_000;

struct GlassPass {
    root: ID3D12RootSignature,
    srv_heap: ID3D12DescriptorHeap,
    srv_cpu: usize,
    srv_gpu: u64,
    srv_step: u32,
    srv_next: AtomicU32,
    _rtv_heap: ID3D12DescriptorHeap,
    rtv_cpu: usize,
    rtv_step: u32,
    rtv_next: AtomicU32,
    vs: Vec<u8>,
    ps_down: Vec<u8>,
    ps_up: Vec<u8>,
    ps_comp: Vec<u8>,
    psos: Mutex<Vec<(i32, Option<FormatPipelines>)>>,
}

struct FormatPipelines {
    down: ID3D12PipelineState,
    up: ID3D12PipelineState,
    comp: ID3D12PipelineState,
}

impl Clone for FormatPipelines {
    fn clone(&self) -> Self {
        Self {
            down: self.down.clone(),
            up: self.up.clone(),
            comp: self.comp.clone(),
        }
    }
}

// SAFETY: D3D12 objects are free-threaded; descriptor rings only advance monotonically.
unsafe impl Send for GlassPass {}
// SAFETY: as above.
unsafe impl Sync for GlassPass {}

struct GlassTargets {
    format: DXGI_FORMAT,
    blur_format: DXGI_FORMAT,
    alloc_w: u32,
    alloc_h: u32,
    mip1_w: u32,
    mip1_h: u32,
    mip2_w: u32,
    mip2_h: u32,
    /// Resting state: `D3D12_RESOURCE_STATE_COPY_DEST`.
    src: ID3D12Resource,
    /// Resting state: `D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE`.
    mip1: ID3D12Resource,
    /// Resting state: `D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE`.
    mip2: ID3D12Resource,
}

static TARGETS: [Mutex<Option<GlassTargets>>; 4] = [const { Mutex::new(None) }; 4];
static HAS_TARGETS: AtomicBool = AtomicBool::new(false);
static LAST_USED_MS: AtomicU64 = AtomicU64::new(0);
static START: OnceLock<Instant> = OnceLock::new();

fn now_ms() -> u64 {
    START.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

/// Drops all cached blur targets if no overlay has used them for > 5 seconds.
pub(super) fn release_if_idle() {
    if !HAS_TARGETS.load(Ordering::Relaxed) {
        return;
    }
    let last = LAST_USED_MS.load(Ordering::Relaxed);
    if now_ms().saturating_sub(last) <= IDLE_RELEASE_MS {
        return;
    }
    let mut any_left = false;
    for slot in &TARGETS {
        if let Ok(mut guard) = slot.try_lock() {
            *guard = None;
        } else {
            any_left = true;
        }
    }
    if !any_left {
        HAS_TARGETS.store(false, Ordering::Release);
    }
}

fn takes(format: DXGI_FORMAT) -> bool {
    [
        DXGI_FORMAT_R8G8B8A8_UNORM,
        DXGI_FORMAT_B8G8R8A8_UNORM,
        DXGI_FORMAT_R10G10B10A2_UNORM,
        DXGI_FORMAT_R16G16B16A16_FLOAT,
    ]
    .contains(&format)
}

fn blur_format_for(back: DXGI_FORMAT) -> DXGI_FORMAT {
    if back == DXGI_FORMAT_R16G16B16A16_FLOAT {
        DXGI_FORMAT_R16G16B16A16_FLOAT
    } else if back == DXGI_FORMAT_R10G10B10A2_UNORM {
        DXGI_FORMAT_R10G10B10A2_UNORM
    } else {
        DXGI_FORMAT_R8G8B8A8_UNORM
    }
}

fn pass(host: &Host) -> Option<&'static GlassPass> {
    static PASS: OnceLock<Option<GlassPass>> = OnceLock::new();
    PASS.get_or_init(|| match GlassPass::new(&host.device) {
        Ok(p) => Some(p),
        Err(e) => {
            tracing::warn!(error = %e, "overlay glass: blur pass unavailable, falling back to blend");
            None
        }
    })
    .as_ref()
}

impl GlassPass {
    fn new(device: &ID3D12Device) -> windows::core::Result<Self> {
        let range = D3D12_DESCRIPTOR_RANGE {
            RangeType: D3D12_DESCRIPTOR_RANGE_TYPE_SRV,
            NumDescriptors: 1,
            BaseShaderRegister: 0,
            RegisterSpace: 0,
            OffsetInDescriptorsFromTableStart: D3D12_DESCRIPTOR_RANGE_OFFSET_APPEND,
        };
        let params = [
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,
                Anonymous: D3D12_ROOT_PARAMETER_0 {
                    Constants: D3D12_ROOT_CONSTANTS {
                        ShaderRegister: 0,
                        RegisterSpace: 0,
                        Num32BitValues: 16,
                    },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
            },
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
                Anonymous: D3D12_ROOT_PARAMETER_0 {
                    DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                        NumDescriptorRanges: 1,
                        pDescriptorRanges: &range,
                    },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
            },
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_SRV,
                Anonymous: D3D12_ROOT_PARAMETER_0 {
                    Descriptor: D3D12_ROOT_DESCRIPTOR {
                        ShaderRegister: 1,
                        RegisterSpace: 0,
                    },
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
            MaxLOD: f32::MAX,
            ShaderRegister: 0,
            RegisterSpace: 0,
            ShaderVisibility: D3D12_SHADER_VISIBILITY_PIXEL,
            ..Default::default()
        };
        let rs_desc = D3D12_ROOT_SIGNATURE_DESC {
            NumParameters: params.len() as u32,
            pParameters: params.as_ptr(),
            NumStaticSamplers: 1,
            pStaticSamplers: &sampler,
            Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE,
        };
        let vs = crate::host::compile(SOURCE, s!("vs_quad"), s!("vs_5_1"))?;
        let ps_down = crate::host::compile(SOURCE, s!("ps_down"), s!("ps_5_1"))?;
        let ps_up = crate::host::compile(SOURCE, s!("ps_up"), s!("ps_5_1"))?;
        let ps_comp = crate::host::compile(SOURCE, s!("ps_composite"), s!("ps_5_1"))?;
        // SAFETY: descriptors and shader bytecode stay valid for the duration of the calls.
        unsafe {
            let mut blob: Option<windows::Win32::Graphics::Direct3D::ID3DBlob> = None;
            D3D12SerializeRootSignature(&rs_desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, None)?;
            let blob = blob.ok_or_else(windows::core::Error::empty)?;
            let bytes = std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize());
            let root: ID3D12RootSignature = device.CreateRootSignature(0, bytes)?;
            let srv_heap: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,
                NumDescriptors: SRV_SLOTS,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                NodeMask: 0,
            })?;
            let rtv_heap: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV,
                NumDescriptors: RTV_SLOTS,
                Flags: D3D12_DESCRIPTOR_HEAP_FLAG_NONE,
                NodeMask: 0,
            })?;
            Ok(Self {
                root,
                srv_cpu: srv_heap.GetCPUDescriptorHandleForHeapStart().ptr,
                srv_gpu: srv_heap.GetGPUDescriptorHandleForHeapStart().ptr,
                srv_step: device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV),
                srv_heap,
                srv_next: AtomicU32::new(0),
                rtv_cpu: rtv_heap.GetCPUDescriptorHandleForHeapStart().ptr,
                rtv_step: device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV),
                _rtv_heap: rtv_heap,
                rtv_next: AtomicU32::new(0),
                vs,
                ps_down,
                ps_up,
                ps_comp,
                psos: Mutex::default(),
            })
        }
    }

    fn pipelines(&self, device: &ID3D12Device, back_format: DXGI_FORMAT) -> Option<FormatPipelines> {
        let mut psos = self.psos.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, found)) = psos.iter().find(|m| m.0 == back_format.0) {
            return found.clone();
        }
        let blur_fmt = blur_format_for(back_format);
        let built = (|| -> windows::core::Result<FormatPipelines> {
            let down = self.make_pso(device, &self.ps_down, blur_fmt, false)?;
            let up = self.make_pso(device, &self.ps_up, blur_fmt, false)?;
            let comp = self.make_pso(device, &self.ps_comp, back_format, true)?;
            Ok(FormatPipelines { down, up, comp })
        })()
        .inspect_err(|e| tracing::warn!(error = %e, format = back_format.0, "overlay glass: PSO creation failed"))
        .ok();
        psos.push((back_format.0, built.clone()));
        built
    }

    fn make_pso(
        &self,
        device: &ID3D12Device,
        ps: &[u8],
        format: DXGI_FORMAT,
        alpha_blend: bool,
    ) -> windows::core::Result<ID3D12PipelineState> {
        let code = |b: &[u8]| D3D12_SHADER_BYTECODE { pShaderBytecode: b.as_ptr().cast(), BytecodeLength: b.len() };
        let mut blend = D3D12_BLEND_DESC::default();
        blend.RenderTarget[0] = if alpha_blend {
            D3D12_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D12_BLEND_SRC_ALPHA,
                DestBlend: D3D12_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D12_BLEND_OP_ADD,
                SrcBlendAlpha: D3D12_BLEND_ZERO,
                DestBlendAlpha: D3D12_BLEND_ONE,
                BlendOpAlpha: D3D12_BLEND_OP_ADD,
                RenderTargetWriteMask: 0x7,
                ..Default::default()
            }
        } else {
            D3D12_RENDER_TARGET_BLEND_DESC {
                RenderTargetWriteMask: D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8,
                ..Default::default()
            }
        };
        let mut formats = [DXGI_FORMAT(0); 8];
        formats[0] = format;
        // SAFETY: `desc` points at live bytecode and root signature for the duration of the call.
        unsafe {
            let desc = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
                pRootSignature: std::mem::transmute_copy(&self.root),
                VS: code(&self.vs),
                PS: code(ps),
                BlendState: blend,
                SampleMask: u32::MAX,
                RasterizerState: D3D12_RASTERIZER_DESC {
                    FillMode: D3D12_FILL_MODE_SOLID,
                    CullMode: D3D12_CULL_MODE_NONE,
                    DepthClipEnable: true.into(),
                    ..Default::default()
                },
                PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
                NumRenderTargets: 1,
                RTVFormats: formats,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                ..Default::default()
            };
            device.CreateGraphicsPipelineState(&desc)
        }
    }

    fn alloc_srv(&self, device: &ID3D12Device, res: &ID3D12Resource, format: DXGI_FORMAT) -> D3D12_GPU_DESCRIPTOR_HANDLE {
        let idx = self.srv_next.fetch_add(1, Ordering::Relaxed) % SRV_SLOTS;
        let cpu = D3D12_CPU_DESCRIPTOR_HANDLE { ptr: self.srv_cpu + (idx * self.srv_step) as usize };
        let gpu = D3D12_GPU_DESCRIPTOR_HANDLE { ptr: self.srv_gpu + u64::from(idx * self.srv_step) };
        let desc = D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: format,
            ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture2D: D3D12_TEX2D_SRV {
                    MipLevels: 1,
                    ..Default::default()
                },
            },
        };
        // SAFETY: `cpu` points to a valid slot inside our SRV heap.
        unsafe { device.CreateShaderResourceView(res, Some(&desc), cpu) };
        gpu
    }

    fn alloc_rtv(&self, device: &ID3D12Device, res: &ID3D12Resource, format: DXGI_FORMAT) -> D3D12_CPU_DESCRIPTOR_HANDLE {
        let idx = self.rtv_next.fetch_add(1, Ordering::Relaxed) % RTV_SLOTS;
        let cpu = D3D12_CPU_DESCRIPTOR_HANDLE { ptr: self.rtv_cpu + (idx * self.rtv_step) as usize };
        let desc = D3D12_RENDER_TARGET_VIEW_DESC {
            Format: format,
            ViewDimension: D3D12_RTV_DIMENSION_TEXTURE2D,
            Anonymous: D3D12_RENDER_TARGET_VIEW_DESC_0 {
                Texture2D: D3D12_TEX2D_RTV::default(),
            },
        };
        // SAFETY: `cpu` points to a valid slot inside our RTV heap.
        unsafe { device.CreateRenderTargetView(res, Some(&desc), cpu) };
        cpu
    }
}

fn create_tex(
    device: &ID3D12Device,
    w: u32,
    h: u32,
    format: DXGI_FORMAT,
    flags: D3D12_RESOURCE_FLAGS,
    initial_state: D3D12_RESOURCE_STATES,
) -> Option<ID3D12Resource> {
    let heap = D3D12_HEAP_PROPERTIES {
        Type: D3D12_HEAP_TYPE_DEFAULT,
        ..Default::default()
    };
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: u64::from(w),
        Height: h,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Layout: D3D12_TEXTURE_LAYOUT_UNKNOWN,
        Flags: flags,
        ..Default::default()
    };
    let mut res: Option<ID3D12Resource> = None;
    // SAFETY: valid default heap description and output pointer.
    unsafe { device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, initial_state, None, &mut res) }.ok()?;
    res
}

fn ensure_targets<'a>(
    slot: &'a mut Option<GlassTargets>,
    device: &ID3D12Device,
    format: DXGI_FORMAT,
    req_w: u32,
    req_h: u32,
    screen_w: u32,
    screen_h: u32,
) -> Option<&'a GlassTargets> {
    let need_alloc = match slot.as_ref() {
        Some(t) => t.format != format || t.alloc_w < req_w || t.alloc_h < req_h,
        None => true,
    };
    if need_alloc {
        let alloc_w = req_w.next_multiple_of(64).min(screen_w).max(1);
        let alloc_h = req_h.next_multiple_of(64).min(screen_h).max(1);
        let mip1_w = (alloc_w / 2).max(1);
        let mip1_h = (alloc_h / 2).max(1);
        let mip2_w = (alloc_w / 4).max(1);
        let mip2_h = (alloc_h / 4).max(1);
        let blur_format = blur_format_for(format);
        let src = create_tex(device, alloc_w, alloc_h, format, D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_COPY_DEST)?;
        let mip1 = create_tex(
            device,
            mip1_w,
            mip1_h,
            blur_format,
            D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
            D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
        )?;
        let mip2 = create_tex(
            device,
            mip2_w,
            mip2_h,
            blur_format,
            D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
            D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
        )?;
        *slot = Some(GlassTargets {
            format,
            blur_format,
            alloc_w,
            alloc_h,
            mip1_w,
            mip1_h,
            mip2_w,
            mip2_h,
            src,
            mip1,
            mip2,
        });
        HAS_TARGETS.store(true, Ordering::Release);
    }
    slot.as_ref()
}

/// Converts an `f32` in `[0, 1]` to IEEE 754 binary16 bits.
#[inline]
fn f32_to_f16(v: f32) -> u16 {
    let v = v.clamp(0.0, 1.0);
    if v == 0.0 {
        return 0;
    }
    let bits = v.to_bits();
    let exp = ((bits >> 23) & 0xFF) as i32 - 127 + 15;
    if exp <= 0 {
        return 0;
    }
    if exp >= 31 {
        return 0x7C00;
    }
    ((exp as u16) << 10) | ((bits >> 13) & 0x3FF) as u16
}

fn viewport(w: u32, h: u32) -> D3D12_VIEWPORT {
    D3D12_VIEWPORT {
        TopLeftX: 0.0,
        TopLeftY: 0.0,
        Width: w as f32,
        Height: h as f32,
        MinDepth: 0.0,
        MaxDepth: 1.0,
    }
}

fn scissor(w: u32, h: u32) -> RECT {
    RECT {
        left: 0,
        top: 0,
        right: w as i32,
        bottom: h as i32,
    }
}

/// Composites `picture` over a Dual-Kawase frosted blur of `back`.
///
/// `back` must enter in `D3D12_RESOURCE_STATE_COPY_DEST` and is guaranteed to exit in
/// `D3D12_RESOURCE_STATE_COPY_DEST`. Returns the cloned intermediate resources so the
/// caller keeps them alive until the GPU finishes executing `list`.
/// Returns `None` if the glass pass cannot run so the caller can fall back to `blend::draw`.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    host: &Host,
    list: &ID3D12GraphicsCommandList,
    back: &ID3D12Resource,
    format: DXGI_FORMAT,
    (width, height): (u32, u32),
    picture: &ID3D12Resource,
    pitch: u32,
    at: (i32, u32),
    size: (u32, u32),
    place_idx: usize,
    fade_alpha: f32,
    glass_base_alpha: f32,
) -> Option<Vec<ID3D12Resource>> {
    if !takes(format) || width == 0 || height == 0 || size.0 == 0 || size.1 == 0 {
        return None;
    }
    let vis_x0 = at.0.clamp(0, width as i32) as u32;
    let vis_y0 = at.1.min(height);
    let vis_x1 = (at.0.saturating_add(size.0 as i32)).clamp(0, width as i32) as u32;
    let vis_y1 = at.1.saturating_add(size.1).min(height);
    let vis_w = vis_x1.saturating_sub(vis_x0);
    let vis_h = vis_y1.saturating_sub(vis_y0);
    if vis_w == 0 || vis_h == 0 {
        return Some(Vec::new());
    }

    let pass = pass(host)?;
    let psos = pass.pipelines(&host.device, format)?;
    LAST_USED_MS.store(now_ms(), Ordering::Relaxed);

    let mut slot = TARGETS[place_idx.min(3)].lock().unwrap_or_else(|e| e.into_inner());
    let req_w = size.0.min(width);
    let req_h = size.1.min(height);
    let t = ensure_targets(&mut slot, &host.device, format, req_w, req_h, width, height)?;

    let src_srv = pass.alloc_srv(&host.device, &t.src, t.format);
    let mip1_srv_down = pass.alloc_srv(&host.device, &t.mip1, t.blur_format);
    let mip2_srv_up = pass.alloc_srv(&host.device, &t.mip2, t.blur_format);
    let mip1_srv_comp = pass.alloc_srv(&host.device, &t.mip1, t.blur_format);
    let mip1_rtv = pass.alloc_rtv(&host.device, &t.mip1, t.blur_format);
    let mip2_rtv = pass.alloc_rtv(&host.device, &t.mip2, t.blur_format);
    let back_rtv = host.rtv(0, Some(back), None);

    let src_uv_max = [
        ((vis_w as f32 - 0.5).max(0.5) / t.alloc_w as f32).min(1.0),
        ((vis_h as f32 - 0.5).max(0.5) / t.alloc_h as f32).min(1.0),
    ];
    let mip1_active_w = vis_w.div_ceil(2).clamp(1, t.mip1_w);
    let mip1_active_h = vis_h.div_ceil(2).clamp(1, t.mip1_h);
    let mip1_uv_max = [
        ((mip1_active_w as f32 - 0.5).max(0.5) / t.mip1_w as f32).min(1.0),
        ((mip1_active_h as f32 - 0.5).max(0.5) / t.mip1_h as f32).min(1.0),
    ];
    let mip2_active_w = vis_w.div_ceil(4).clamp(1, t.mip2_w);
    let mip2_active_h = vis_h.div_ceil(4).clamp(1, t.mip2_h);
    let mip2_uv_max = [
        ((mip2_active_w as f32 - 0.5).max(0.5) / t.mip2_w as f32).min(1.0),
        ((mip2_active_h as f32 - 0.5).max(0.5) / t.mip2_h as f32).min(1.0),
    ];

    let linear = u32::from(format == DXGI_FORMAT_R16G16B16A16_FLOAT);
    let pq = u32::from(format == DXGI_FORMAT_R10G10B10A2_UNORM && crate::hdr::hdr_active());
    let flags = linear | (pq << 1);
    let fade_and_base = u32::from(f32_to_f16(fade_alpha)) | (u32::from(f32_to_f16(glass_base_alpha)) << 16);

    let pack = |uv_max: [f32; 2], texel: [f32; 2], uv_scale: [f32; 2]| -> [u32; 16] {
        [
            uv_max[0].to_bits(),
            uv_max[1].to_bits(),
            texel[0].to_bits(),
            texel[1].to_bits(),
            uv_scale[0].to_bits(),
            uv_scale[1].to_bits(),
            (vis_x0 as f32).to_bits(),
            (vis_y0 as f32).to_bits(),
            at.0 as u32,
            at.1,
            pitch,
            flags,
            size.0.max(1),
            size.1.max(1),
            crate::hdr::paper_white().to_bits(),
            fade_and_base,
        ]
    };

    let c_down1 = pack(src_uv_max, [1.0 / t.alloc_w as f32, 1.0 / t.alloc_h as f32], [1.0, 1.0]);
    let c_down2 = pack(mip1_uv_max, [1.0 / t.mip1_w as f32, 1.0 / t.mip1_h as f32], [1.0, 1.0]);
    let c_up1 = pack(mip2_uv_max, [1.0 / t.mip2_w as f32, 1.0 / t.mip2_h as f32], [1.0, 1.0]);
    let c_comp = pack(mip1_uv_max, [0.0, 0.0], [1.0 / t.alloc_w as f32, 1.0 / t.alloc_h as f32]);

    let src_box = D3D12_BOX {
        left: vis_x0,
        top: vis_y0,
        front: 0,
        right: vis_x1,
        bottom: vis_y1,
        back: 1,
    };
    let copy_from = D3D12_TEXTURE_COPY_LOCATION {
        // SAFETY: borrowed COM pointer not released by this struct.
        pResource: unsafe { std::mem::transmute_copy(back) },
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    };
    let copy_to = D3D12_TEXTURE_COPY_LOCATION {
        // SAFETY: as above.
        pResource: unsafe { std::mem::transmute_copy(&t.src) },
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    };
    let vis_rect = RECT {
        left: vis_x0 as i32,
        top: vis_y0 as i32,
        right: vis_x1 as i32,
        bottom: vis_y1 as i32,
    };

    // SAFETY: open command list; all resources, heaps, and pipelines are live and retained.
    unsafe {
        // 1. Copy visible backdrop region from back -> src.
        list.ResourceBarrier(&[transition(back, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_COPY_SOURCE)]);
        list.CopyTextureRegion(&copy_to, 0, 0, 0, &copy_from, Some(&src_box));

        // 2. Bind root signature, descriptor heap, and primitive topology.
        list.ResourceBarrier(&[
            transition(back, D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_RENDER_TARGET),
            transition(&t.src, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE),
            transition(&t.mip1, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_RENDER_TARGET),
        ]);
        list.SetDescriptorHeaps(&[Some(pass.srv_heap.clone())]);
        list.SetGraphicsRootSignature(&pass.root);
        list.IASetPrimitiveTopology(windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY(4));

        // 3. Downsample src -> mip1.
        list.SetPipelineState(&psos.down);
        list.SetGraphicsRoot32BitConstants(0, 16, c_down1.as_ptr().cast(), 0);
        list.SetGraphicsRootDescriptorTable(1, src_srv);
        list.OMSetRenderTargets(1, Some(&mip1_rtv), false, None);
        list.RSSetViewports(&[viewport(t.mip1_w, t.mip1_h)]);
        list.RSSetScissorRects(&[scissor(mip1_active_w, mip1_active_h)]);
        list.DrawInstanced(3, 1, 0, 0);

        // 4. Downsample mip1 -> mip2.
        list.ResourceBarrier(&[
            transition(&t.mip1, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE),
            transition(&t.mip2, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_RENDER_TARGET),
        ]);
        list.SetGraphicsRoot32BitConstants(0, 16, c_down2.as_ptr().cast(), 0);
        list.SetGraphicsRootDescriptorTable(1, mip1_srv_down);
        list.OMSetRenderTargets(1, Some(&mip2_rtv), false, None);
        list.RSSetViewports(&[viewport(t.mip2_w, t.mip2_h)]);
        list.RSSetScissorRects(&[scissor(mip2_active_w, mip2_active_h)]);
        list.DrawInstanced(3, 1, 0, 0);

        // 5. Upsample mip2 -> mip1.
        list.ResourceBarrier(&[
            transition(&t.mip2, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE),
            transition(&t.mip1, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_RENDER_TARGET),
        ]);
        list.SetPipelineState(&psos.up);
        list.SetGraphicsRoot32BitConstants(0, 16, c_up1.as_ptr().cast(), 0);
        list.SetGraphicsRootDescriptorTable(1, mip2_srv_up);
        list.OMSetRenderTargets(1, Some(&mip1_rtv), false, None);
        list.RSSetViewports(&[viewport(t.mip1_w, t.mip1_h)]);
        list.RSSetScissorRects(&[scissor(mip1_active_w, mip1_active_h)]);
        list.DrawInstanced(3, 1, 0, 0);

        // 6. Composite blurred backdrop + UI bitmap -> back.
        list.ResourceBarrier(&[
            transition(&t.mip1, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE),
        ]);
        list.SetPipelineState(&psos.comp);
        list.SetGraphicsRoot32BitConstants(0, 16, c_comp.as_ptr().cast(), 0);
        list.SetGraphicsRootDescriptorTable(1, mip1_srv_comp);
        list.SetGraphicsRootShaderResourceView(2, picture.GetGPUVirtualAddress());
        list.OMSetRenderTargets(1, Some(&back_rtv), false, None);
        list.RSSetViewports(&[viewport(width, height)]);
        list.RSSetScissorRects(&[vis_rect]);
        list.DrawInstanced(3, 1, 0, 0);

        // 7. Restore canonical resting states (`back` and `src` in COPY_DEST).
        list.ResourceBarrier(&[
            transition(back, D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_COPY_DEST),
            transition(&t.src, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_COPY_DEST),
        ]);
    }

    Some(vec![t.src.clone(), t.mip1.clone(), t.mip2.clone()])
}
