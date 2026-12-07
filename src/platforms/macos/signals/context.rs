//! Campos do contexto ARM64 emprestado pelo trampoline SA_SIGINFO do Darwin.
pub(crate) struct SignalContext<'a> {
    mask: &'a mut libc::sigset_t,
    state: &'a mut libc::__darwin_mcontext64,
    info: &'a libc::siginfo_t,
}

impl<'a> SignalContext<'a> {
    /// # Safety
    /// O trampoline Darwin oferece um ucontext, seu estado ARM64 e siginfo
    /// válidos até o retorno do handler. O chamador mantém acesso exclusivo
    /// aos campos mutáveis e limita o empréstimo a esta entrega.
    pub(crate) unsafe fn from_raw(info: *mut libc::siginfo_t, context: *mut libc::c_void) -> Self {
        // SAFETY: ponteiros vivos e alinhados recebidos do mesmo trampoline.
        let (uc, info) = unsafe { (&mut *context.cast::<libc::ucontext_t>(), &*info) };
        // SAFETY: o mcontext é a área da thread interrompida, distinta da máscara.
        let state = unsafe { &mut *uc.uc_mcontext };
        Self {
            mask: &mut uc.uc_sigmask,
            state,
            info,
        }
    }

    pub(crate) fn signal_code(&self) -> i32 {
        self.info.si_code
    }
    pub(crate) fn mask(&self) -> libc::sigset_t {
        *self.mask
    }
    pub(crate) fn set_mask(&mut self, mask: libc::sigset_t) {
        *self.mask = mask;
    }
    pub(crate) fn sp(&self) -> u64 {
        self.state.__ss.__sp
    }
    pub(crate) fn pc(&self) -> u64 {
        self.state.__ss.__pc
    }
    pub(crate) fn pstate(&self) -> u32 {
        self.state.__ss.__cpsr
    }
    pub(crate) fn fault_address(&self) -> u64 {
        self.state.__es.__far
    }

    pub(crate) fn read_gpr(&self, regs: &mut [u64; 31]) {
        regs[..29].copy_from_slice(&self.state.__ss.__x);
    }

    pub(crate) fn frame_pointer(&self) -> u64 {
        self.state.__ss.__fp
    }
    pub(crate) fn link_register(&self) -> u64 {
        self.state.__ss.__lr
    }

    /// x18 pertence ao host. A sessão convidada restaura sua célula lógica.
    pub(crate) fn restore_gpr(&mut self, regs: &[u64; 31]) {
        let state = &mut self.state.__ss;
        let darwin_x18 = state.__x[18];
        state.__x.copy_from_slice(&regs[..29]);
        state.__x[18] = darwin_x18;
    }

    pub(crate) fn resume(&mut self, fp: u64, lr: u64, pc: u64, pstate: u64) {
        let state = &mut self.state.__ss;
        state.__fp = fp;
        state.__lr = lr;
        state.__pc = pc;
        state.__cpsr = (state.__cpsr & !0xf000_0000) | pstate as u32 & 0xf000_0000;
    }

    pub(crate) fn vectors(&self) -> &[u128; 32] {
        &self.state.__ns.__v
    }
    pub(crate) fn fpsr(&self) -> u32 {
        self.state.__ns.__fpsr
    }
    pub(crate) fn fpcr(&self) -> u32 {
        self.state.__ns.__fpcr
    }
    pub(crate) fn restore_fp(&mut self, vector: &[u128; 32], fpsr: u32, fpcr: u32) {
        self.state.__ns.__v.copy_from_slice(vector);
        self.state.__ns.__fpsr = fpsr;
        self.state.__ns.__fpcr = fpcr;
    }
}
