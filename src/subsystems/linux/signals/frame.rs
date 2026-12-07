//! Layout Linux AArch64 visível ao handler convidado.
#[repr(C, align(16))]
pub(super) struct GuestContext {
    pub(super) header: [u64; 22],
    pub(super) fault: u64,
    pub(super) registers: [u64; 31],
    pub(super) sp: u64,
    pub(super) pc: u64,
    pub(super) pstate: u64,
    pub(super) reserved: FpContext,
}

#[repr(C, align(16))]
pub(super) struct FpContext {
    pub(super) magic: u32,
    pub(super) size: u32,
    pub(super) fpsr: u32,
    pub(super) fpcr: u32,
    pub(super) vector: [u128; 32],
    pub(super) rest: [u8; 4096 - 528],
}
