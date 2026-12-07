// Célula por thread do ponteiro convidado, em TLV Mach-O zerado.
// O descritor segue o formato emitido pelo clang para `_Thread_local`:
// thunk, chave e modelo. O dyld troca o thunk por `_tlv_get_addr` na carga.
.tbss _aether_guest_tp$tlv$init, 8, 3

.section __DATA,__thread_vars,thread_local_variables
.globl _aether_guest_tp
.private_extern _aether_guest_tp
_aether_guest_tp:
    .quad __tlv_bootstrap
    .quad 0
    .quad _aether_guest_tp$tlv$init

.text
.p2align 2
// Endereço da célula da thread chamadora. ABI AAPCS64. O primeiro acesso de
// uma thread instancia todo o bloco TLV da imagem pelo caminho lento do dyld.
.globl _aether_current_tls_cell
.private_extern _aether_current_tls_cell
_aether_current_tls_cell:
    stp x29, x30, [sp, #-16]!
    mov x29, sp
    adrp x0, _aether_guest_tp@TLVPPAGE
    ldr x0, [x0, _aether_guest_tp@TLVPPAGEOFF]
    ldr x16, [x0]
    blr x16
    ldp x29, x30, [sp], #16
    ret

// Endereço do descritor TLV, para os stubs chamarem o thunk diretamente.
.globl _aether_guest_tp_descriptor
.private_extern _aether_guest_tp_descriptor
_aether_guest_tp_descriptor:
    adrp x0, _aether_guest_tp@TLVPPAGE
    ldr x0, [x0, _aether_guest_tp@TLVPPAGEOFF]
    ret
