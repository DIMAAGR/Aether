// Ponte entre uma instrução convidada e o TLS público da ABI Darwin.
// A continuação e o x16 originais já estão salvos pelo stub do sítio.
.text
.p2align 2
.macro aether_bridge name, linux
.private_extern \name
\name:
    stp x29, x30, [sp, #-16]!
    mov x29, sp
    sub sp, sp, #688
    stp x0, x1, [sp, #0]
    stp x2, x3, [sp, #16]
    stp x4, x5, [sp, #32]
    stp x6, x7, [sp, #48]
    stp x8, x9, [sp, #64]
    stp x10, x11, [sp, #80]
    stp x12, x13, [sp, #96]
    stp x14, x15, [sp, #112]
    str x17, [sp, #128]
    mrs x9, nzcv
    mrs x10, fpsr
    mrs x11, fpcr
    stp x9, x10, [sp, #144]
    str x11, [sp, #160]
    stp q0, q1, [sp, #176]
    stp q2, q3, [sp, #208]
    stp q4, q5, [sp, #240]
    stp q6, q7, [sp, #272]
    stp q8, q9, [sp, #304]
    stp q10, q11, [sp, #336]
    stp q12, q13, [sp, #368]
    stp q14, q15, [sp, #400]
    stp q16, q17, [sp, #432]
    stp q18, q19, [sp, #464]
    stp q20, q21, [sp, #496]
    stp q22, q23, [sp, #528]
    stp q24, q25, [sp, #560]
    stp q26, q27, [sp, #592]
    stp q28, q29, [sp, #624]
    stp q30, q31, [sp, #656]
.if \linux == 1
    mov x0, sp
    bl _aether_linux_svc
    str x0, [sp]
.elseif \linux == 2
    bl _aether_x18_cell
    mov x16, x0
.else
    bl _aether_current_tls_cell
    mov x16, x0
.endif
    ldp q0, q1, [sp, #176]
    ldp q2, q3, [sp, #208]
    ldp q4, q5, [sp, #240]
    ldp q6, q7, [sp, #272]
    ldp q8, q9, [sp, #304]
    ldp q10, q11, [sp, #336]
    ldp q12, q13, [sp, #368]
    ldp q14, q15, [sp, #400]
    ldp q16, q17, [sp, #432]
    ldp q18, q19, [sp, #464]
    ldp q20, q21, [sp, #496]
    ldp q22, q23, [sp, #528]
    ldp q24, q25, [sp, #560]
    ldp q26, q27, [sp, #592]
    ldp q28, q29, [sp, #624]
    ldp q30, q31, [sp, #656]
    ldp x9, x10, [sp, #144]
    ldr x11, [sp, #160]
    msr fpcr, x11
    msr fpsr, x10
    msr nzcv, x9
    ldr x17, [sp, #128]
    ldp x0, x1, [sp, #0]
    ldp x2, x3, [sp, #16]
    ldp x4, x5, [sp, #32]
    ldp x6, x7, [sp, #48]
    ldp x8, x9, [sp, #64]
    ldp x10, x11, [sp, #80]
    ldp x12, x13, [sp, #96]
    ldp x14, x15, [sp, #112]
    add sp, sp, #688
    ldp x29, x30, [sp], #16
    ret
.endm
aether_bridge _aether_tls_slot_bridge, 0
aether_bridge _aether_linux_svc_bridge, 1
aether_bridge _aether_x18_bridge, 2
