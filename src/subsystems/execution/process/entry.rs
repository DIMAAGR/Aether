std::arch::global_asm!(
    r#"
.text
.p2align 2
.private_extern _aether_enter_fixture
_aether_enter_fixture:
    stp x29, x30, [sp, #-32]!
    mov x29, sp
    stp x19, x20, [sp, #16]
    mov sp, x1
    blr x0
    mov sp, x29
    ldp x19, x20, [sp, #16]
    ldp x29, x30, [sp], #32
    ret
"#
);
unsafe extern "C" {
    /// A fixture recebe uma pilha convidada válida e retorna via LR preservando x29.
    pub(super) fn aether_enter_fixture(entry: usize, sp: usize) -> i64;
}

/// Transfere o controle para o linker Bionic.
///
/// # Safety
///
/// `entry` deve apontar para o linker admitido e `sp` para sua pilha inicial
/// alinhada. As reservas e a sessão devem permanecer vivas até a saída do worker.
#[inline(always)]
pub(super) unsafe fn enter_bionic(entry: usize, sp: usize) -> ! {
    // SAFETY: o chamador mantém código e pilha válidos para o salto sem retorno.
    unsafe {
        std::arch::asm!("mov sp,{s}", "br {e}", s=in(reg)sp, e=in(reg)entry, options(noreturn))
    }
}
