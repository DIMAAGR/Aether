.text
.p2align 2
.hidden checked_callback
.global checked_callback
.type checked_callback, %function
checked_callback:
    stp x29, x30, [sp, #-32]!
    mov x29, sp
    str x19, [sp, #16]
    mov x19, #0x519
    mov x9, x0
    mov x0, x1
    blr x9
    cmp x19, #0x519
    mov x10, #-30001
    csel x0, x0, x10, eq
    ldr x19, [sp, #16]
    ldp x29, x30, [sp], #32
    ret
.size checked_callback, .-checked_callback

// Mesmo protótipo de aether_abi_mix. Confere SP na entrada, antes de
// qualquer prólogo. Só os 16 bits baixos de x0 são o retorno int16_t.
.global aether_abi_low16
.type aether_abi_low16, %function
aether_abi_low16:
    mov x9, sp
    tst x9, #15
    b.ne 1f
    ldrh w0, [sp, #8]
    movk x0, #0xa5a5, lsl #16
    movk x0, #0x5a5a, lsl #48
    ret
1:  mov x0, #-30002
    ret
.size aether_abi_low16, .-aether_abi_low16
.section .note.GNU-stack,"",%progbits
