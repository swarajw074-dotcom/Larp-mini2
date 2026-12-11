//! Dual-backend NGX Feature 18 (`DLSS-NR`) runtime loader.
//!
//! - **Official NGX path (`Backend::Ngx`, tried first in `Backend::Auto`):**
//!   Calls the driver's `_nvngx.dll` (`crate::dlss::ngx()`) directly with
//!   Feature ID `18` (`NVSDK_NGX_Feature_Reserved18`) when `DLSSNR.Available == 1`
//!   (RTX 50 / official signed runtime).
//! - **Direct compatibility path (`Backend::Direct`, fallback in `Backend::Auto`):**
//!   Loads a user-supplied `nvngx_dlssnr.dll` (e.g. `clshortfuse/openNR`
//!   `compat-fp16-310.9.16` for RTX 40/30/20), verifies its SHA-256 against known
//!   golden digests, patches **only** that loaded DLL's own `GetModuleFileNameW` /
//!   `GetModuleFileNameA` IAT slots to a thread-scoped trampoline returning
//!   `"nvngx.dll"` strictly for the host executable's module handle during NR calls, and
//!   invokes its `NVSDK_NGX_D3D12_{Init_Ext,CreateFeature,EvaluateFeature,ReleaseFeature,Shutdown1}`
//!   exports using parameter maps allocated by `crate::dlss::ngx()`.

use std::cell::Cell;
use std::ffi::c_void;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use windows::Win32::Graphics::Direct3D12::ID3D12GraphicsCommandList;
use windows::core::Interface;

use crate::dlss::{Map, Params, succeeded};

use super::config::{Backend, Config};

/// `NVSDK_NGX_Feature_Reserved18` / `NVSDK_NGX_Feature_DLSSNR`.
pub(crate) const NGX_FEATURE_DLSSNR: i32 = 18;
const NGX_VERSION_API: u32 = 0x0000_0015;
const DIRECT_APP_ID: u64 = 0x2448_0451;

/// Pinned SHA-256 digests (uppercase hex) for known `nvngx_dlssnr.dll` builds.
pub(crate) const SHA256_OFFICIAL_310_9_16: &str =
    "2BC19BC09A7B89DD44F73E2AC0108FCC586E2154BDD0830F242F4F040E28789F";
pub(crate) const SHA256_OPENNR_310_9_16: &str =
    "CDFA6C1EC784867182164C7836F324F087B5C9F374D0C9FE46F54999FEABF3ED";
pub(crate) const SHA256_OPENNR_310_8: &str =
    "E67DEE209320CDAFE0E93E45675D7AA34323A53ACC57A72B2E40A181581C989A";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KnownBuild {
    Official310_9_16,
    OpenNr310_9_16,
    OpenNr310_8,
    Unknown,
}

impl KnownBuild {
    pub(crate) fn classify(sha256_upper: &str) -> Self {
        match sha256_upper {
            SHA256_OFFICIAL_310_9_16 => Self::Official310_9_16,
            SHA256_OPENNR_310_9_16 => Self::OpenNr310_9_16,
            SHA256_OPENNR_310_8 => Self::OpenNr310_8,
            _ => Self::Unknown,
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Official310_9_16 => "NVIDIA official 310.9.16.0 (Blackwell/RTX 50)",
            Self::OpenNr310_9_16 => "openNR compat-fp16-310.9.16 (Ada/Ampere/Turing)",
            Self::OpenNr310_8 => "openNR compat-fp16-310.8 (legacy)",
            Self::Unknown => "unverified/custom build",
        }
    }
}

/// Discovered `nvngx_dlssnr.dll` metadata from startup inspection (no DLL loaded yet).
#[derive(Debug, Clone)]
pub(crate) struct DiscoveredDll {
    pub path: PathBuf,
    pub sha256: String,
    pub build: KnownBuild,
}

/// Searches standard locations for `nvngx_dlssnr.dll`.
pub(crate) fn discover_dll(explicit: Option<&Path>, data_dir: Option<&Path>) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(p) = explicit {
        if p.is_dir() {
            candidates.push(p.join("nvngx_dlssnr.dll"));
        } else {
            candidates.push(p.to_path_buf());
        }
    }
    if let Ok(dlss_dir) = std::env::var("LARP_DLSS_PATH") {
        let trimmed = dlss_dir.trim();
        if !trimmed.is_empty() {
            candidates.push(PathBuf::from(trimmed).join("nvngx_dlssnr.dll"));
        }
    }
    if let Some(dir) = data_dir {
        candidates.push(dir.join("runtime").join("nvngx_dlssnr.dll"));
        candidates.push(dir.join("nvngx_dlssnr.dll"));
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        candidates.push(exe_dir.join("nvngx_dlssnr.dll"));
        candidates.push(
            exe_dir
                .join("runtime")
                .join("nvidia-nr")
                .join("nvngx_dlssnr.dll"),
        );
    }
    candidates.into_iter().find(|p| p.is_file())
}

pub(crate) fn inspect_dll(path: &Path) -> Result<DiscoveredDll, String> {
    let sha256 = sha256_file(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let build = KnownBuild::classify(&sha256);
    Ok(DiscoveredDll {
        path: path.to_path_buf(),
        sha256,
        build,
    })
}

/// Enforces the project-pinned SHA-256 allowlist before any `LoadLibraryExW`
/// call. Unknown/custom builds are refused unless the user explicitly opts in
/// via `allow_unverified = on` in `dlss5.ini`.
pub(crate) fn verify_dll_trust(info: &DiscoveredDll, allow_unverified: bool) -> Result<(), String> {
    if info.build == KnownBuild::Unknown && !allow_unverified {
        return Err(format!(
            "refusing unverified nvngx_dlssnr.dll (SHA-256 {} not in project-pinned allowlist; set allow_unverified=on in dlss5.ini to override)",
            info.sha256
        ));
    }
    Ok(())
}

/// Checks whether the driver's `_nvngx.dll` already reports `DLSSNR.Available == 1`.
pub(crate) fn probe_official_ngx() -> Result<bool, String> {
    let Some(ngx) = crate::dlss::ngx() else {
        return Err("NGX core not initialized".to_owned());
    };
    let _held = crate::dlss::lock();
    let mut caps = std::ptr::null_mut();
    // SAFETY: NGX core export writes the capability parameter map pointer.
    let result = unsafe { (ngx.capability)(&mut caps) };
    if !succeeded(result) || caps.is_null() {
        return Err(format!("GetCapabilityParameters failed ({result:#x})"));
    }
    let map = Map {
        params: caps,
        layout: ngx.layout,
    };
    let available = map.get_i32(c"DLSSNR.Available");
    let needs_driver = map.get_i32(c"DLSSNR.NeedsUpdatedDriver");
    // SAFETY: capability map returned by `ngx.capability`.
    unsafe { (ngx.destroy)(caps) };
    if needs_driver.is_some_and(|v| v != 0) {
        return Ok(false);
    }
    Ok(available == Some(1))
}

// ---------- Scoped caller-path IAT adapter for direct-loaded nvngx_dlssnr.dll ----------

type GetModuleFileNameWFn = unsafe extern "system" fn(*mut c_void, *mut u16, u32) -> u32;
type GetModuleFileNameAFn = unsafe extern "system" fn(*mut c_void, *mut u8, u32) -> u32;

thread_local! {
    static CALLER_ALIAS: Cell<usize> = const { Cell::new(0) };
}

static ORIG_GET_MODULE_FILE_NAME_W: AtomicUsize = AtomicUsize::new(0);
static ORIG_GET_MODULE_FILE_NAME_A: AtomicUsize = AtomicUsize::new(0);

fn own_module_handle() -> usize {
    static OWN: OnceLock<usize> = OnceLock::new();
    *OWN.get_or_init(|| {
        use windows_sys::Win32::System::LibraryLoader::{
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            GetModuleHandleExW,
        };
        let mut h = std::ptr::null_mut();
        // SAFETY: valid address within this module; unchanged refcount.
        let ok = unsafe {
            GetModuleHandleExW(
                GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS
                    | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                caller_path_w as *const u16,
                &mut h,
            )
        };
        if ok != 0 { h as usize } else { 0 }
    })
}

struct CallerScope {
    prev: usize,
}

impl CallerScope {
    fn enter() -> Self {
        let own = own_module_handle();
        let prev = CALLER_ALIAS.with(|c| {
            let p = c.get();
            c.set(own);
            p
        });
        Self { prev }
    }
}

impl Drop for CallerScope {
    fn drop(&mut self) {
        CALLER_ALIAS.with(|c| c.set(self.prev));
    }
}

unsafe extern "system" fn caller_path_w(
    queried: *mut c_void,
    path: *mut u16,
    capacity: u32,
) -> u32 {
    let alias = CALLER_ALIAS.with(Cell::get);
    if alias != 0 && queried as usize == alias {
        const ALIAS: [u16; 10] = [
            b'n' as u16,
            b'v' as u16,
            b'n' as u16,
            b'g' as u16,
            b'x' as u16,
            b'.' as u16,
            b'd' as u16,
            b'l' as u16,
            b'l' as u16,
            0,
        ];
        if capacity == 0 || path.is_null() {
            // SAFETY: thread-local last error.
            unsafe { windows_sys::Win32::Foundation::SetLastError(122) }; // ERROR_INSUFFICIENT_BUFFER
            return 0;
        }
        let max_chars = (capacity as usize - 1).min(ALIAS.len() - 1);
        // SAFETY: caller supplied writable buffer of `capacity` u16 elements.
        unsafe {
            std::ptr::copy_nonoverlapping(ALIAS.as_ptr(), path, max_chars);
            *path.add(max_chars) = 0;
        }
        if (capacity as usize) < ALIAS.len() {
            // SAFETY: thread-local last error.
            unsafe { windows_sys::Win32::Foundation::SetLastError(122) };
            return capacity;
        }
        return max_chars as u32;
    }
    let orig = ORIG_GET_MODULE_FILE_NAME_W.load(Ordering::Acquire);
    if orig != 0 {
        // SAFETY: original Windows API pointer captured from the DLL's IAT.
        let f: GetModuleFileNameWFn = unsafe { std::mem::transmute(orig) };
        return unsafe { f(queried, path, capacity) };
    }
    // SAFETY: fallback to kernel32 directly.
    unsafe {
        windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW(queried, path, capacity)
    }
}

unsafe extern "system" fn caller_path_a(queried: *mut c_void, path: *mut u8, capacity: u32) -> u32 {
    let alias = CALLER_ALIAS.with(Cell::get);
    if alias != 0 && queried as usize == alias {
        const ALIAS: &[u8] = b"nvngx.dll\0";
        if capacity == 0 || path.is_null() {
            // SAFETY: thread-local last error.
            unsafe { windows_sys::Win32::Foundation::SetLastError(122) };
            return 0;
        }
        let max_chars = (capacity as usize - 1).min(ALIAS.len() - 1);
        // SAFETY: caller supplied writable buffer of `capacity` bytes.
        unsafe {
            std::ptr::copy_nonoverlapping(ALIAS.as_ptr(), path, max_chars);
            *path.add(max_chars) = 0;
        }
        if (capacity as usize) < ALIAS.len() {
            // SAFETY: thread-local last error.
            unsafe { windows_sys::Win32::Foundation::SetLastError(122) };
            return capacity;
        }
        return max_chars as u32;
    }
    let orig = ORIG_GET_MODULE_FILE_NAME_A.load(Ordering::Acquire);
    if orig != 0 {
        // SAFETY: original Windows API pointer captured from the DLL's IAT.
        let f: GetModuleFileNameAFn = unsafe { std::mem::transmute(orig) };
        return unsafe { f(queried, path, capacity) };
    }
    // SAFETY: fallback to kernel32 directly.
    unsafe {
        windows_sys::Win32::System::LibraryLoader::GetModuleFileNameA(queried, path, capacity)
    }
}

/// Location of a `GetModuleFileNameW` or `GetModuleFileNameA` IAT slot in a PE32+ image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct IatSlot {
    pub rva: usize,
    pub wide: bool,
}

/// Bounds-checked PE32+ Import Table parser that finds all IAT slots importing
/// `GetModuleFileNameW` or `GetModuleFileNameA`.
pub(crate) fn find_caller_path_iat_slots(image: &[u8]) -> Result<Vec<IatSlot>, String> {
    let u16_at = |off: usize| -> Option<u16> {
        let b: [u8; 2] = image.get(off..off + 2)?.try_into().ok()?;
        Some(u16::from_le_bytes(b))
    };
    let u32_at = |off: usize| -> Option<u32> {
        let b: [u8; 4] = image.get(off..off + 4)?.try_into().ok()?;
        Some(u32::from_le_bytes(b))
    };
    let u64_at = |off: usize| -> Option<u64> {
        let b: [u8; 8] = image.get(off..off + 8)?.try_into().ok()?;
        Some(u64::from_le_bytes(b))
    };

    if u16_at(0) != Some(0x5A4D) {
        return Err("invalid DOS signature".to_owned());
    }
    let pe_off = u32_at(0x3C).ok_or("missing e_lfanew")? as usize;
    if u32_at(pe_off) != Some(0x0000_4550) {
        return Err("invalid PE signature".to_owned());
    }
    let opt_off = pe_off + 24;
    if u16_at(opt_off) != Some(0x020B) {
        return Err("not a PE32+ (x64) image".to_owned());
    }
    let num_dirs = u32_at(opt_off + 108).ok_or("missing NumberOfRvaAndSizes")?;
    if num_dirs < 2 {
        return Err("PE image has no import directory".to_owned());
    }
    // DataDirectory[1] = IMAGE_DIRECTORY_ENTRY_IMPORT (at opt_off + 112 + 8).
    let import_rva = u32_at(opt_off + 120).ok_or("missing import RVA")? as usize;
    let import_size = u32_at(opt_off + 124).ok_or("missing import size")? as usize;
    if import_rva == 0 || import_size == 0 {
        return Ok(Vec::new());
    }

    let mut slots = Vec::new();
    let mut desc = import_rva;
    while desc + 20 <= image.len() {
        let orig_first_thunk = u32_at(desc).unwrap_or(0) as usize;
        let name_rva = u32_at(desc + 12).unwrap_or(0) as usize;
        let first_thunk = u32_at(desc + 16).unwrap_or(0) as usize;
        if orig_first_thunk == 0 && name_rva == 0 && first_thunk == 0 {
            break;
        }
        let lookup_base = if orig_first_thunk != 0 {
            orig_first_thunk
        } else {
            first_thunk
        };
        if lookup_base != 0 && first_thunk != 0 {
            let mut idx = 0usize;
            while let Some(entry) = u64_at(lookup_base + idx * 8) {
                if entry == 0 {
                    break;
                }
                // Skip imports by ordinal (bit 63 set on PE32+).
                if entry & (1u64 << 63) == 0 {
                    let hint_name_rva = (entry & 0x7FFF_FFFF) as usize;
                    if let Some(name_slice) = image.get(hint_name_rva + 2..)
                        && let Some(nul) = name_slice.iter().position(|&b| b == 0)
                    {
                        let name = &name_slice[..nul];
                        let iat_rva = first_thunk + idx * 8;
                        if iat_rva + 8 <= image.len() {
                            if name == b"GetModuleFileNameW" {
                                slots.push(IatSlot {
                                    rva: iat_rva,
                                    wide: true,
                                });
                            } else if name == b"GetModuleFileNameA" {
                                slots.push(IatSlot {
                                    rva: iat_rva,
                                    wide: false,
                                });
                            }
                        }
                    }
                }
                idx += 1;
            }
        }
        desc += 20;
    }
    Ok(slots)
}

unsafe fn patch_iat_slot(
    slot_ptr: *mut usize,
    expected: usize,
    replacement: usize,
) -> Result<(), String> {
    use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};
    // SAFETY: `slot_ptr` points into the loaded module's IAT.
    let current = unsafe { slot_ptr.read() };
    if current != expected {
        return Err("IAT slot changed concurrently".to_owned());
    }
    let mut old_prot = 0u32;
    // SAFETY: changing page protection on one pointer-sized IAT slot.
    if unsafe {
        VirtualProtect(
            slot_ptr.cast(),
            size_of::<usize>(),
            PAGE_READWRITE,
            &mut old_prot,
        )
    } == 0
    {
        return Err("VirtualProtect(PAGE_READWRITE) failed on IAT slot".to_owned());
    }
    // SAFETY: slot is now writable and aligned.
    unsafe { slot_ptr.write(replacement) };
    let mut ignored = 0u32;
    // SAFETY: restore original protection.
    unsafe { VirtualProtect(slot_ptr.cast(), size_of::<usize>(), old_prot, &mut ignored) };
    Ok(())
}

// ---------- Direct-loaded nvngx_dlssnr.dll function pointers ----------

type DirectInitExt = unsafe extern "C" fn(u64, *const u16, *mut c_void, u32, *mut Params) -> u32;
type DirectCreate = unsafe extern "C" fn(*mut c_void, i32, *mut Params, *mut *mut c_void) -> u32;
type DirectEvaluate =
    unsafe extern "C" fn(*mut c_void, *const c_void, *mut Params, *const c_void) -> u32;
type DirectRelease = unsafe extern "C" fn(*mut c_void) -> u32;
type DirectShutdown1 = unsafe extern "C" fn(*mut c_void) -> u32;

pub(crate) struct DirectModule {
    #[allow(dead_code)]
    handle: usize,
    create: DirectCreate,
    evaluate: DirectEvaluate,
    release: DirectRelease,
    #[allow(dead_code)]
    shutdown: DirectShutdown1,
    #[allow(dead_code)]
    caps: usize,
    build: KnownBuild,
    path: PathBuf,
}

// SAFETY: module handle and function pointers are process-wide; calls serialize under `crate::dlss::lock()`.
unsafe impl Send for DirectModule {}
unsafe impl Sync for DirectModule {}

/// Active DLSS-NR backend (either official driver NGX or direct `openNR` compat DLL).
pub(crate) enum Runtime {
    OfficialNgx,
    Direct(DirectModule),
}

impl Runtime {
    /// Initializes the selected backend on `host.device`.
    pub(crate) fn open(
        config: &Config,
        discovered: Option<&DiscoveredDll>,
    ) -> Result<Self, String> {
        match config.backend {
            Backend::Ngx => {
                if probe_official_ngx()? {
                    Ok(Self::OfficialNgx)
                } else {
                    Err("official NGX reports DLSSNR.Available != 1 (use backend=direct/auto on RTX 40/30/20)".to_owned())
                }
            }
            Backend::Direct => Self::open_direct(config, discovered),
            Backend::Auto => {
                if probe_official_ngx().unwrap_or(false) {
                    tracing::info!("dlssnr: using official driver NGX backend (Feature 18)");
                    return Ok(Self::OfficialNgx);
                }
                Self::open_direct(config, discovered)
            }
        }
    }

    fn open_direct(config: &Config, discovered: Option<&DiscoveredDll>) -> Result<Self, String> {
        let Some(ngx) = crate::dlss::ngx() else {
            return Err(
                "NGX core not ready (DLSS must be available to allocate NGX parameter maps)"
                    .to_owned(),
            );
        };
        let Some(host) = crate::host::host() else {
            return Err("no host D3D12 device".to_owned());
        };
        let discovered = discovered.ok_or_else(|| {
            "nvngx_dlssnr.dll not found (place verified openNR 310.9.16 DLL in LarpData\\runtime\\nvngx_dlssnr.dll or set LARP_DLSS_NR_PATH)"
                .to_owned()
        })?;
        // Re-hash the file right before loading so the project-pinned SHA-256
        // check matches the bytes passed to `LoadLibraryExW`.
        let info = inspect_dll(&discovered.path)?;
        verify_dll_trust(&info, config.allow_unverified)?;
        if info.build == KnownBuild::Official310_9_16 {
            tracing::warn!(
                path = %info.path.display(),
                "dlssnr: loading unmodified official 310.9.16.0 DLL directly; RTX 40/30/20 GPUs require the openNR compat-fp16-310.9.16 build"
            );
        }

        let wide_path: Vec<u16> = info
            .path
            .to_string_lossy()
            .encode_utf16()
            .chain(Some(0))
            .collect();
        // SAFETY: null-terminated UTF-16 path; LOAD_WITH_ALTERED_SEARCH_PATH = 0x8.
        let module = unsafe {
            windows_sys::Win32::System::LibraryLoader::LoadLibraryExW(
                wide_path.as_ptr(),
                std::ptr::null_mut(),
                0x0000_0008,
            )
        };
        if module.is_null() {
            // SAFETY: thread-local Win32 error code.
            let err = unsafe { windows_sys::Win32::Foundation::GetLastError() };
            return Err(format!(
                "LoadLibraryExW({}) failed (Win32 error {err})",
                info.path.display()
            ));
        }

        let load_export = |name: &std::ffi::CStr| -> Result<usize, String> {
            // SAFETY: loaded module and terminated ASCII symbol name.
            match unsafe {
                windows_sys::Win32::System::LibraryLoader::GetProcAddress(
                    module,
                    name.as_ptr().cast(),
                )
            } {
                Some(f) => Ok(f as usize),
                None => Err(format!(
                    "{} missing export {}",
                    info.path.display(),
                    name.to_string_lossy()
                )),
            }
        };

        let init_ptr = load_export(c"NVSDK_NGX_D3D12_Init_Ext")?;
        let create_ptr = load_export(c"NVSDK_NGX_D3D12_CreateFeature")?;
        let eval_ptr = load_export(c"NVSDK_NGX_D3D12_EvaluateFeature")?;
        let release_ptr = load_export(c"NVSDK_NGX_D3D12_ReleaseFeature")?;
        let shutdown_ptr = load_export(c"NVSDK_NGX_D3D12_Shutdown1")?;

        // Inspect loaded image and patch only its own GetModuleFileNameW/A IAT slots.
        let mut mod_info = windows_sys::Win32::System::ProcessStatus::MODULEINFO {
            lpBaseOfDll: std::ptr::null_mut(),
            SizeOfImage: 0,
            EntryPoint: std::ptr::null_mut(),
        };
        // SAFETY: current process handle + valid loaded module.
        let got_info = unsafe {
            windows_sys::Win32::System::ProcessStatus::GetModuleInformation(
                windows_sys::Win32::System::Threading::GetCurrentProcess(),
                module,
                &mut mod_info,
                size_of::<windows_sys::Win32::System::ProcessStatus::MODULEINFO>() as u32,
            )
        };
        if got_info == 0 || mod_info.lpBaseOfDll.is_null() || mod_info.SizeOfImage == 0 {
            return Err("GetModuleInformation failed on nvngx_dlssnr.dll".to_owned());
        }
        // SAFETY: loaded PE image mapped for `SizeOfImage` bytes at `lpBaseOfDll`.
        let image = unsafe {
            std::slice::from_raw_parts(
                mod_info.lpBaseOfDll as *const u8,
                mod_info.SizeOfImage as usize,
            )
        };
        let slots = find_caller_path_iat_slots(image)?;
        for slot in &slots {
            // SAFETY: `slot.rva` was bounds-checked against `SizeOfImage`.
            let slot_ptr = unsafe {
                (mod_info.lpBaseOfDll as *mut u8)
                    .add(slot.rva)
                    .cast::<usize>()
            };
            let orig = unsafe { slot_ptr.read() };
            let replacement = if slot.wide {
                let _ = ORIG_GET_MODULE_FILE_NAME_W.compare_exchange(
                    0,
                    orig,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                );
                caller_path_w as *const () as usize
            } else {
                let _ = ORIG_GET_MODULE_FILE_NAME_A.compare_exchange(
                    0,
                    orig,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                );
                caller_path_a as *const () as usize
            };
            if orig != replacement {
                // SAFETY: verified IAT slot inside `nvngx_dlssnr.dll`.
                unsafe { patch_iat_slot(slot_ptr, orig, replacement)? };
            }
        }
        tracing::info!(
            path = %info.path.display(),
            build = info.build.label(),
            sha256 = %info.sha256,
            patched_iat_slots = slots.len(),
            "dlssnr: loaded direct compatibility runtime"
        );

        // SAFETY: verified export signatures of `nvngx_dlssnr.dll`.
        let (init, create, evaluate, release, shutdown): (
            DirectInitExt,
            DirectCreate,
            DirectEvaluate,
            DirectRelease,
            DirectShutdown1,
        ) = unsafe {
            (
                std::mem::transmute::<usize, DirectInitExt>(init_ptr),
                std::mem::transmute::<usize, DirectCreate>(create_ptr),
                std::mem::transmute::<usize, DirectEvaluate>(eval_ptr),
                std::mem::transmute::<usize, DirectRelease>(release_ptr),
                std::mem::transmute::<usize, DirectShutdown1>(shutdown_ptr),
            )
        };

        // Allocate driver capability parameter map from `_nvngx.dll` for `Init_Ext`.
        let _held = crate::dlss::lock();
        let mut caps = std::ptr::null_mut();
        // SAFETY: NGX core export writes the parameter map pointer.
        let cap_res = unsafe { (ngx.capability)(&mut caps) };
        if !succeeded(cap_res) || caps.is_null() {
            return Err(format!("NGX GetCapabilityParameters failed ({cap_res:#x})"));
        }
        let data_dir: Vec<u16> = std::env::temp_dir()
            .to_string_lossy()
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let init_res = {
            let _scope = CallerScope::enter();
            // SAFETY: live device, writable temp path, capability map, and scoped caller alias.
            unsafe {
                init(
                    DIRECT_APP_ID,
                    data_dir.as_ptr(),
                    host.device.as_raw(),
                    NGX_VERSION_API,
                    caps,
                )
            }
        };
        if !succeeded(init_res) {
            // SAFETY: map allocated by `ngx.capability`.
            unsafe { (ngx.destroy)(caps) };
            return Err(format!(
                "nvngx_dlssnr NVSDK_NGX_D3D12_Init_Ext failed ({init_res:#x})"
            ));
        }
        tracing::info!(
            result = format_args!("{init_res:#x}"),
            "dlssnr: direct Init_Ext succeeded"
        );
        Ok(Self::Direct(DirectModule {
            handle: module as usize,
            create,
            evaluate,
            release,
            shutdown,
            caps: caps as usize,
            build: info.build,
            path: info.path.clone(),
        }))
    }

    pub(crate) fn summary(&self) -> String {
        match self {
            Self::OfficialNgx => "official NGX (Feature 18)".to_owned(),
            Self::Direct(m) => format!("direct compat ({}, {})", m.build.label(), m.path.display()),
        }
    }

    /// Allocates a dedicated NGX parameter map pre-populated with driver
    /// capabilities (`GetCapabilityParameters`), falling back to empty
    /// `AllocateParameters` only if capability allocation fails.
    pub(crate) fn allocate_params(&self) -> Result<Map, String> {
        let Some(ngx) = crate::dlss::ngx() else {
            return Err("NGX core unavailable".to_owned());
        };
        let mut params = std::ptr::null_mut();
        // SAFETY: NGX core export called under `crate::dlss::lock()`.
        let cap_res = unsafe { (ngx.capability)(&mut params) };
        if succeeded(cap_res) && !params.is_null() {
            return Ok(Map {
                params,
                layout: ngx.layout,
            });
        }
        // SAFETY: fallback to empty parameter map.
        let result = unsafe { (ngx.allocate)(&mut params) };
        if !succeeded(result) || params.is_null() {
            return Err(format!(
                "GetCapabilityParameters ({cap_res:#x}) / AllocateParameters ({result:#x}) failed"
            ));
        }
        Ok(Map {
            params,
            layout: ngx.layout,
        })
    }

    pub(crate) fn destroy_params(&self, params: *mut Params) {
        if let Some(ngx) = crate::dlss::ngx()
            && !params.is_null()
        {
            // SAFETY: parameter map allocated by `allocate_params`.
            unsafe { (ngx.destroy)(params) };
        }
    }

    /// Creates NGX Feature 18 on `list`. Caller must hold `crate::dlss::lock()`.
    pub(crate) fn create_feature(
        &self,
        list: &ID3D12GraphicsCommandList,
        params: *mut Params,
    ) -> Result<usize, u32> {
        let mut handle = std::ptr::null_mut();
        let result = match self {
            Self::OfficialNgx => {
                let Some(ngx) = crate::dlss::ngx() else {
                    return Err(0xBAD0_0007);
                };
                // SAFETY: open command list, feature 18, live parameter map.
                unsafe { (ngx.create)(list.as_raw(), NGX_FEATURE_DLSSNR, params, &mut handle) }
            }
            Self::Direct(m) => {
                let _scope = CallerScope::enter();
                // SAFETY: open command list, feature 18, live parameter map under caller scope.
                unsafe { (m.create)(list.as_raw(), NGX_FEATURE_DLSSNR, params, &mut handle) }
            }
        };
        if succeeded(result) && !handle.is_null() {
            Ok(handle as usize)
        } else {
            Err(result)
        }
    }

    /// Evaluates NGX Feature 18 on `list`. Caller must hold `crate::dlss::lock()`.
    pub(crate) fn evaluate_feature(
        &self,
        list: &ID3D12GraphicsCommandList,
        handle: usize,
        params: *mut Params,
    ) -> u32 {
        match self {
            Self::OfficialNgx => {
                let Some(ngx) = crate::dlss::ngx() else {
                    return 0xBAD0_0007;
                };
                // SAFETY: open command list, live feature handle and parameter map.
                unsafe {
                    (ngx.evaluate)(
                        list.as_raw(),
                        handle as *const c_void,
                        params,
                        std::ptr::null(),
                    )
                }
            }
            Self::Direct(m) => {
                let _scope = CallerScope::enter();
                // SAFETY: open command list, live feature handle and parameter map under caller scope.
                unsafe {
                    (m.evaluate)(
                        list.as_raw(),
                        handle as *const c_void,
                        params,
                        std::ptr::null(),
                    )
                }
            }
        }
    }

    /// Releases a Feature 18 handle (only call after GPU completion!).
    pub(crate) fn release_feature(&self, handle: usize) {
        if handle == 0 {
            return;
        }
        let _held = crate::dlss::lock();
        match self {
            Self::OfficialNgx => {
                if let Some(ngx) = crate::dlss::ngx() {
                    // SAFETY: feature retired after GPU fence completion.
                    unsafe { (ngx.release)(handle as *mut c_void) };
                }
            }
            Self::Direct(m) => {
                let _scope = CallerScope::enter();
                // SAFETY: feature retired after GPU fence completion.
                unsafe { (m.release)(handle as *mut c_void) };
            }
        }
    }
}

// ---------- Compact pure-Rust SHA-256 (FIPS 180-4, zero extra dependencies) ----------

struct Sha256 {
    state: [u32; 8],
    buf: [u8; 64],
    buf_len: usize,
    total_bits: u64,
}

impl Sha256 {
    const fn new() -> Self {
        Self {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buf: [0; 64],
            buf_len: 0,
            total_bits: 0,
        }
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_bits = self.total_bits.wrapping_add((data.len() as u64) * 8);
        if self.buf_len > 0 {
            let need = 64 - self.buf_len;
            let take = need.min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len == 64 {
                let block = self.buf;
                self.compress(&block);
                self.buf_len = 0;
            }
        }
        while data.len() >= 64 {
            let block: [u8; 64] = data[..64].try_into().unwrap();
            self.compress(&block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buf_len = data.len();
        }
    }

    fn finalize_hex(mut self) -> String {
        let bits = self.total_bits;
        self.buf[self.buf_len] = 0x80;
        self.buf_len += 1;
        if self.buf_len > 56 {
            self.buf[self.buf_len..].fill(0);
            let block = self.buf;
            self.compress(&block);
            self.buf_len = 0;
        }
        self.buf[self.buf_len..56].fill(0);
        self.buf[56..64].copy_from_slice(&bits.to_be_bytes());
        let block = self.buf;
        self.compress(&block);

        let mut out = String::with_capacity(64);
        for word in self.state {
            use std::fmt::Write;
            let _ = write!(&mut out, "{word:08X}");
        }
        out
    }

    fn compress(&mut self, block: &[u8; 64]) {
        const K: [u32; 64] = [
            0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
            0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
            0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
            0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
            0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
            0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
            0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
            0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
            0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
            0xc67178f2,
        ];
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(block[i * 4..i * 4 + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (dst, add) in self.state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *dst = dst.wrapping_add(add);
        }
    }
}

#[cfg(test)]
pub(crate) fn sha256_bytes(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize_hex()
}

pub(crate) fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize_hex())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_nist_vectors_and_classifies_known_builds() {
        assert_eq!(
            sha256_bytes(b""),
            "E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855"
        );
        assert_eq!(
            sha256_bytes(b"abc"),
            "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD"
        );
        assert_eq!(
            sha256_bytes(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248D6A61D20638B8E5C026930C3E6039A33CE45964FF2167F6ECEDD419DB06C1"
        );
        assert_eq!(
            KnownBuild::classify(SHA256_OPENNR_310_9_16),
            KnownBuild::OpenNr310_9_16
        );
        assert_eq!(
            KnownBuild::classify(SHA256_OFFICIAL_310_9_16),
            KnownBuild::Official310_9_16
        );
        assert_eq!(
            KnownBuild::classify(SHA256_OPENNR_310_8),
            KnownBuild::OpenNr310_8
        );
        assert_eq!(KnownBuild::classify("0000"), KnownBuild::Unknown);
    }

    #[test]
    fn verify_dll_trust_rejects_unpinned_digests_unless_explicitly_allowed() {
        let pinned = DiscoveredDll {
            path: PathBuf::from("nvngx_dlssnr.dll"),
            sha256: SHA256_OPENNR_310_9_16.to_owned(),
            build: KnownBuild::OpenNr310_9_16,
        };
        assert!(verify_dll_trust(&pinned, false).is_ok());

        let unknown = DiscoveredDll {
            path: PathBuf::from("nvngx_dlssnr.dll"),
            sha256: "0".repeat(64),
            build: KnownBuild::Unknown,
        };
        assert!(verify_dll_trust(&unknown, false).is_err());
        assert!(verify_dll_trust(&unknown, true).is_ok());
    }

    #[test]
    fn pe32plus_import_parser_finds_get_module_file_name_slots_and_rejects_bad_images() {
        assert!(find_caller_path_iat_slots(&[0u8; 64]).is_err());

        // Minimal valid PE32+ layout with one import descriptor containing
        // GetModuleFileNameW, an ordinal import, GetProcAddress, and GetModuleFileNameA.
        let mut img = vec![0u8; 0x600];
        img[0..2].copy_from_slice(&0x5A4Du16.to_le_bytes());
        img[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        // PE\0\0 at 0x80
        img[0x80..0x84].copy_from_slice(&0x0000_4550u32.to_le_bytes());
        let opt = 0x80 + 24;
        img[opt..opt + 2].copy_from_slice(&0x020Bu16.to_le_bytes());
        img[opt + 108..opt + 112].copy_from_slice(&16u32.to_le_bytes());
        // Import directory at 0x200, size 40
        img[opt + 120..opt + 124].copy_from_slice(&0x200u32.to_le_bytes());
        img[opt + 124..opt + 128].copy_from_slice(&40u32.to_le_bytes());

        // Descriptor 0 at 0x200: OriginalFirstThunk=0x260, Name=0x250, FirstThunk=0x300
        img[0x200..0x204].copy_from_slice(&0x260u32.to_le_bytes());
        img[0x20C..0x210].copy_from_slice(&0x250u32.to_le_bytes());
        img[0x210..0x214].copy_from_slice(&0x300u32.to_le_bytes());

        // Names at 0x400, 0x430, 0x460 (2-byte hint + ASCII + NUL)
        img[0x402..0x402 + 19].copy_from_slice(b"GetModuleFileNameW\0");
        img[0x432..0x432 + 15].copy_from_slice(b"GetProcAddress\0");
        img[0x462..0x462 + 19].copy_from_slice(b"GetModuleFileNameA\0");

        // ILT entries at 0x260
        let ilt: [u64; 5] = [0x400, (1u64 << 63) | 7, 0x430, 0x460, 0];
        for (i, val) in ilt.iter().enumerate() {
            let off = 0x260 + i * 8;
            img[off..off + 8].copy_from_slice(&val.to_le_bytes());
        }

        let slots = find_caller_path_iat_slots(&img).expect("valid synthetic PE32+");
        assert_eq!(
            slots,
            vec![
                IatSlot {
                    rva: 0x300,
                    wide: true
                },
                IatSlot {
                    rva: 0x318,
                    wide: false
                },
            ]
        );
    }
}
