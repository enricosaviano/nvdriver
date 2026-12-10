//! Owner of the packed firmware container loaded through the Linux firmware
//! loader. The container replaces the read-only data the original driver
//! carries: tools/extract_gv100_firmware.py copies the stored descriptor bytes
//! out of the user's own 580.178.04 driver. Loading proves only that the file
//! is present and well formed; the payloads remain packed and untrusted.
use core::{ffi::c_void, ptr::NonNull};
use nv_rs_core::gpu::firmware_pack::{self, Pack};

/// Path below the firmware search directories, NUL terminated.
const GV100: &[u8] = b"nvidia-rs/580.178.04/gv100.fw\0";
const GM20X: &[u8] = b"nvidia-rs/580.178.04/gm20x.fw\0";
const GP100: &[u8] = b"nvidia-rs/580.178.04/gp100.fw\0";
const GP10X: &[u8] = b"nvidia-rs/580.178.04/gp10x.fw\0";
/// GP104 container of the staged path (tools/extract_gp104_firmware.py).
const GP104: &[u8] = b"nvidia-rs/580.178.04/gp104.fw\0";

unsafe extern "C" {
    fn nv_rs_firmware_request(
        pci: *mut c_void,
        name: *const u8,
        data: *mut *const u8,
        size: *mut usize,
        handle: *mut *mut c_void,
    ) -> i32;
    fn nv_rs_firmware_release(handle: *mut c_void);
    fn nv_rs_gp104_oc() -> u32;
    fn nv_rs_gp104_oc_mem() -> u32;
    fn nv_rs_gp104_oc_log(core: u32, mem: u32, status: i32);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The Linux firmware loader's errno; -2 when the file is not installed.
    Request(i32),
    Format(firmware_pack::Error),
}

pub struct LoadedPack {
    handle: NonNull<c_void>,
    data: NonNull<u8>,
    size: usize,
    /// GP104: this is a recorded overclock variant pack (`gp104_oc` / `gp104_oc_mem`).
    oc_variant: bool,
}

impl LoadedPack {
    /// Load and validate a named packed firmware container for this PCI function.
    /// # Safety
    /// `pci` is the live adapter token of the calling owner, `path_cstr` is NUL-terminated,
    /// and the caller is in sleepable process context without spinlocks held.
    pub unsafe fn request_named(pci: *mut c_void, path_cstr: &[u8]) -> Result<Self, Error> {
        unsafe {
            let mut data = core::ptr::null();
            let mut size = 0;
            let mut handle = core::ptr::null_mut();
            let error =
                nv_rs_firmware_request(pci, path_cstr.as_ptr(), &mut data, &mut size, &mut handle);
            if error != 0 {
                return Err(Error::Request(error));
            }
            let (Some(handle), Some(data)) = (NonNull::new(handle), NonNull::new(data.cast_mut()))
            else {
                if !handle.is_null() {
                    nv_rs_firmware_release(handle);
                }
                return Err(Error::Request(-5));
            };
            let loaded = Self {
                handle,
                data,
                size,
                oc_variant: false,
            };
            // Validate once here; `pack` relies on it.
            Pack::parse(loaded.bytes()).map_err(Error::Format)?;
            Ok(loaded)
        }
    }

    /// Load and validate the GV100 container for this PCI function.
    /// # Safety
    /// `pci` is the live adapter token of the calling owner and the caller is
    /// in sleepable process context without spinlocks held.
    pub unsafe fn request_gv100(pci: *mut c_void) -> Result<Self, Error> {
        unsafe { Self::request_named(pci, GV100) }
    }

    /// Load and validate the GP104 container of the staged first open.
    /// # Safety
    /// Same requirements as [`Self::request_gv100`].
    ///
    /// With an overclock variant selected (`gp104_oc` / `gp104_oc_mem`) the variant pack
    /// `gp104-oc-c<core>-m<mem>.fw` (the same container plus its recorded tune sections) is
    /// loaded instead; when it is missing, `gp104.fw` without overclock.
    pub unsafe fn request_gp104(pci: *mut c_void) -> Result<Self, Error> {
        use nv_rs_core::gpu::perf_profile::{self, OcMode};
        let mode = OcMode::select(unsafe { nv_rs_gp104_oc() }, unsafe { nv_rs_gp104_oc_mem() });
        let mut status = 0;
        let (mut core, mut mem) = (0, 0);
        if let OcMode::Variant { core: c, mem: m } = mode {
            (core, mem) = (c, m);
            let mut name = [0u8; perf_profile::OC_NAME_MAX];
            perf_profile::oc_firmware_name(core, mem, &mut name);
            match unsafe { Self::request_named(pci, &name) } {
                Ok(mut pack) => {
                    pack.oc_variant = true;
                    unsafe { nv_rs_gp104_oc_log(core, mem, 0) };
                    return Ok(pack);
                }
                Err(Error::Request(errno)) => status = errno,
                Err(Error::Format(_)) => status = -22,
            }
        }
        if mode == OcMode::Refused {
            status = 1;
        }
        if status != 0 {
            unsafe { nv_rs_gp104_oc_log(core, mem, status) };
        }
        unsafe { Self::request_named(pci, GP104) }
    }

    /// Loaded as a recorded overclock variant ([`Self::request_gp104`]).
    pub fn oc_variant(&self) -> bool {
        self.oc_variant
    }

    /// Load and validate the Maxwell/Pascal pre-GSP container for `chip_id`.
    /// # Safety
    /// Same requirements as [`Self::request_gv100`].
    pub unsafe fn request_legacy(
        pci: *mut c_void,
        chip_id: nv_rs_core::gpu::legacy_hal::chip::ChipId,
    ) -> Result<Self, Error> {
        use nv_rs_core::gpu::legacy_hal::chip::ChipId;
        let path = match chip_id {
            ChipId::Gm107 | ChipId::Gm108 | ChipId::Gm200 | ChipId::Gm204 | ChipId::Gm206 => GM20X,
            ChipId::Gp100 => GP100,
            ChipId::Gp102 | ChipId::Gp104 | ChipId::Gp106 | ChipId::Gp107 | ChipId::Gp108 => GP10X,
        };
        unsafe { Self::request_named(pci, path) }
    }

    fn bytes(&self) -> &[u8] {
        // The loader keeps the buffer alive and unchanged until release.
        unsafe { core::slice::from_raw_parts(self.data.as_ptr(), self.size) }
    }

    pub fn size(&self) -> usize {
        self.size
    }

    pub fn pack(&self) -> Result<Pack<'_>, Error> {
        Pack::parse(self.bytes()).map_err(Error::Format)
    }
}

impl Drop for LoadedPack {
    fn drop(&mut self) {
        unsafe { nv_rs_firmware_release(self.handle.as_ptr()) };
    }
}
