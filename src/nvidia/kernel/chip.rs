//! Chip identity of the GPU behind a register lease, for the places where the
//! original binds different HAL functions on GP104 (chipHAL 0x1f) than on
//! GV100 (0x23). Read from BOOT42 (0xa00): architecture bits 29:24 and
//! implementation bits 23:20.
use crate::gpu::LockedGpuRegisters;
use nv_rs_core::gpu::clock_gating;

pub(crate) const fn is_gp104_boot42(boot42: u32) -> bool {
    (boot42 >> 24) & 0x3f == 0x13 && (boot42 >> 20) & 0xf == 4
}

/// True when the leased GPU is a GP104. A failed read answers false (GV100).
pub(crate) fn is_gp104(guard: &mut LockedGpuRegisters) -> bool {
    guard.read(0xa00).is_ok_and(is_gp104_boot42)
}

/// The GPU-object clock-gating table functions this chip binds.
pub(crate) fn clock_tables(guard: &mut LockedGpuRegisters) -> clock_gating::Tables {
    if is_gp104(guard) {
        clock_gating::Tables::Gp104
    } else {
        clock_gating::Tables::Gv100
    }
}
