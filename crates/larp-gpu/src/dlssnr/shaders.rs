//! Compute shaders (`cs_5_1`) for DLSS 5 Neural Rendering preparation and
//! presentation resolve:
//! - `PASS 0` (`prep`): converts any display-encoded SDR swap-chain format
//!   (`R8G8B8A8_UNORM`, `B8G8R8A8_UNORM`, `R10G10B10A2_UNORM`,
//!   `R16G16B16A16_FLOAT`) into finite `[0, 1]` SDR for `DLSSNR.Color`, and
//!   optionally fills `DLSSNR.ControlMask`.
//! - `PASS 1` (`resolve`): composes `DLSSNR.Output` back with `direct`,
//!   `mix`, or luminance-`ratio` blending, preserves alpha, re-composites the
//!   untouched HUD delta `(shown - bare)` in single-plane mode (matching
//!   `mvfg.hlsl` `PASS 7`), and renders an optional live split-screen A/B
//!   divider (`compare_split > 0`).

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

const TABLE: u32 = 8; // t0..t3 (4 SRVs), u0..u3 (4 UAVs)
const SRVS: u32 = 4;
const TABLES: u32 = 64;
const CONSTANTS: u32 = 16;

const PASS_PREP: usize = 0;
const PASS_RESOLVE: usize = 1;
const PASSES: usize = 2;

const FLAG_WRITE_MASK: u32 = 1;
const FLAG_HAS_HUD_OVERLAY: u32 = 2;
const FLAG_MEASURE_DELTA: u32 = 4;

const SOURCE: &str = r#"
Texture2D<float4> srcBare : register(t0);
Texture2D<float4> srcNr   : register(t1);
Texture2D<float4> srcHud  : register(t2);
Texture2D<float4> srcPad  : register(t3);

RWTexture2D<float4> dst0 : register(u0);
RWTexture2D<float4> dst1 : register(u1);
RWTexture2D<float4> dst2 : register(u2);
RWByteAddressBuffer deltaBuf : register(u3);

cbuffer Params : register(b0) {
    uint width;
    uint height;
    uint blend_mode;     // 0 = direct, 1 = mix, 2 = ratio
    uint flags;          // bit 0: write control mask; bit 1: re-composite HUD into dst1
    float mix_amount;
    float split_x;       // 0 = off, >0 = pixel x of A/B split (left=orig, right=NR)
    float hud_delta_gain;
    float mask_r;
    float mask_g;
    float mask_b;
    float pad0;
    float pad1;
    float pad2;
    float pad3;
    float pad4;
    float pad5;
};

float3 sanitize_sdr(float3 c) {
    return saturate(isfinite(c) ? c : float3(0.0, 0.0, 0.0));
}

float luma709(float3 c) {
    return dot(c, float3(0.2126, 0.7152, 0.0722));
}

#if PASS == 0
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (id.x == 0u && id.y == 0u && (flags & 4u) != 0u) {
        deltaBuf.Store2(0u, uint2(0u, 0u));
    }
    if (id.x >= width || id.y >= height) return;
    int2 p = int2(id.xy);
    float4 c = srcBare.Load(int3(p, 0));
    dst0[p] = float4(sanitize_sdr(c.rgb), 1.0);
    if ((flags & 1u) != 0u) {
        dst1[p] = float4(mask_r, mask_g, mask_b, 1.0);
    }
}
#elif PASS == 1
[numthreads(8, 8, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= width || id.y >= height) return;
    int2 p = int2(id.xy);
    float4 orig = srcBare.Load(int3(p, 0));
    float3 orig_rgb = sanitize_sdr(orig.rgb);
    float3 nr_rgb = sanitize_sdr(srcNr.Load(int3(p, 0)).rgb);

    // Sparse 16x16 grid mean-absolute-difference meter (~0.002ms) proving whether
    // DLSS-NR actually modified pixels vs passthrough.
    if ((flags & 4u) != 0u && ((id.x | id.y) & 15u) == 0u) {
        float3 ad = abs(nr_rgb - orig_rgb);
        uint q = uint(round(((ad.r + ad.g + ad.b) * (1.0 / 3.0)) * 4096.0));
        uint ignored = 0u;
        deltaBuf.InterlockedAdd(0u, q, ignored);
        deltaBuf.InterlockedAdd(4u, 1u, ignored);
    }

    float3 composed = nr_rgb;
    if (blend_mode == 1u) {
        composed = lerp(orig_rgb, nr_rgb, saturate(mix_amount));
    } else if (blend_mode == 2u) {
        // Luminance-ratio composition with chroma transfer: preserves highlight roll-off.
        float lo = max(luma709(orig_rgb), 1e-4);
        float ln = max(luma709(nr_rgb), 1e-4);
        float ratio = clamp(ln / lo, 0.25, 4.0);
        float3 scaled = saturate(orig_rgb * ratio);
        float3 nr_chroma = nr_rgb - ln;
        float3 combined = saturate(scaled + nr_chroma * 0.5);
        composed = lerp(orig_rgb, combined, saturate(mix_amount));
    }

    bool left_side = (split_x > 0.5) && (float(p.x) < split_x);
    bool on_divider = (split_x > 0.5) && (abs(float(p.x) - split_x) < 1.25);

    float3 bare_final = left_side ? orig_rgb : composed;
    if (on_divider) {
        bare_final = float3(1.0, 0.25, 0.85);
    }
    dst0[p] = float4(bare_final, orig.a);

    if ((flags & 2u) != 0u) {
        float4 shown = srcHud.Load(int3(p, 0));
        float3 d = abs(shown.rgb - orig.rgb);
        float w = saturate(max(d.r, max(d.g, d.b)) * hud_delta_gain);
        float4 with_hud = float4(bare_final, shown.a);
        if (w > 0.0 && !on_divider) {
            with_hud = lerp(with_hud, shown, w);
        }
        dst1[p] = with_hud;
    }
}
#endif
"#;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Constants {
    width: u32,
    height: u32,
    blend_mode: u32,
    flags: u32,
    mix_amount: f32,
    split_x: f32,
    hud_delta_gain: f32,
    mask_r: f32,
    mask_g: f32,
    mask_b: f32,
    pad: [f32; 6],
}
const _: () = assert!(size_of::<Constants>() == CONSTANTS as usize * 4);

pub(crate) struct Shared {
    root: ID3D12RootSignature,
    pipelines: [ID3D12PipelineState; PASSES],
    views: ID3D12DescriptorHeap,
    cpu: usize,
    gpu: u64,
    step: u32,
    next: AtomicU32,
}

// SAFETY: D3D12 objects are free-threaded; descriptor ring advances atomically.
unsafe impl Send for Shared {}
unsafe impl Sync for Shared {}

pub(crate) fn shared(device: &ID3D12Device) -> Result<&'static Shared, String> {
    static SHARED: OnceLock<Result<Shared, String>> = OnceLock::new();
    SHARED
        .get_or_init(|| Shared::new(device))
        .as_ref()
        .map_err(Clone::clone)
}

impl Shared {
    fn new(device: &ID3D12Device) -> Result<Self, String> {
        let range = |kind, count, at| D3D12_DESCRIPTOR_RANGE {
            RangeType: kind,
            NumDescriptors: count,
            BaseShaderRegister: 0,
            RegisterSpace: 0,
            OffsetInDescriptorsFromTableStart: at,
        };
        let ranges = [
            range(D3D12_DESCRIPTOR_RANGE_TYPE_SRV, SRVS, 0),
            range(D3D12_DESCRIPTOR_RANGE_TYPE_UAV, TABLE - SRVS, SRVS),
        ];
        let params = [
            crate::host::root_param_constants(0, CONSTANTS),
            D3D12_ROOT_PARAMETER {
                ParameterType: D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,
                Anonymous: D3D12_ROOT_PARAMETER_0 {
                    DescriptorTable: D3D12_ROOT_DESCRIPTOR_TABLE {
                        NumDescriptorRanges: ranges.len() as u32,
                        pDescriptorRanges: ranges.as_ptr(),
                    },
                },
                ShaderVisibility: D3D12_SHADER_VISIBILITY_ALL,
            },
        ];
        let desc = D3D12_ROOT_SIGNATURE_DESC {
            NumParameters: params.len() as u32,
            pParameters: params.as_ptr(),
            NumStaticSamplers: 0,
            pStaticSamplers: std::ptr::null(),
            Flags: D3D12_ROOT_SIGNATURE_FLAG_NONE,
        };
        let kind = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        // SAFETY: live root-sig description and device.
        let (root, views) = unsafe {
            let mut blob: Option<windows::Win32::Graphics::Direct3D::ID3DBlob> = None;
            D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &mut blob, None)
                .map_err(|e| format!("dlssnr root signature serialize failed ({e})"))?;
            let blob = blob.ok_or("dlssnr root signature returned no blob")?;
            let bytes = std::slice::from_raw_parts(
                blob.GetBufferPointer().cast::<u8>(),
                blob.GetBufferSize(),
            );
            let root: ID3D12RootSignature = device
                .CreateRootSignature(0, bytes)
                .map_err(|e| format!("dlssnr CreateRootSignature failed ({e})"))?;
            let views: ID3D12DescriptorHeap = device
                .CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
                    Type: kind,
                    NumDescriptors: TABLE * TABLES,
                    Flags: D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,
                    NodeMask: 0,
                })
                .map_err(|e| format!("dlssnr descriptor heap failed ({e})"))?;
            (root, views)
        };

        let mut built = Vec::with_capacity(PASSES);
        for pass in 0..PASSES {
            let code = compile_pass(pass)?;
            // SAFETY: live root signature and compiled DXBC bytecode.
            let pso = unsafe {
                device.CreateComputePipelineState(&D3D12_COMPUTE_PIPELINE_STATE_DESC {
                    pRootSignature: std::mem::transmute_copy(&root),
                    CS: D3D12_SHADER_BYTECODE {
                        pShaderBytecode: code.as_ptr().cast(),
                        BytecodeLength: code.len(),
                    },
                    ..Default::default()
                })
            }
            .map_err(|e| format!("dlssnr compute PSO pass {pass} failed ({e})"))?;
            built.push(pso);
        }
        let pipelines: [ID3D12PipelineState; PASSES] =
            built.try_into().map_err(|_| "dlssnr PSO count mismatch")?;
        // SAFETY: live heap and device.
        unsafe {
            Ok(Self {
                cpu: views.GetCPUDescriptorHandleForHeapStart().ptr,
                gpu: views.GetGPUDescriptorHandleForHeapStart().ptr,
                step: device.GetDescriptorHandleIncrementSize(kind),
                views,
                root,
                pipelines,
                next: AtomicU32::new(0),
            })
        }
    }

    fn alloc_table(&self) -> (usize, u64) {
        let slot = self.next.fetch_add(1, Relaxed) % TABLES;
        let offset = u64::from(slot * TABLE * self.step);
        (self.cpu + offset as usize, self.gpu + offset)
    }

    fn write_srv(
        &self,
        device: &ID3D12Device,
        base_cpu: usize,
        slot: u32,
        res: &ID3D12Resource,
        format: DXGI_FORMAT,
    ) {
        let srv = D3D12_SHADER_RESOURCE_VIEW_DESC {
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
        let handle = D3D12_CPU_DESCRIPTOR_HANDLE {
            ptr: base_cpu + (slot * self.step) as usize,
        };
        // SAFETY: live resource and valid descriptor slot.
        unsafe { device.CreateShaderResourceView(res, Some(&srv), handle) };
    }

    fn write_uav(
        &self,
        device: &ID3D12Device,
        base_cpu: usize,
        slot: u32,
        res: &ID3D12Resource,
        format: DXGI_FORMAT,
    ) {
        let uav = D3D12_UNORDERED_ACCESS_VIEW_DESC {
            Format: format,
            ViewDimension: D3D12_UAV_DIMENSION_TEXTURE2D,
            Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
                Texture2D: D3D12_TEX2D_UAV::default(),
            },
        };
        let handle = D3D12_CPU_DESCRIPTOR_HANDLE {
            ptr: base_cpu + ((SRVS + slot) * self.step) as usize,
        };
        // SAFETY: live UAV-capable resource and valid descriptor slot.
        unsafe { device.CreateUnorderedAccessView(res, None, Some(&uav), handle) };
    }

    fn write_raw_uav(
        &self,
        device: &ID3D12Device,
        base_cpu: usize,
        slot: u32,
        buf: &ID3D12Resource,
        dwords: u32,
    ) {
        let uav = D3D12_UNORDERED_ACCESS_VIEW_DESC {
            Format: DXGI_FORMAT_R32_TYPELESS,
            ViewDimension: D3D12_UAV_DIMENSION_BUFFER,
            Anonymous: D3D12_UNORDERED_ACCESS_VIEW_DESC_0 {
                Buffer: D3D12_BUFFER_UAV {
                    FirstElement: 0,
                    NumElements: dwords,
                    StructureByteStride: 0,
                    CounterOffsetInBytes: 0,
                    Flags: D3D12_BUFFER_UAV_FLAG_RAW,
                },
            },
        };
        let handle = D3D12_CPU_DESCRIPTOR_HANDLE {
            ptr: base_cpu + ((SRVS + slot) * self.step) as usize,
        };
        // SAFETY: live raw buffer and valid descriptor slot.
        unsafe { device.CreateUnorderedAccessView(buf, None, Some(&uav), handle) };
    }

    /// Records `PASS 0`: converts `src_bare` into `dst_nr_in` (and optionally
    /// fills `dst_mask` with `mask_rgb` and zeroes `delta_buf`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record_prep(
        &self,
        device: &ID3D12Device,
        list: &ID3D12GraphicsCommandList,
        size: [u32; 2],
        src_bare: &ID3D12Resource,
        src_format: DXGI_FORMAT,
        dst_nr_in: &ID3D12Resource,
        nr_format: DXGI_FORMAT,
        dst_mask: Option<&ID3D12Resource>,
        mask_rgb: Option<[f32; 3]>,
        delta_buf: Option<&ID3D12Resource>,
    ) {
        let (cpu, gpu) = self.alloc_table();
        self.write_srv(device, cpu, 0, src_bare, src_format);
        self.write_uav(device, cpu, 0, dst_nr_in, nr_format);
        let (mut flags, rgb) = match (dst_mask, mask_rgb) {
            (Some(mask), Some(rgb)) => {
                self.write_uav(device, cpu, 1, mask, DXGI_FORMAT_R8G8B8A8_UNORM);
                (FLAG_WRITE_MASK, rgb)
            }
            _ => (0, [1.0; 3]),
        };
        if let Some(buf) = delta_buf {
            self.write_raw_uav(device, cpu, 3, buf, 2);
            flags |= FLAG_MEASURE_DELTA;
        }
        let constants = Constants {
            width: size[0],
            height: size[1],
            flags,
            mask_r: rgb[0],
            mask_g: rgb[1],
            mask_b: rgb[2],
            ..Default::default()
        };
        self.dispatch(list, PASS_PREP, gpu, &constants, size);
    }

    /// Records `PASS 1`: composes `src_nr` against `src_bare` into
    /// `dst_bare_out`, and optionally re-composites single-plane HUD from
    /// `src_shown_hud` into `dst_hud_out`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record_resolve(
        &self,
        device: &ID3D12Device,
        list: &ID3D12GraphicsCommandList,
        size: [u32; 2],
        src_bare: &ID3D12Resource,
        src_format: DXGI_FORMAT,
        src_nr: &ID3D12Resource,
        nr_format: DXGI_FORMAT,
        dst_bare_out: &ID3D12Resource,
        out_format: DXGI_FORMAT,
        hud_pair: Option<(&ID3D12Resource, &ID3D12Resource)>,
        delta_buf: Option<&ID3D12Resource>,
        blend_mode: u32,
        mix_amount: f32,
        compare_split: f32,
        hud_delta_gain: f32,
    ) {
        let (cpu, gpu) = self.alloc_table();
        self.write_srv(device, cpu, 0, src_bare, src_format);
        self.write_srv(device, cpu, 1, src_nr, nr_format);
        self.write_uav(device, cpu, 0, dst_bare_out, out_format);
        let mut flags = if let Some((src_hud, dst_hud_out)) = hud_pair {
            self.write_srv(device, cpu, 2, src_hud, src_format);
            self.write_uav(device, cpu, 1, dst_hud_out, out_format);
            FLAG_HAS_HUD_OVERLAY
        } else {
            0
        };
        if let Some(buf) = delta_buf {
            self.write_raw_uav(device, cpu, 3, buf, 2);
            flags |= FLAG_MEASURE_DELTA;
        }
        let split_x = if compare_split > 0.005 {
            compare_split.clamp(0.0, 1.0) * (size[0] as f32)
        } else {
            0.0
        };
        let constants = Constants {
            width: size[0],
            height: size[1],
            blend_mode,
            flags,
            mix_amount,
            split_x,
            hud_delta_gain,
            ..Default::default()
        };
        self.dispatch(list, PASS_RESOLVE, gpu, &constants, size);
    }

    fn dispatch(
        &self,
        list: &ID3D12GraphicsCommandList,
        pass: usize,
        gpu_table: u64,
        constants: &Constants,
        size: [u32; 2],
    ) {
        let gx = size[0].div_ceil(8);
        let gy = size[1].div_ceil(8);
        // SAFETY: open command list, live heap/root/PSO, valid constants pointer.
        unsafe {
            list.SetDescriptorHeaps(&[Some(self.views.clone())]);
            list.SetComputeRootSignature(&self.root);
            list.SetPipelineState(&self.pipelines[pass]);
            list.SetComputeRoot32BitConstants(
                0,
                CONSTANTS,
                std::ptr::from_ref(constants).cast(),
                0,
            );
            list.SetComputeRootDescriptorTable(1, D3D12_GPU_DESCRIPTOR_HANDLE { ptr: gpu_table });
            list.Dispatch(gx, gy, 1);
        }
    }
}

fn compile_pass(pass: usize) -> Result<Vec<u8>, String> {
    let source = format!("#define PASS {pass}\n{SOURCE}");
    crate::host::compile(
        &source,
        windows::core::s!("main"),
        windows::core::s!("cs_5_1"),
    )
    .map_err(|e| format!("dlssnr pass {pass} did not compile ({e})"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dlssnr_prep_and_resolve_shaders_compile_to_cs_5_1() {
        let prep = compile_pass(PASS_PREP).expect("PASS 0 (prep) must compile");
        let resolve = compile_pass(PASS_RESOLVE).expect("PASS 1 (resolve) must compile");
        assert!(!prep.is_empty());
        assert!(!resolve.is_empty());
    }
}
