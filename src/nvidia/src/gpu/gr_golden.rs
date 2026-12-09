//! GV100 FECS golden context initialization: `_nv031734rm` (ctxsw reset),
//! `_nv031605rm` (FECS bind instance block), `_nv033275rm` (netlist `sw_ctx_load`,
//! `sw_bundle_init`, `sw_veid_bundle_init`, `sw_method_init` replay), and
//! `_nv013582rm` mode 2 (FECS WFI golden save).
//!
//! Every register offset, bitmask, mailbox clear register (`0x409840` via
//! `_nv031679rm`), instance operand encoding (`0x8000_0000 | (phys >> 12)` via
//! `_nv033352rm`), and method class filter (`_nv041172rm`) is verified against
//! `nv-kernel.o_binary` (580.178.04) and physical GV100 transcript lines
//! 169469-177468.
use nv_rs_abi::NvStatus;

pub const GR_STATUS: u32 = 0x40_0700;
pub const GR_ACTIVITY_PENDING: u32 = 0x40_060c;
pub const GR_CUR_CTX: u32 = 0x40_9b00;
pub const PMC_ENABLE: u32 = 0x200;
pub const PMC_ENABLE_GR: u32 = 1 << 12;

pub const FE_CTXSW_USER_STATE: u32 = 0x40_4170;
pub const FE_CTXSW_HALT_REG: u32 = 0x40_4154;
pub const FE_BUNDLE_ADDR: u32 = 0x40_0200;
pub const FE_BUNDLE_DATA: u32 = 0x40_0204;
pub const FE_BUNDLE_CONFIG: u32 = 0x40_0208;
pub const FE_METHOD_ADDR: u32 = 0x40_4488;
pub const FE_METHOD_DATA: u32 = 0x40_448c;
pub const GR_CLK_GATE_CTRL: u32 = 0x40_0088;

pub const FECS_METHOD_DATA: u32 = 0x40_9500;
pub const FECS_METHOD_PUSH: u32 = 0x40_9504;
pub const FECS_CTXSW_RESET_CTL: u32 = 0x40_9614;
pub const FECS_MAILBOX0: u32 = 0x40_9800;
pub const FECS_MAILBOX0_CLEAR: u32 = 0x40_9840;
pub const FECS_FORCE_CLK: u32 = 0x40_988c;
pub const GPCCS_FORCE_CLK: u32 = 0x41_a88c;
pub const BE_FORCE_CLK: u32 = 0x40_8a14;

pub const FECS_METHOD_SAVE: u32 = 0x01;
pub const FECS_METHOD_BIND: u32 = 0x03;
pub const FECS_METHOD_GOLDEN_SAVE: u32 = 0x09;

pub const CWD_GPC_TPC_ID_BASE: u32 = 0x40_5870;
pub const PD_GPC_TPC_ID_BASE: u32 = 0x40_6028;
pub const CWD_FS: u32 = 0x40_5b00;
pub const CWD_SM_ID_BASE: u32 = 0x40_5b60;
pub const CWD_GPC_TPC_SM_ID_BASE: u32 = 0x40_5ba0;
pub const GPC_UNICAST_BASE: u32 = 0x50_0000;
pub const GPC_STRIDE: u32 = 0x8000;
pub const TPC_IN_GPC_BASE: u32 = 0x4000;
pub const TPC_STRIDE: u32 = 0x800;
pub const PPC_IN_GPC_BASE: u32 = 0x3000;
pub const PPC_STRIDE: u32 = 0x200;
pub const GV100_MAX_SUBCTX: u32 = 64;

pub const SCC_RM_BUNDLE_CB_BASE: u32 = 0x40_8004;
pub const SCC_RM_BUNDLE_CB_SIZE: u32 = 0x40_8008;
pub const SCC_RM_PAGEPOOL_BASE: u32 = 0x40_800c;
pub const SCC_RM_PAGEPOOL: u32 = 0x40_8010;
pub const GPCS_SWDX_RM_BUNDLE_CB_BASE: u32 = 0x41_8e24;
pub const GPCS_SWDX_RM_BUNDLE_CB_SIZE: u32 = 0x41_8e28;
pub const GPCS_GCC_RM_PAGEPOOL_BASE: u32 = 0x41_9004;
pub const GPCS_GCC_RM_PAGEPOOL: u32 = 0x41_9008;
pub const GPCS_ATTRIB_CB_BASE: u32 = 0x41_9e00;
pub const GPCS_ATTRIB_CB_SIZE: u32 = 0x41_9e04;

/// GPU virtual addresses and sizes of the GV100 global GR circular buffers
/// programmed directly to registers by `_nv033774rm(..., 0)` (Row 9 of `_nv033275rm`).
#[derive(Clone, Copy, Debug, Default)]
pub struct GlobalCtxBuffers {
    /// `BUNDLE_CB` GPU VA (e.g. `0x1_0000_6000`), size `0x3000`.
    pub bundle_cb_va: u64,
    pub bundle_cb_size: u32,
    /// `PAGEPOOL` GPU VA (e.g. `0x1_0020_0000`), size `0x2_0000`.
    pub pagepool_va: u64,
    /// `ATTRIBUTE_CB` GPU VA (e.g. `0x1_0100_0000`), size `0x98_2c00`.
    pub attrib_cb_va: u64,
    pub attrib_cb_size: u32,
}

pub const TIMEOUT: NvStatus = NvStatus(0x65);
pub const GENERIC: NvStatus = NvStatus(0xffff);

const MAX_POLLS: u32 = 200_000;

/// Netlist regions and floorsweep geometry replayed by `_nv033275rm` + `_nv033195rm`.
#[derive(Clone, Copy, Debug, Default)]
pub struct GoldenRegions<'a> {
    /// Netlist region 4: 8-byte `(addr, data)` pairs (`GRinfo + 0x68/0x70`).
    pub sw_bundle_init: &'a [u8],
    /// Netlist region 5: 12-byte `(addr, index, value)` triples (`GRinfo + 0x180/0x188`).
    pub sw_ctx_load: &'a [u8],
    /// Netlist region 7: 8-byte `(addr, data)` pairs (`GRinfo + 0x98/0xa0`).
    pub sw_method_init: &'a [u8],
    /// Netlist region 0x1c: 8-byte `(addr, data)` pairs (`GRinfo + 0x78/0x80`).
    pub sw_veid_bundle_init: &'a [u8],
    /// Per-GPC TPC counts (up to 32 GPCs; unused entries are 0) for `_nv033195rm`.
    pub gpc_tpc_counts: [u8; 32],
    /// Active GPC count (`Graphics+c78`) for `CWD_FS` (`0x405b00`).
    pub gpc_count: u8,
    /// Total active TPC count (`Graphics+c90`) for `CWD_FS` (`0x405b00`).
    pub tpc_count: u8,
    /// GP104 (chipHAL 0x1f) floorsweep state; `None` selects the GV100 bodies.
    pub gp104: Option<&'a Gp104Layout>,
}

/// The GRinfo state the GP104 Graphics HAL bodies of the golden commit read
/// (`_nv033193rm`/`_nv033212rm`/`_nv033219rm` products of InitLocked).
#[derive(Clone, Copy, Debug, Default)]
pub struct Gp104Layout {
    /// GRinfo+578 in SM-id order: `gpc << 5 | tpc` (`_nv033219rm`).
    pub sm_order: [u8; 32],
    pub sm_count: u8,
    /// GRinfo+570 record +c (PES units, `_nv032996rm`) per GPC.
    pub pes_count: [u8; 8],
    /// GRinfo+570 record +30.. (PES TPC masks, `_nv032936rm`) per GPC.
    pub pes_masks: [[u8; 3]; 8],
    /// GRinfo+538 (first 32 bytes of the tile map) and GRinfo+544 (row offset).
    pub tile_map: [u8; 32],
    pub tile_row_offset: u8,
}

/// GP104 GRinfo CB sizes as the stock commit programs them (`[O]` mmiotrace-stock-cuda
/// lines 927285-927379, algorithm `[A]` `_nv031685rm`/`_nv033379rm`): +14 beta 0x320,
/// +18 alpha 0xc00, +1c 0x800, +20/+28 GFXP beta 0xba8; GPU+420(0x1e) = 2 TPCs per PES,
/// GPU+420(0x1c) = 3 PES per GPC; `_nv031694rm` token limit 0x900.
pub const GP104_BETA_CB: u32 = 0x320;
pub const GP104_ALPHA_CB: u32 = 0xc00;
pub const GP104_CB_1C: u32 = 0x800;
pub const GP104_BETA_GFXP: u32 = 0xba8;
pub const GP104_PES_TPCS: u32 = 2;
pub const GP104_PES_PER_GPC: u32 = 3;
pub const GP104_TPCS_PER_GPC: u32 = 5;
pub const GP104_GPCS_MAX: u32 = 6;
pub const GP104_BUNDLE_TOKEN_LIMIT: u32 = 0x900;
/// GRinfo+168 (GFXP attribute CB bytes) as `0x419b04` shows it (`0x8000_b36c`).
pub const GP104_ATTRIB_CB_SIZE: u32 = 0x59_b600;
/// `.rodata` 0x5e05d80: map-tile shift per TPC count 1..15 (`_nv033637rm`).
const GP104_TILE_SHIFT: [u32; 15] = [4, 3, 3, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1];

/// Register and delay provider for golden context creation.
pub trait Io {
    fn read32(&mut self, offset: u32) -> u32;
    fn write32(&mut self, offset: u32, value: u32);
    fn delay_us(&mut self, microseconds: u32);
}

/// `_nv033352rm(gpu, gr, phys_addr, 1)` for `ADDR_FBMEM` (VID_MEM, target = 0):
/// `0x8000_0000 | ((phys_addr >> 12) & 0x0fff_ffff)`.
#[inline]
pub const fn inst_block_word_vidmem(phys_addr: u64) -> u32 {
    0x8000_0000 | (((phys_addr >> 12) as u32) & 0x0fff_ffff)
}

/// `_nv041172rm(class_id)`: maps a method-init class ID to its GR class kind:
/// `0` = 3D, `1` = 2D (`0x902d`), `2` = I2M (`0xa140`/`0xcd40`), `3` = Compute, `4` = unknown.
pub const fn method_class_kind(class_id: u16) -> u32 {
    match class_id {
        0xb097 | 0xb197 | 0xc097 | 0xc197 | 0xc397 | 0xc597 | 0xc697 | 0xc797 | 0xc997 | 0xcb97
        | 0xcd97 | 0xce97 => 0,
        0x902d => 1,
        0xa140 | 0xcd40 => 2,
        0xb0c0 | 0xb1c0 | 0xc0c0 | 0xc1c0 | 0xc3c0 | 0xc5c0 | 0xc6c0 | 0xc7c0 | 0xc9c0 | 0xcbc0
        | 0xcdc0 | 0xcec0 => 3,
        _ => 4,
    }
}

/// Polls GR until idle (`_nv033729rm` core check: `0x400700`, `0x409b00`, `0x200`, `0x40060c`).
pub fn wait_gr_idle<I: Io>(io: &mut I) -> NvStatus {
    for _ in 0..MAX_POLLS {
        let _ = io.read32(GR_STATUS);
        let cur = io.read32(GR_CUR_CTX);
        let enabled = (io.read32(PMC_ENABLE) & PMC_ENABLE_GR) != 0;
        if (cur & 0x8000_0000) == 0 || !enabled {
            return NvStatus::OK;
        }
        if (io.read32(GR_ACTIVITY_PENDING) & 1) == 0 {
            return NvStatus::OK;
        }
        io.delay_us(1);
    }
    TIMEOUT
}

/// `_nv031734rm` (slot `+0xf70`): halt FE ctxsw, force FECS/GPCCS/BE clocks,
/// assert & release ctxsw reset (`0x409614 = 0x70` -> `0x770`), restore clocks, unhalt FE.
pub fn ctxsw_reset<I: Io>(io: &mut I) -> NvStatus {
    io.write32(FE_CTXSW_USER_STATE, 0x12);
    let mut halted = false;
    for _ in 0..MAX_POLLS {
        if (io.read32(FE_CTXSW_USER_STATE) & 0x10) == 0 {
            halted = true;
            break;
        }
        io.delay_us(1);
    }
    if !halted {
        return TIMEOUT;
    }

    // Slot +0x1240(1) (_nv031731rm): force FECS/GPCCS/BE clocks on + readback.
    let v = io.read32(FECS_FORCE_CLK);
    io.write32(FECS_FORCE_CLK, v | 0x10);
    let _ = io.read32(FECS_FORCE_CLK);
    let v = io.read32(GPCCS_FORCE_CLK);
    io.write32(GPCCS_FORCE_CLK, v | 0x10);
    let _ = io.read32(GPCCS_FORCE_CLK);
    let v = io.read32(BE_FORCE_CLK);
    io.write32(BE_FORCE_CLK, v | 0x10);
    let _ = io.read32(BE_FORCE_CLK);

    // Slot +0x11a0 (_nv033330rm): ctxsw reset pulse (3 us + readback each).
    io.write32(FECS_CTXSW_RESET_CTL, 0x70);
    io.delay_us(3);
    let _ = io.read32(FECS_CTXSW_RESET_CTL);
    io.write32(FECS_CTXSW_RESET_CTL, 0x770);
    io.delay_us(3);
    let _ = io.read32(FECS_CTXSW_RESET_CTL);

    // Slot +0x1240(0) (_nv031731rm): clear force-clock bit 4 + readback.
    let v = io.read32(FECS_FORCE_CLK);
    io.write32(FECS_FORCE_CLK, v & !0x10);
    let _ = io.read32(FECS_FORCE_CLK);
    let v = io.read32(GPCCS_FORCE_CLK);
    io.write32(GPCCS_FORCE_CLK, v & !0x10);
    let _ = io.read32(GPCCS_FORCE_CLK);
    let v = io.read32(BE_FORCE_CLK);
    io.write32(BE_FORCE_CLK, v & !0x10);
    let _ = io.read32(BE_FORCE_CLK);

    io.write32(FE_CTXSW_USER_STATE, 0x10);
    for _ in 0..MAX_POLLS {
        if (io.read32(FE_CTXSW_USER_STATE) & 0x10) == 0 {
            return NvStatus::OK;
        }
        io.delay_us(1);
    }
    TIMEOUT
}

/// `_nv031605rm`: clears `0x409840 = 0x30`, submits FECS method `0x03` with
/// `inst_block_word_vidmem(inst_block_phys)`, polls `0x409800` for `0x10` (ok) or `0x21` (fail).
pub fn fecs_bind<I: Io>(io: &mut I, inst_block_phys: u64) -> NvStatus {
    let inst_word = inst_block_word_vidmem(inst_block_phys);
    io.write32(FECS_MAILBOX0_CLEAR, 0x30);
    io.write32(FECS_METHOD_DATA, inst_word);
    io.write32(FECS_METHOD_PUSH, FECS_METHOD_BIND);
    for _ in 0..MAX_POLLS {
        let mb0 = io.read32(FECS_MAILBOX0);
        if mb0 == 0x10 {
            return NvStatus::OK;
        }
        if mb0 == 0x21 {
            return GENERIC;
        }
        io.delay_us(1);
    }
    TIMEOUT
}

/// `_nv013582rm` mode 0 (method `0x01`) or mode 2 (method `0x09`):
/// clears `0x409840 = 0x03`, submits FECS method with `inst_block_word_vidmem(inst_block_phys)`,
/// polls `0x409800` for `0x01` (ok) or `0x02` (fail).
pub fn fecs_save<I: Io>(io: &mut I, inst_block_phys: u64, method: u32) -> NvStatus {
    let inst_word = inst_block_word_vidmem(inst_block_phys);
    io.write32(FECS_MAILBOX0_CLEAR, 0x03);
    io.write32(FECS_METHOD_DATA, inst_word);
    io.write32(FECS_METHOD_PUSH, method);
    for _ in 0..MAX_POLLS {
        let mb0 = io.read32(FECS_MAILBOX0);
        if mb0 == 0x01 {
            return NvStatus::OK;
        }
        if mb0 == 0x02 {
            return GENERIC;
        }
        io.delay_us(1);
    }
    TIMEOUT
}

/// `_nv013582rm` mode 2: FECS WFI golden save (method `0x09`).
pub fn fecs_golden_save<I: Io>(io: &mut I, inst_block_phys: u64) -> NvStatus {
    fecs_save(io, inst_block_phys, FECS_METHOD_GOLDEN_SAVE)
}

/// `_nv033702rm`: unloads the scratch context via FECS bind (method `0x03`) +
/// save/unload (method `0x01`), then clears bit 31 of `0x409b00` (`GR_CUR_CTX`).
pub fn fecs_unload_ctx<I: Io>(io: &mut I, inst_block_phys: u64) -> NvStatus {
    let st = fecs_bind(io, inst_block_phys);
    if st != NvStatus::OK {
        return st;
    }
    let st = fecs_save(io, inst_block_phys, FECS_METHOD_SAVE);
    let cur = io.read32(GR_CUR_CTX);
    io.write32(GR_CUR_CTX, cur & 0x7fff_ffff);
    st
}

/// `_nv033774rm(..., 0)` + `_nv031689rm` (Rows 9-10 of `_nv033275rm`):
/// programs global circular buffers (`PAGEPOOL`, `BUNDLE_CB`, `ATTRIBUTE_CB`) and
/// per-PPC CB sizes directly into PGRAPH registers before `sw_bundle_init`.
/// Matches `target/trace/b3-bar0.txt` lines 170373-170505.
pub fn program_global_ctx_buffers<I: Io>(
    io: &mut I,
    regions: &GoldenRegions<'_>,
    cb: &GlobalCtxBuffers,
) {
    if cb.bundle_cb_va == 0 || cb.pagepool_va == 0 || cb.attrib_cb_va == 0 {
        return;
    }
    if let Some(l) = regions.gp104 {
        program_global_ctx_buffers_gp104(io, regions, l, cb);
        return;
    }
    let pagepool_base = (cb.pagepool_va >> 8) as u32;
    let bundle_base = (cb.bundle_cb_va >> 8) as u32;
    let bundle_sz_word = 0x8000_0000 | (cb.bundle_cb_size >> 8);
    let attrib_base = (cb.attrib_cb_va >> 12) as u32;
    let attrib_sz_word = 0x8000_0000 | (cb.attrib_cb_size >> 7);

    // `_nv033774rm(..., 0)` direct register writes (transcript lines 170373-170389).
    io.write32(SCC_RM_PAGEPOOL_BASE, pagepool_base);
    io.write32(SCC_RM_PAGEPOOL, 0x8007_d800);
    io.write32(GPCS_GCC_RM_PAGEPOOL_BASE, pagepool_base);
    io.write32(GPCS_GCC_RM_PAGEPOOL, 0);
    io.write32(SCC_RM_BUNDLE_CB_BASE, bundle_base);
    io.write32(SCC_RM_BUNDLE_CB_SIZE, bundle_sz_word);
    io.write32(GPCS_SWDX_RM_BUNDLE_CB_BASE, bundle_base);
    io.write32(GPCS_SWDX_RM_BUNDLE_CB_SIZE, bundle_sz_word);
    io.write32(0x40_64c8, 0x0180_1680);
    io.write32(0x41_8810, 0x8000_0000 | attrib_base);
    io.write32(0x41_9848, 0x1000_0000 | attrib_base);
    io.write32(0x41_9c2c, 0x1000_0000 | attrib_base);
    io.write32(GPCS_ATTRIB_CB_BASE, attrib_base);
    io.write32(GPCS_ATTRIB_CB_SIZE, attrib_sz_word);
    io.write32(0x40_5830, 0x480);
    io.write32(0x40_585c, 0x800);
    io.write32(0x40_64c4, 0x0200_ffff);

    // `_nv031689rm` -> `_nv031699rm`: per-PPC CB offsets & sizes (3 PPCs per GPC on GV100).
    let gpc_count = usize::from(regions.gpc_count).min(6);
    let mut beta_off = 0x1_e000u32;
    let mut alpha_off = 0u32;
    let mut ppc_global = 0u32;
    for (gpc, &tpc_cnt_u8) in regions.gpc_tpc_counts.iter().enumerate().take(gpc_count) {
        let gpc_base = GPC_UNICAST_BASE + (gpc as u32) * GPC_STRIDE;
        let tpc_cnt = usize::from(tpc_cnt_u8);
        for ppc in 0..3u32 {
            let ppc_base = gpc_base + PPC_IN_GPC_BASE + ppc * PPC_STRIDE;
            let ppc_tpcs = if ppc == 0 && tpc_cnt >= 7 { 3u32 } else { 2u32 };
            io.write32(ppc_base + 0xc0, 0x2730);
            io.write32(ppc_base + 0xf4, beta_off);
            io.write32(ppc_base + 0xf0, 0xd80);
            io.write32(ppc_base + 0xe4, ppc_tpcs * 0x800);
            io.write32(ppc_base + 0xf8, alpha_off);
            io.write32(0x41_8ea0 + ppc_global * 4, 0xd80);
            beta_off += 0x2730;
            alpha_off += ppc_tpcs * 0xc00;
            ppc_global += 1;
        }
    }
    io.write32(0x41_81e4, 0x100);
    io.write32(0x41_befc, 0x100);
    let v = io.read32(0x41_980c);
    io.write32(0x41_980c, v | 0x10);
    let v = io.read32(0x41_be08);
    io.write32(0x41_be08, v | 0x4);
}

fn gp104_pes_mask(l: &Gp104Layout, gpc: usize, pes: usize) -> u32 {
    if gpc < l.pes_masks.len() && pes < 3 {
        u32::from(l.pes_masks[gpc][pes])
    } else {
        0
    }
}

/// `_nv032985rm(gpu, graphics, gpc, tpc, &index)`: the TPCs of the PES units before the
/// one holding `tpc`, plus the TPCs of that unit below it.
fn gp104_tpc_position(l: &Gp104Layout, gpc: usize, tpc: u32) -> u32 {
    let bit = 1u32 << (tpc & 31);
    let mut before = 0u32;
    for pes in 0..3usize {
        let mask = gp104_pes_mask(l, gpc, pes);
        if mask & bit != 0 {
            return before + (mask & bit.wrapping_sub(1)).count_ones();
        }
        before += mask.count_ones();
    }
    tpc
}

/// GP104 `_nv033774rm(..., 0)` body: `_nv031696rm` (pagepool), `_nv031694rm` (bundle CB,
/// `0x4064c8`), `_nv031691rm` (attribute CB at TPCS `+0x300/+0x304`), `_nv031685rm` with
/// the GP104 `+0xb10` hook `_nv033379rm` (per-PES beta/alpha CBs), then `_nv031687rm`
/// (the six read-modify-writes). Matches `[O]` mmiotrace-stock-cuda lines 927285-927393.
#[inline(never)]
fn program_global_ctx_buffers_gp104<I: Io>(
    io: &mut I,
    regions: &GoldenRegions<'_>,
    l: &Gp104Layout,
    cb: &GlobalCtxBuffers,
) {
    let pagepool_base = (cb.pagepool_va >> 8) as u32;
    let bundle_base = (cb.bundle_cb_va >> 8) as u32;
    let bundle_pages = (cb.bundle_cb_size >> 8) & 0xff_ffff;
    let attrib_page = (cb.attrib_cb_va >> 12) as u32;

    // _nv031696rm (pages = 0).
    io.write32(SCC_RM_PAGEPOOL_BASE, pagepool_base);
    io.write32(SCC_RM_PAGEPOOL, 0x8007_d800);
    io.write32(GPCS_GCC_RM_PAGEPOOL_BASE, pagepool_base);
    io.write32(GPCS_GCC_RM_PAGEPOOL, 0);
    // _nv031694rm: state limit = min(param, pages * 8), `_nv032750rm` packing.
    let bundle_sz_word = (bundle_pages & 0x7ff) | 0x8000_0000;
    io.write32(SCC_RM_BUNDLE_CB_BASE, bundle_base);
    io.write32(SCC_RM_BUNDLE_CB_SIZE, bundle_sz_word);
    io.write32(GPCS_SWDX_RM_BUNDLE_CB_BASE, bundle_base);
    io.write32(GPCS_SWDX_RM_BUNDLE_CB_SIZE, bundle_sz_word);
    let state_limit = bundle_pages.wrapping_mul(8);
    io.write32(
        0x40_64c8,
        (state_limit & 0x1fff) << 16 | (GP104_BUNDLE_TOKEN_LIMIT & 0x1fff),
    );
    // _nv031691rm: GPCS +0x810, TPCS +0x48/+0x42c/+0x300/+0x304.
    let attrib = attrib_page & 0x0fff_ffff;
    io.write32(0x41_8810, attrib | 0x8000_0000);
    io.write32(0x41_9848, attrib | 0x1000_0000);
    io.write32(0x41_9c2c, attrib | 0x1000_0000);
    io.write32(0x41_9b00, attrib_page);
    // GRinfo+168 (GFXP size); never more than the caller mapped.
    let attrib_size = GP104_ATTRIB_CB_SIZE.min(cb.attrib_cb_size);
    io.write32(0x41_9b04, ((attrib_size >> 7) & 0x1f_ffff) | 0x8000_0000);
    // _nv031685rm (GFXP sizes: +20/+28).
    io.write32(0x40_5830, GP104_BETA_CB & 0x3f_ffff);
    io.write32(0x40_585c, GP104_CB_1C & 0xffff);
    io.write32(0x40_64c4, GP104_CB_1C << 14 | 0xffff);
    let gpc_count = usize::from(regions.gpc_count).min(l.pes_count.len());
    let mut beta_off = u32::from(regions.tpc_count).wrapping_mul(GP104_ALPHA_CB);
    let mut alpha_off = 0u32;
    let mut pes_row = 0x3a8u32;
    for gpc in 0..gpc_count {
        let gpc_base = GPC_UNICAST_BASE + (gpc as u32) * GPC_STRIDE;
        let mut slot = pes_row << 2;
        for pes in 0..usize::from(l.pes_count[gpc]).min(3) {
            let ppc_base = gpc_base + PPC_IN_GPC_BASE + (pes as u32) * PPC_STRIDE;
            let pes_tpcs = gp104_pes_mask(l, gpc, pes).count_ones();
            let beta = GP104_BETA_CB.wrapping_mul(GP104_PES_TPCS) & 0x3f_ffff;
            io.write32(
                ppc_base + 0xc0,
                GP104_BETA_GFXP.wrapping_mul(GP104_PES_TPCS) & 0x3f_ffff,
            );
            // +0xb10 `_nv033379rm`: GPC +0xc44 + 4 * pes.
            io.write32(gpc_base + 0xc44 + (pes as u32) * 4, beta);
            io.write32(ppc_base + 0xf4, beta_off & 0x3f_ffff);
            io.write32(ppc_base + 0xf0, beta);
            beta_off = beta_off.wrapping_add(GP104_PES_TPCS.wrapping_mul(GP104_BETA_GFXP));
            // +0xe20 `_nv033349rm`: PPC +0xe4.
            io.write32(ppc_base + 0xe4, GP104_CB_1C.wrapping_mul(pes_tpcs) & 0xffff);
            io.write32(ppc_base + 0xf8, alpha_off & 0x3f_ffff);
            alpha_off = alpha_off.wrapping_add(pes_tpcs.wrapping_mul(GP104_ALPHA_CB));
            io.write32(0x41_8000 + slot, beta);
            slot += 4;
        }
        pes_row += GP104_PES_PER_GPC;
    }
    io.write32(0x41_81e4, 0x100);
    io.write32(0x41_befc, 0x100);
    // _nv031687rm: reads first, then the writes.
    let c6c = io.read32(0x41_8c6c);
    let c00 = io.read32(0x41_9c00);
    let pd = io.read32(0x40_64c0);
    let cwd = io.read32(0x40_5800);
    let be08 = io.read32(0x41_be08);
    let tpc0c = io.read32(0x41_980c);
    io.write32(0x41_980c, tpc0c | 0x10);
    io.write32(0x41_be08, be08 | 0x4);
    io.write32(0x40_64c0, pd | 0x8000_0000);
    io.write32(0x40_5800, cwd | 0x0800_0000);
    io.write32(0x41_8c6c, c6c | 1);
    io.write32(0x41_9c00, c00 | 8);
}

/// GP104 `_nv033196rm`: `_nv033400rm` with `+0xa88 = _nv033407rm` (TPC `+0x698`, GPC
/// `+0xc10`, TPC `+0x88`), `_nv033195rm` (CWD/PD counts, `+0xe98 = _nv033637rm` map tiles,
/// `0x4064d0` table from `_nv033149rm`, `0x406500`, `CWD_FS`), `+0xa78 = _nv033312rm`
/// (`0x4041c4`) and `+0xa80 = _nv033309rm` (SM tables). Matches `[O]` lines 927394-927499.
#[inline(never)]
fn program_cwd_floorsweep_gp104<I: Io>(io: &mut I, regions: &GoldenRegions<'_>, l: &Gp104Layout) {
    let gpc_count = usize::from(regions.gpc_count).min(l.pes_count.len());
    let sm_count = usize::from(l.sm_count).min(l.sm_order.len());

    // _nv033400rm -> _nv033407rm: the registers take the TPC's position among the
    // GPC's PES units (+0xa90 `_nv032985rm`), the tables below the logical TPC.
    for (sm, &entry) in l.sm_order.iter().enumerate().take(sm_count) {
        let gpc = u32::from(entry >> 5);
        let tpc = gp104_tpc_position(l, gpc as usize, u32::from(entry & 0x1f));
        let gpc_base = GPC_UNICAST_BASE + gpc * GPC_STRIDE;
        let tpc_base = gpc_base + TPC_IN_GPC_BASE + tpc * TPC_STRIDE;
        io.write32(tpc_base + 0x698, sm as u32 & 0xffff);
        io.write32(gpc_base + 0xc10 + tpc * 4, sm as u32 & 0xff);
        io.write32(tpc_base + 0x088, sm as u32 & 0xffff);
    }

    // _nv033195rm: CWD and PD per-GPC TPC counts.
    for word_idx in 0..4usize {
        let base = word_idx * 8;
        let mut packed = 0u32;
        for lane in 0..8usize {
            let cnt = u32::from(regions.gpc_tpc_counts[base + lane] & 0xf);
            packed |= cnt << (lane * 4);
        }
        io.write32(CWD_GPC_TPC_ID_BASE + (word_idx as u32) * 4, packed);
    }
    for word_idx in 0..4usize {
        let base = word_idx * 8;
        let mut packed = 0u32;
        for lane in 0..8usize {
            let cnt = u32::from(regions.gpc_tpc_counts[base + lane] & 0xf);
            packed |= cnt << (lane * 4);
        }
        io.write32(PD_GPC_TPC_ID_BASE + (word_idx as u32) * 4, packed);
    }

    // +0xe98 _nv033637rm: tile map.
    let tpcs = u32::from(regions.tpc_count);
    let t = &l.tile_map;
    let pack6 = |i: usize| -> u32 {
        let mut w = 0u32;
        for k in 0..6usize {
            if i + k < t.len() {
                w |= u32::from(t[i + k] & 7) << (5 * k);
            }
        }
        w
    };
    let words = [
        pack6(0),
        pack6(6),
        pack6(12),
        pack6(18),
        pack6(24),
        u32::from(t[30] & 7) | u32::from(t[31] & 7) << 5,
    ];
    let row = u32::from(l.tile_row_offset) | (tpcs & 0xff) << 8;
    io.write32(0x41_8bb8, row);
    for (i, &w) in words.iter().enumerate() {
        io.write32(0x41_8b08 + (i as u32) * 4, w);
    }
    let mut shift = 0u32;
    let mut scaled = tpcs;
    if tpcs.wrapping_sub(1) < 15 {
        shift = GP104_TILE_SHIFT[(tpcs - 1) as usize];
        scaled = tpcs << shift;
    }
    if scaled != 0 {
        io.write32(
            0x41_bfd0,
            ((0x20 % scaled) & 0x1f) << 24 | (scaled & 0x1f) << 16 | row | shift << 21,
        );
        io.write32(
            0x41_bfe4,
            ((0x800 % scaled) & 0x1f) << 25
                | ((0x80 % scaled) & 0x1f) << 5
                | ((0x100 % scaled) & 0x1f) << 10
                | ((0x40 % scaled) & 0x1f)
                | ((0x200 % scaled) & 0x1f) << 15
                | ((0x400 % scaled) & 0x1f) << 20,
        );
        for (i, &w) in words.iter().enumerate() {
            io.write32(0x41_bf00 + (i as u32) * 4, w);
        }
        io.write32(0x40_78bc, row);
        for (i, &w) in words.iter().enumerate() {
            io.write32(0x40_780c + (i as u32) * 4, w);
        }
    }

    // GRinfo+568 (`_nv033193rm` -> `_nv033149rm`): per GPC, the low TPCs of each PES above
    // the smallest non-empty PES size (GPU+420(0x1e) when smaller).
    let mut least = GP104_PES_TPCS;
    for gpc in 0..gpc_count {
        for pes in 0..3usize {
            let n = gp104_pes_mask(l, gpc, pes).count_ones();
            if n != 0 && n < least {
                least = n;
            }
        }
    }
    let mut extra = [0u8; 32];
    for (gpc, slot) in extra.iter_mut().enumerate().take(gpc_count) {
        let mut acc = 0u32;
        for pes in 0..usize::from(l.pes_count[gpc]).min(3) {
            let full = gp104_pes_mask(l, gpc, pes);
            let mut kept = full;
            let mut n = full.count_ones();
            while n > least {
                kept &= kept.wrapping_sub(1);
                n -= 1;
            }
            acc |= kept ^ full;
        }
        *slot = acc as u8;
    }
    for k in 0..8usize {
        let w = u32::from(extra[4 * k])
            | u32::from(extra[4 * k + 1]) << 8
            | u32::from(extra[4 * k + 2]) << 16
            | u32::from(extra[4 * k + 3]) << 24;
        io.write32(0x40_64d0 + (k as u32) * 4, w);
    }
    io.write32(0x40_6500, 0);
    io.write32(CWD_FS, (tpcs & 0xff) << 8 | u32::from(regions.gpc_count));

    // +0xa78 _nv033312rm: per-GPC TPC masks at GPU+420(0x17) bits each.
    let mut tpc_masks = 0u32;
    for gpc in 0..gpc_count {
        let mut m = 0u32;
        for pes in 0..3usize {
            m |= gp104_pes_mask(l, gpc, pes);
        }
        tpc_masks |= m << ((gpc as u32 * GP104_TPCS_PER_GPC) & 31);
    }
    io.write32(0x40_41c4, tpc_masks);

    // +0xa80 _nv033309rm.
    let mut inverse = [0u32; 16];
    let words_needed = if sm_count == 0 {
        0
    } else {
        ((sm_count - 1) >> 2) + 1
    };
    for w in 0..words_needed {
        let mut packed = 0u32;
        for lane in 0..4usize {
            let sm = w * 4 + lane;
            if sm >= sm_count {
                break;
            }
            let entry = l.sm_order[sm];
            let gpc = u32::from(entry >> 5);
            let tpc = u32::from(entry & 0x1f);
            packed |= ((gpc & 0xf) << 4 | (tpc & 0xf)) << (lane * 8);
            let idx = ((tpc >> 2) & 1) * GP104_GPCS_MAX + gpc;
            if let Some(slot) = inverse.get_mut(idx as usize) {
                *slot |= (sm as u32) << ((tpc & 3) * 8);
            }
        }
        io.write32(CWD_SM_ID_BASE + (w as u32) * 4, packed);
    }
    for (i, &w) in inverse.iter().enumerate() {
        io.write32(CWD_GPC_TPC_SM_ID_BASE + (i as u32) * 4, w);
    }
}

/// `_nv033196rm` (`_nv033195rm` + `_nv033400rm`/`_nv033409rm` + `_nv033310rm`):
/// programs per-TPC/GPC SM ID registers, CWD/PD per-GPC TPC counts (`0x405870..0x40587c`,
/// `0x406028..0x406034`), `CWD_FS` (`0x405b00 = (tpc_count << 8) | gpc_count`),
/// and CWD SM ID lookup tables (`0x405b60..`, `0x405ba0..0x405bdc`).
pub fn program_cwd_floorsweep<I: Io>(io: &mut I, regions: &GoldenRegions<'_>) {
    if regions.gpc_count == 0 {
        return;
    }
    if let Some(l) = regions.gp104 {
        program_cwd_floorsweep_gp104(io, regions, l);
        return;
    }
    let gpc_count = usize::from(regions.gpc_count).min(32);

    // `_nv033400rm` -> `_nv033409rm`: program per-GPC/TPC SM IDs.
    let mut sm_id = 0u32;
    let mut cwd_sm_words = [0u32; 16];
    let mut inv_sm_words = [0u32; 16];
    for (gpc, &tpc_cnt_u8) in regions.gpc_tpc_counts.iter().enumerate().take(gpc_count) {
        let tpc_cnt = usize::from(tpc_cnt_u8);
        let gpc_base = GPC_UNICAST_BASE + (gpc as u32) * GPC_STRIDE;
        for tpc in 0..tpc_cnt {
            let tpc_base = gpc_base + TPC_IN_GPC_BASE + (tpc as u32) * TPC_STRIDE;
            io.write32(tpc_base + 0x608, sm_id);
            io.write32(gpc_base + 0xc10 + (tpc as u32) * 4, sm_id & 0xff);
            io.write32(tpc_base + 0x088, sm_id);

            let word = (sm_id / 4) as usize;
            let lane = (sm_id % 4) * 8;
            if word < cwd_sm_words.len() {
                cwd_sm_words[word] |= (((gpc as u32) & 0xf) << 4 | ((tpc as u32) & 0xf)) << lane;
            }
            let inv_idx = (tpc >> 2) * gpc_count + gpc;
            if inv_idx < inv_sm_words.len() {
                inv_sm_words[inv_idx] |= (sm_id & 0xff) << ((tpc & 3) * 8);
            }
            sm_id += 1;
        }
    }

    // `_nv033195rm`: CWD and PD per-GPC TPC counts.
    for word_idx in 0..4usize {
        let base = word_idx * 8;
        let mut packed = 0u32;
        for lane in 0..8usize {
            let cnt = u32::from(regions.gpc_tpc_counts[base + lane] & 0xf);
            packed |= cnt << (lane * 4);
        }
        io.write32(CWD_GPC_TPC_ID_BASE + (word_idx as u32) * 4, packed);
        io.write32(PD_GPC_TPC_ID_BASE + (word_idx as u32) * 4, packed);
    }
    io.write32(
        CWD_FS,
        (u32::from(regions.tpc_count) << 8) | u32::from(regions.gpc_count),
    );

    // `_nv033310rm` (slot +0xa80): CWD SM-to-GPC/TPC and inverse GPC/TPC-to-SM tables.
    let num_sm_words = if sm_id == 0 {
        0
    } else {
        (((sm_id - 1) >> 2) + 1).min(16) as usize
    };
    for (i, &w) in cwd_sm_words.iter().enumerate().take(num_sm_words) {
        io.write32(CWD_SM_ID_BASE + (i as u32) * 4, w);
    }
    for (i, &w) in inv_sm_words.iter().enumerate() {
        io.write32(CWD_GPC_TPC_SM_ID_BASE + (i as u32) * 4, w);
    }
}

fn wait_fe_bundle_ready<I: Io>(io: &mut I) -> NvStatus {
    for _ in 0..MAX_POLLS {
        if (io.read32(GR_STATUS) & 4) == 0 {
            return NvStatus::OK;
        }
        io.delay_us(1);
    }
    TIMEOUT
}

fn replay_bundle_list<I: Io>(io: &mut I, list: &[u8]) -> NvStatus {
    let mut last_data = 0u32;
    let mut first = true;
    for chunk in list.as_chunks::<8>().0 {
        let addr = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let data = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
        if first || data != last_data {
            io.write32(FE_BUNDLE_DATA, data);
            last_data = data;
            first = false;
        }
        io.write32(FE_BUNDLE_ADDR, addr);
        let st = if (addr as i16) == -0x1f00 {
            wait_gr_idle(io)
        } else {
            wait_fe_bundle_ready(io)
        };
        if st != NvStatus::OK {
            return st;
        }
    }
    NvStatus::OK
}

/// `_nv033228rm` (slot +0x1148) + `_nv033739rm` (slot +0x1150):
/// for every `sw_veid_bundle_init` entry with `(addr as i16) != -0x1f00`,
/// broadcasts `addr | ((veid & 0x3f) << 20)` across all 64 GV100 VEIDs;
/// for `(addr as i16) == -0x1f00` (`0xe100`), writes `addr` once and waits for GR idle.
fn replay_veid_bundle_list<I: Io>(io: &mut I, list: &[u8]) -> NvStatus {
    let mut last_data = 0u32;
    let mut first = true;
    for chunk in list.as_chunks::<8>().0 {
        let addr = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let data = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
        if first || data != last_data {
            io.write32(FE_BUNDLE_DATA, data);
            last_data = data;
            first = false;
        }
        if (addr as i16) == -0x1f00 {
            io.write32(FE_BUNDLE_ADDR, addr);
            let st = wait_gr_idle(io);
            if st != NvStatus::OK {
                return st;
            }
        } else {
            for veid in 0..GV100_MAX_SUBCTX {
                io.write32(FE_BUNDLE_ADDR, addr | ((veid & 0x3f) << 20));
                let st = wait_fe_bundle_ready(io);
                if st != NvStatus::OK {
                    return st;
                }
            }
        }
    }
    NvStatus::OK
}

/// `_nv033275rm`: replays `sw_ctx_load`, global CBs, `sw_bundle_init`,
/// `sw_veid_bundle_init`, and `sw_method_init` onto the bound Graphics context.
pub fn replay_init_lists<I: Io>(
    io: &mut I,
    regions: &GoldenRegions<'_>,
    global_cbs: &GlobalCtxBuffers,
) -> NvStatus {
    let st = wait_gr_idle(io);
    if st != NvStatus::OK {
        return st;
    }

    // sw_ctx_load (netlist region 5): 12-byte (addr, index, value) triples.
    for chunk in regions.sw_ctx_load.as_chunks::<12>().0 {
        let addr = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let value = u32::from_le_bytes([chunk[8], chunk[9], chunk[10], chunk[11]]);
        io.write32(addr, value);
    }

    // Slot +0xbb0 (_nv033574rm).
    let r = io.read32(0x41_9bd8);
    io.write32(0x41_9bd8, (r & 0xffff_f8ff) | 0x300);

    let st = wait_gr_idle(io);
    if st != NvStatus::OK {
        return st;
    }

    // Save & clear 0x404154.
    let saved_404154 = io.read32(FE_CTXSW_HALT_REG);
    let _ = io.read32(FE_CTXSW_HALT_REG);
    io.write32(FE_CTXSW_HALT_REG, 0);

    // Row 9 & 10: `_nv033774rm(..., 0)` global CBs + `_nv031689rm` per-PPC CBs.
    program_global_ctx_buffers(io, regions, global_cbs);

    // Slot +0xa48 (_nv033196rm -> _nv033195rm): CWD/PD floorsweep + SM ID tables.
    program_cwd_floorsweep(io, regions);

    let st = wait_gr_idle(io);
    if st != NvStatus::OK {
        return st;
    }

    // Slot +0x1248(0) (_nv033490rm): clear bits 18:17 of 0x400088.
    let clk = io.read32(GR_CLK_GATE_CTRL);
    io.write32(GR_CLK_GATE_CTRL, clk & 0xfff9_ffff);

    // Enable bundle broadcast and replay sw_bundle_init + sw_veid_bundle_init.
    io.write32(FE_BUNDLE_CONFIG, 0x8000_0000);
    let st = replay_bundle_list(io, regions.sw_bundle_init);
    if st != NvStatus::OK {
        io.write32(FE_BUNDLE_CONFIG, 0);
        let clk = io.read32(GR_CLK_GATE_CTRL);
        io.write32(GR_CLK_GATE_CTRL, clk | 0x6_0000);
        io.write32(FE_CTXSW_HALT_REG, saved_404154);
        return st;
    }
    let st = replay_veid_bundle_list(io, regions.sw_veid_bundle_init);
    io.write32(FE_BUNDLE_CONFIG, 0);
    if st != NvStatus::OK {
        let clk = io.read32(GR_CLK_GATE_CTRL);
        io.write32(GR_CLK_GATE_CTRL, clk | 0x6_0000);
        io.write32(FE_CTXSW_HALT_REG, saved_404154);
        return st;
    }

    let st = wait_gr_idle(io);
    if st != NvStatus::OK {
        let clk = io.read32(GR_CLK_GATE_CTRL);
        io.write32(GR_CLK_GATE_CTRL, clk | 0x6_0000);
        io.write32(FE_CTXSW_HALT_REG, saved_404154);
        return st;
    }

    // Slot +0x1248(1) (_nv033490rm) & restore 0x404154.
    let clk = io.read32(GR_CLK_GATE_CTRL);
    io.write32(GR_CLK_GATE_CTRL, clk | 0x6_0000);
    io.write32(FE_CTXSW_HALT_REG, saved_404154);

    // sw_method_init (netlist region 7): 8-byte (addr, data) pairs.
    let mut last_data = 0u32;
    let mut first = true;
    for chunk in regions.sw_method_init.as_chunks::<8>().0 {
        let addr = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let data = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
        if method_class_kind(addr as u16) == 4 {
            continue;
        }
        if first || data != last_data {
            io.write32(FE_METHOD_DATA, data);
            last_data = data;
            first = false;
        }
        io.write32(FE_METHOD_ADDR, addr | 0x8000_0000);
    }

    // Slot +0x1008 (_nv031591rm). GV100 takes the +0x1010/+0x1018 bodies (GV100
    // transcript); GP104 takes only +0xfe8 `_nv031800rm` (TPCS +0x23c &= ~0x14,
    // `[O]` mmiotrace-stock-cuda line 931442), then +0x1030/+0x1028.
    if regions.gp104.is_some() {
        let r = io.read32(0x41_9a3c);
        io.write32(0x41_9a3c, r & 0xffff_ffeb);
    } else {
        let r = io.read32(0x41_8800);
        io.write32(0x41_8800, r | 0x20_0000);
        let r = io.read32(0x41_be10);
        io.write32(0x41_be10, r | 0x80_0000);
    }
    let r = io.read32(0x40_8804);
    io.write32(0x40_8804, r | 0x400_0000);

    wait_gr_idle(io)
}

/// Diagnostic outcome of [`create_golden_diag`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoldenOutcome {
    pub status: NvStatus,
    /// Step where execution stopped (or `7` on full completion):
    /// `1` = pre-idle, `2` = ctxsw_reset, `3` = fecs_bind, `4` = replay_init_lists,
    /// `5` = fecs_golden_save, `6` = fecs_unload_ctx, `7` = post-idle / done.
    pub step: u32,
    pub fecs_mailbox0: u32,
    pub gr_status: u32,
}

/// Complete GV100 golden context creation sequence with per-step diagnostics.
pub fn create_golden_diag<I: Io>(
    io: &mut I,
    inst_block_phys: u64,
    regions: &GoldenRegions<'_>,
    global_cbs: &GlobalCtxBuffers,
) -> GoldenOutcome {
    let finish = |io: &mut I, status: NvStatus, step: u32| GoldenOutcome {
        status,
        step,
        fecs_mailbox0: io.read32(FECS_MAILBOX0),
        gr_status: io.read32(GR_STATUS),
    };
    let st = wait_gr_idle(io);
    if st != NvStatus::OK {
        return finish(io, st, 1);
    }
    let st = ctxsw_reset(io);
    if st != NvStatus::OK {
        return finish(io, st, 2);
    }
    let st = fecs_bind(io, inst_block_phys);
    if st != NvStatus::OK {
        return finish(io, st, 3);
    }
    let st = replay_init_lists(io, regions, global_cbs);
    if st != NvStatus::OK {
        return finish(io, st, 4);
    }
    let st = fecs_golden_save(io, inst_block_phys);
    if st != NvStatus::OK {
        return finish(io, st, 5);
    }
    // `_nv033702rm`: unload scratch context and clear GR_CUR_CTX valid bit 31.
    let st = fecs_unload_ctx(io, inst_block_phys);
    if st != NvStatus::OK {
        return finish(io, st, 6);
    }
    let st = wait_gr_idle(io);
    finish(io, st, 7)
}

/// Complete GV100 golden context creation sequence:
/// 1. `wait_gr_idle`
/// 2. `ctxsw_reset` (`_nv031734rm`)
/// 3. `fecs_bind` (`_nv031605rm`)
/// 4. `replay_init_lists` (`_nv033275rm`)
/// 5. `fecs_golden_save` (`_nv013582rm` mode 2)
/// 6. `fecs_unload_ctx` (`_nv033702rm`)
/// 7. `wait_gr_idle`
///
/// The caller must have initialized `inst_block_phys` with a valid GV100 V2 page directory
/// (`0x200/0x204`, `0x208`, `0x298/0x2a0..`) mapping the target VRAM context buffer at a GPU VA,
/// committed `NV_RAMIN_ENGINE_WFI_PTR_LO/HI` (`0x210/0x214`) to `(va & !0xfff) | 4` (`MODE_VIRTUAL`),
/// set `RAMFC + 0xac |= 0x1_0000`, flushed the MMU TLB, and written `1` to `ctx_buf + 0x1c`.
pub fn create_golden<I: Io>(
    io: &mut I,
    inst_block_phys: u64,
    regions: &GoldenRegions<'_>,
) -> NvStatus {
    create_golden_diag(io, inst_block_phys, regions, &GlobalCtxBuffers::default()).status
}

#[cfg(test)]
mod tests {
    use super::*;
    extern crate std;
    use std::vec::Vec;

    struct FakeGr {
        writes: Vec<(u32, u32)>,
        last_fecs_method: u32,
        fail_save: bool,
    }

    impl FakeGr {
        fn new() -> Self {
            Self {
                writes: Vec::new(),
                last_fecs_method: 0,
                fail_save: false,
            }
        }
    }

    impl Io for FakeGr {
        fn read32(&mut self, offset: u32) -> u32 {
            match offset {
                GR_STATUS => 0,
                GR_CUR_CTX => 0x807f_db90,
                PMC_ENABLE => PMC_ENABLE_GR,
                GR_ACTIVITY_PENDING => 0,
                FE_CTXSW_USER_STATE => 0,
                FE_CTXSW_HALT_REG => 0x1800,
                GR_CLK_GATE_CTRL => 0xfe07_bfe7,
                FECS_MAILBOX0 => match self.last_fecs_method {
                    FECS_METHOD_BIND => 0x10,
                    FECS_METHOD_GOLDEN_SAVE | FECS_METHOD_SAVE => {
                        if self.fail_save {
                            0x02
                        } else {
                            0x01
                        }
                    }
                    _ => 0,
                },
                _ => 0,
            }
        }
        fn write32(&mut self, offset: u32, value: u32) {
            self.writes.push((offset, value));
            if offset == FECS_METHOD_PUSH {
                self.last_fecs_method = value;
            }
        }
        fn delay_us(&mut self, _microseconds: u32) {}
    }

    #[test]
    fn inst_block_word_matches_gv100_transcript() {
        // Observed [T]: instance block 0x7_fdb9_0000 -> 0x807f_db90.
        assert_eq!(inst_block_word_vidmem(0x7_fdb9_0000), 0x807f_db90);
    }

    #[test]
    fn method_class_kind_matches_nv041172rm() {
        assert_eq!(method_class_kind(0xc397), 0); // Volta 3D
        assert_eq!(method_class_kind(0x902d), 1); // 2D
        assert_eq!(method_class_kind(0xa140), 2); // I2M
        assert_eq!(method_class_kind(0xc3c0), 3); // Volta Compute
        assert_eq!(method_class_kind(0x1234), 4); // Unknown
    }

    #[test]
    fn create_golden_emits_exact_fecs_and_list_sequence() {
        let mut ctx_load = [0u8; 12];
        ctx_load[0..4].copy_from_slice(&0x40_5000u32.to_le_bytes());
        ctx_load[8..12].copy_from_slice(&0xdead_beefu32.to_le_bytes());

        let mut bundle = [0u8; 16];
        bundle[0..4].copy_from_slice(&0x0001_0004u32.to_le_bytes());
        bundle[4..8].copy_from_slice(&0x1111_2222u32.to_le_bytes());
        bundle[8..12].copy_from_slice(&0x0001_0008u32.to_le_bytes());
        bundle[12..16].copy_from_slice(&0x1111_2222u32.to_le_bytes()); // same data -> deduped

        let mut methods = [0u8; 16];
        methods[0..4].copy_from_slice(&0x0001_c3c0u32.to_le_bytes());
        methods[4..8].copy_from_slice(&0x5555_6666u32.to_le_bytes());
        methods[8..12].copy_from_slice(&0x0001_1234u32.to_le_bytes()); // unknown class -> skipped
        methods[12..16].copy_from_slice(&0x7777_8888u32.to_le_bytes());

        let mut veid_bundle = [0u8; 16];
        veid_bundle[0..4].copy_from_slice(&0x0001_000cu32.to_le_bytes()); // normal -> 64 VEIDs
        veid_bundle[4..8].copy_from_slice(&0x3333_4444u32.to_le_bytes());
        veid_bundle[8..12].copy_from_slice(&0x0001_e100u32.to_le_bytes()); // 0xe100 -> once + wait_idle
        veid_bundle[12..16].copy_from_slice(&0x0200_0001u32.to_le_bytes());

        let mut gpc_tpc_counts = [0u8; 32];
        gpc_tpc_counts[..6].copy_from_slice(&[7, 7, 7, 6, 7, 6]);
        let regions = GoldenRegions {
            sw_bundle_init: &bundle,
            sw_ctx_load: &ctx_load,
            sw_method_init: &methods,
            sw_veid_bundle_init: &veid_bundle,
            gpc_tpc_counts,
            gpc_count: 6,
            tpc_count: 40,
            gp104: None,
        };
        let global_cbs = GlobalCtxBuffers {
            bundle_cb_va: 0x1_0000_6000,
            bundle_cb_size: 0x3000,
            pagepool_va: 0x1_0020_0000,
            attrib_cb_va: 0x1_0100_0000,
            attrib_cb_size: 0x98_2c00,
        };
        let mut gr = FakeGr::new();
        let out = create_golden_diag(&mut gr, 0x7_fdb9_0000, &regions, &global_cbs);
        assert_eq!(out.status, NvStatus::OK);
        assert_eq!(out.step, 7);

        // Verify global circular buffers (_nv033774rm + _nv031689rm).
        assert!(gr.writes.contains(&(SCC_RM_BUNDLE_CB_BASE, 0x0100_0060)));
        assert!(gr.writes.contains(&(SCC_RM_BUNDLE_CB_SIZE, 0x8000_0030)));
        assert!(gr.writes.contains(&(SCC_RM_PAGEPOOL_BASE, 0x0100_2000)));
        assert!(gr.writes.contains(&(SCC_RM_PAGEPOOL, 0x8007_d800)));
        assert!(gr.writes.contains(&(GPCS_ATTRIB_CB_BASE, 0x0010_1000)));
        assert!(gr.writes.contains(&(GPCS_ATTRIB_CB_SIZE, 0x8001_3058)));
        assert!(gr.writes.contains(&(0x50_30c0, 0x2730)));
        assert!(gr.writes.contains(&(0x50_30f4, 0x1_e000)));

        // Verify FECS bind uses 0x409840 = 0x30 and 0x807fdb90.
        assert!(gr.writes.contains(&(FECS_MAILBOX0_CLEAR, 0x30)));
        assert!(gr.writes.contains(&(FECS_METHOD_DATA, 0x807f_db90)));
        assert!(gr.writes.contains(&(FECS_METHOD_PUSH, FECS_METHOD_BIND)));
        // Verify sw_ctx_load write.
        assert!(gr.writes.contains(&(0x40_5000, 0xdead_beef)));
        // Verify CWD floorsweep + SM ID tables (_nv033195rm + _nv033409rm + _nv033310rm).
        assert!(gr.writes.contains(&(CWD_GPC_TPC_ID_BASE, 0x0067_6777)));
        assert!(gr.writes.contains(&(CWD_FS, (40 << 8) | 6)));
        assert!(gr.writes.contains(&(CWD_SM_ID_BASE, 0x0302_0100)));
        assert!(gr.writes.contains(&(CWD_GPC_TPC_SM_ID_BASE, 0x0302_0100)));
        // Verify sw_veid_bundle_init broadcasts 64 VEIDs for non-0xe100 + 1 write for 0xe100.
        let veid_writes = gr
            .writes
            .iter()
            .filter(|&&(a, v)| a == FE_BUNDLE_ADDR && (v & 0xffff) == 0x000c)
            .count();
        assert_eq!(veid_writes, 64);
        assert!(gr
            .writes
            .contains(&(FE_BUNDLE_ADDR, 0x0001_000c | (63 << 20))));
        assert!(gr.writes.contains(&(FE_BUNDLE_ADDR, 0x0001_e100)));
        // Verify bundle data written once for sw_bundle_init (deduped) + twice for sw_veid_bundle_init.
        let bundle_data_writes = gr
            .writes
            .iter()
            .filter(|&&(a, _)| a == FE_BUNDLE_DATA)
            .count();
        assert_eq!(bundle_data_writes, 3);
        assert!(gr.writes.contains(&(FE_BUNDLE_ADDR, 0x0001_0004)));
        assert!(gr.writes.contains(&(FE_BUNDLE_ADDR, 0x0001_0008)));
        // Verify valid method written with bit 31 set, unknown class skipped.
        assert!(gr.writes.contains(&(FE_METHOD_ADDR, 0x8001_c3c0)));
        assert!(!gr
            .writes
            .iter()
            .any(|&(a, v)| a == FE_METHOD_ADDR && (v & 0xffff) == 0x1234));
        // Verify 0x404154 restored to 0x1800.
        assert!(gr.writes.contains(&(FE_CTXSW_HALT_REG, 0x1800)));
        // Verify FECS golden save (0x09) and unload (_nv033702rm: 0x01 + GR_CUR_CTX bit 31 cleared).
        assert!(gr.writes.contains(&(FECS_MAILBOX0_CLEAR, 0x03)));
        assert!(gr
            .writes
            .contains(&(FECS_METHOD_PUSH, FECS_METHOD_GOLDEN_SAVE)));
        assert!(gr.writes.contains(&(FECS_METHOD_PUSH, FECS_METHOD_SAVE)));
        assert!(gr.writes.contains(&(GR_CUR_CTX, 0x007f_db90)));
    }

    #[test]
    fn fecs_golden_save_reports_failure() {
        let mut gr = FakeGr::new();
        gr.fail_save = true;
        let st = create_golden(&mut gr, 0x7_fdb9_0000, &GoldenRegions::default());
        assert_eq!(st, GENERIC);
    }
    /// Register reads for the GP104 golden commit, as the stock trace answered them.
    struct Gp104Regs {
        writes: Vec<(u32, u32)>,
    }

    impl Io for Gp104Regs {
        fn read32(&mut self, offset: u32) -> u32 {
            match offset {
                0x41_8c6c => 0x0044_1001,
                0x41_9c00 => 0x9a,
                0x40_64c0 => 0x8040_0140,
                0x40_5800 => 0x8f80_03bf,
                0x41_be08 => 0x4,
                0x41_980c => 0x10,
                _ => 0,
            }
        }
        fn write32(&mut self, offset: u32, value: u32) {
            self.writes.push((offset, value));
        }
        fn delay_us(&mut self, _microseconds: u32) {}
    }

    /// The P104-100 floorsweep: GPC0 3 TPCs (PES masks 5, 2), GPC1-3 4 TPCs (1, 0xa, 4),
    /// SM order and tile map as `_nv033219rm`/`_nv033211rm` build them.
    fn p104_layout() -> Gp104Layout {
        let mut l = Gp104Layout {
            sm_count: 15,
            tile_row_offset: 6,
            ..Default::default()
        };
        let order: [(u8, u8); 15] = [
            (1, 1),
            (2, 1),
            (3, 1),
            (0, 0),
            (1, 0),
            (2, 0),
            (3, 0),
            (0, 1),
            (1, 2),
            (2, 2),
            (3, 2),
            (0, 2),
            (1, 3),
            (2, 3),
            (3, 3),
        ];
        for (i, &(g, t)) in order.iter().enumerate() {
            l.sm_order[i] = g << 5 | t;
        }
        l.pes_count = [2, 3, 3, 3, 0, 0, 0, 0];
        l.pes_masks[0] = [5, 2, 0];
        for masks in &mut l.pes_masks[1..4] {
            *masks = [1, 0xa, 4];
        }
        for (i, b) in l.tile_map.iter_mut().enumerate() {
            *b = if i < 15 { ((i as u8) + 1) & 3 } else { 0x1f };
        }
        l
    }

    fn p104_regions(l: &Gp104Layout) -> GoldenRegions<'_> {
        let mut counts = [0u8; 32];
        counts[..4].copy_from_slice(&[3, 4, 4, 4]);
        GoldenRegions {
            gpc_tpc_counts: counts,
            gpc_count: 4,
            tpc_count: 15,
            gp104: Some(l),
            ..Default::default()
        }
    }

    /// `[O]` target/gp104/mmiotrace-stock-cuda.txt lines 927286-927499 (writes only).
    #[rustfmt::skip]
    const STOCK_GP104_COMMIT: &[(u32, u32)] = &[
        (0x40800c, 0x1001100), (0x408010, 0x8007d800), (0x419004, 0x1001100), (0x419008, 0x0),
        (0x408004, 0x1000020), (0x408008, 0x80000030), (0x418e24, 0x1000020), (0x418e28, 0x80000030),
        (0x4064c8, 0x1800900), (0x418810, 0x80100800), (0x419848, 0x10100800), (0x419c2c, 0x10100800),
        (0x419b00, 0x100800), (0x419b04, 0x8000b36c), (0x405830, 0x320), (0x40585c, 0x800),
        (0x4064c4, 0x200ffff), (0x5030c0, 0x1750), (0x500c44, 0x640), (0x5030f4, 0xb400),
        (0x5030f0, 0x640), (0x5030e4, 0x1000), (0x5030f8, 0x0), (0x418ea0, 0x640),
        (0x5032c0, 0x1750), (0x500c48, 0x640), (0x5032f4, 0xcb50), (0x5032f0, 0x640),
        (0x5032e4, 0x800), (0x5032f8, 0x1800), (0x418ea4, 0x640), (0x50b0c0, 0x1750),
        (0x508c44, 0x640), (0x50b0f4, 0xe2a0), (0x50b0f0, 0x640), (0x50b0e4, 0x800),
        (0x50b0f8, 0x2400), (0x418eac, 0x640), (0x50b2c0, 0x1750), (0x508c48, 0x640),
        (0x50b2f4, 0xf9f0), (0x50b2f0, 0x640), (0x50b2e4, 0x1000), (0x50b2f8, 0x3000),
        (0x418eb0, 0x640), (0x50b4c0, 0x1750), (0x508c4c, 0x640), (0x50b4f4, 0x11140),
        (0x50b4f0, 0x640), (0x50b4e4, 0x800), (0x50b4f8, 0x4800), (0x418eb4, 0x640),
        (0x5130c0, 0x1750), (0x510c44, 0x640), (0x5130f4, 0x12890), (0x5130f0, 0x640),
        (0x5130e4, 0x800), (0x5130f8, 0x5400), (0x418eb8, 0x640), (0x5132c0, 0x1750),
        (0x510c48, 0x640), (0x5132f4, 0x13fe0), (0x5132f0, 0x640), (0x5132e4, 0x1000),
        (0x5132f8, 0x6000), (0x418ebc, 0x640), (0x5134c0, 0x1750), (0x510c4c, 0x640),
        (0x5134f4, 0x15730), (0x5134f0, 0x640), (0x5134e4, 0x800), (0x5134f8, 0x7800),
        (0x418ec0, 0x640), (0x51b0c0, 0x1750), (0x518c44, 0x640), (0x51b0f4, 0x16e80),
        (0x51b0f0, 0x640), (0x51b0e4, 0x800), (0x51b0f8, 0x8400), (0x418ec4, 0x640),
        (0x51b2c0, 0x1750), (0x518c48, 0x640), (0x51b2f4, 0x185d0), (0x51b2f0, 0x640),
        (0x51b2e4, 0x1000), (0x51b2f8, 0x9000), (0x418ec8, 0x640), (0x51b4c0, 0x1750),
        (0x518c4c, 0x640), (0x51b4f4, 0x19d20), (0x51b4f0, 0x640), (0x51b4e4, 0x800),
        (0x51b4f8, 0xa800), (0x418ecc, 0x640), (0x4181e4, 0x100), (0x41befc, 0x100),
        (0x41980c, 0x10), (0x41be08, 0x4), (0x4064c0, 0x80400140), (0x405800, 0x8f8003bf),
        (0x418c6c, 0x441001), (0x419c00, 0x9a), (0x50ce98, 0x0), (0x508c14, 0x0),
        (0x50c888, 0x0), (0x514e98, 0x1), (0x510c14, 0x1), (0x514888, 0x1),
        (0x51ce98, 0x2), (0x518c14, 0x2), (0x51c888, 0x2), (0x504698, 0x3),
        (0x500c10, 0x3), (0x504088, 0x3), (0x50c698, 0x4), (0x508c10, 0x4),
        (0x50c088, 0x4), (0x514698, 0x5), (0x510c10, 0x5), (0x514088, 0x5),
        (0x51c698, 0x6), (0x518c10, 0x6), (0x51c088, 0x6), (0x505698, 0x7),
        (0x500c18, 0x7), (0x505088, 0x7), (0x50de98, 0x8), (0x508c1c, 0x8),
        (0x50d888, 0x8), (0x515e98, 0x9), (0x510c1c, 0x9), (0x515888, 0x9),
        (0x51de98, 0xa), (0x518c1c, 0xa), (0x51d888, 0xa), (0x504e98, 0xb),
        (0x500c14, 0xb), (0x504888, 0xb), (0x50d698, 0xc), (0x508c18, 0xc),
        (0x50d088, 0xc), (0x515698, 0xd), (0x510c18, 0xd), (0x515088, 0xd),
        (0x51d698, 0xe), (0x518c18, 0xe), (0x51d088, 0xe), (0x405870, 0x4443),
        (0x405874, 0x0), (0x405878, 0x0), (0x40587c, 0x0), (0x406028, 0x4443),
        (0x40602c, 0x0), (0x406030, 0x0), (0x406034, 0x0), (0x418bb8, 0xf06),
        (0x418b08, 0x4100c41), (0x418b0c, 0x310403), (0x418b10, 0xe738c41), (0x418b14, 0xe739ce7),
        (0x418b18, 0xe739ce7), (0x418b1c, 0xe7), (0x41bfd0, 0x23e0f06), (0x41bfe4, 0x10414104),
        (0x41bf00, 0x4100c41), (0x41bf04, 0x310403), (0x41bf08, 0xe738c41), (0x41bf0c, 0xe739ce7),
        (0x41bf10, 0xe739ce7), (0x41bf14, 0xe7), (0x4078bc, 0xf06), (0x40780c, 0x4100c41),
        (0x407810, 0x310403), (0x407814, 0xe738c41), (0x407818, 0xe739ce7), (0x40781c, 0xe739ce7),
        (0x407820, 0xe7), (0x4064d0, 0x2020201), (0x4064d4, 0x0), (0x4064d8, 0x0),
        (0x4064dc, 0x0), (0x4064e0, 0x0), (0x4064e4, 0x0), (0x4064e8, 0x0),
        (0x4064ec, 0x0), (0x406500, 0x0), (0x405b00, 0xf04), (0x4041c4, 0x7bde7),
        (0x405b60, 0x312111), (0x405b64, 0x1302010), (0x405b68, 0x2322212), (0x405b6c, 0x332313),
        (0x405ba0, 0xb0703), (0x405ba4, 0xc080004), (0x405ba8, 0xd090105), (0x405bac, 0xe0a0206),
        (0x405bb0, 0x0), (0x405bb4, 0x0), (0x405bb8, 0x0), (0x405bbc, 0x0),
        (0x405bc0, 0x0), (0x405bc4, 0x0), (0x405bc8, 0x0), (0x405bcc, 0x0),
        (0x405bd0, 0x0), (0x405bd4, 0x0), (0x405bd8, 0x0), (0x405bdc, 0x0),
    ];

    #[test]
    fn gp104_golden_commit_matches_stock_trace() {
        let layout = p104_layout();
        let regions = p104_regions(&layout);
        let cb = GlobalCtxBuffers {
            bundle_cb_va: 0x1_0000_2000,
            bundle_cb_size: 0x3000,
            pagepool_va: 0x1_0011_0000,
            attrib_cb_va: 0x1_0080_0000,
            attrib_cb_size: 0x98_2c00,
        };
        let mut io = Gp104Regs { writes: Vec::new() };
        program_global_ctx_buffers(&mut io, &regions, &cb);
        program_cwd_floorsweep(&mut io, &regions);
        for (i, (got, want)) in io.writes.iter().zip(STOCK_GP104_COMMIT).enumerate() {
            assert_eq!(got, want, "write {i}: got {got:x?} want {want:x?}");
        }
        assert_eq!(io.writes.len(), STOCK_GP104_COMMIT.len());
    }
}
