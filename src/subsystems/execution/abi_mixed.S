// Darwin: (endereço ELF, nove valores de 64 bits, callback nativo).
// Android: sete inteiros, callback em x7 e dois inteiros estreitos na pilha.
// A função chamada preserva x19..x29 e SP. Nenhum uso de x18 ou unwind.
.text
.p2align 2
.private_extern _aether_call_mixed_integers
_aether_call_mixed_integers:
    stp x29, x30, [sp, #-16]!
    mov x29, sp
    mov x9, x0
    mov x10, x1
    mov x7, x2
    ldp x0, x1, [x10]
    ldp x2, x3, [x10, #16]
    ldp x4, x5, [x10, #32]
    ldr x6, [x10, #48]
    ldp x11, x12, [x10, #56]
    stp x11, x12, [sp, #-16]!
    blr x9
    sxth x0, w0
    add sp, sp, #16
    ldp x29, x30, [sp], #16
    ret
