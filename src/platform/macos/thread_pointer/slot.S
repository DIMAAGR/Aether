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
    cmp x8, #93
    b.eq 1f
    mov x0, sp
    bl _aether_linux_svc
    str x0, [sp]
    b 2f
1:
    mov x0, sp
    bl _aether_linux_exit_thread_frame
    b _aether_linux_leave_thread
2:
.elseif \linux == 3
    mov x0, sp
    // x30 aponta para stub+12. O B em stub+24 codifica a continuação RX.
    add x1, x30, #12
    ldr w2, [x1]
    sbfx x2, x2, #0, #26
    add x1, x1, x2, lsl #2
    bl _aether_linux_clone
    str x0, [sp]
.elseif \linux == 4
    mov x0, sp
    bl _aether_linux_teardown_frame
    b _aether_linux_leave_thread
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
aether_bridge _aether_linux_clone_bridge, 3
aether_bridge _aether_linux_teardown_bridge, 4

.private_extern _aether_linux_enter_thread
_aether_linux_enter_thread:
    sub sp, sp, #176
    stp x29, x30, [sp, #0]
    mov x29, sp
    stp x19, x20, [sp, #16]
    stp x21, x22, [sp, #32]
    stp x23, x24, [sp, #48]
    stp x25, x26, [sp, #64]
    stp x27, x28, [sp, #80]
    stp d8, d9, [sp, #96]
    stp d10, d11, [sp, #112]
    stp d12, d13, [sp, #128]
    stp d14, d15, [sp, #144]
    mrs x9, fpcr
    mrs x10, fpsr
    stp x9, x10, [sp, #160]
    mov x19, x0
    mov x20, x1
    mov x0, sp
    bl _aether_linux_set_thread_frame
    mov sp, x19
    mov x0, xzr
    br x20

// Chamado após o handler Linux devolver o frame da mesma thread hospedeira.
_aether_linux_leave_thread:
    mov sp, x0
    ldp x9, x10, [sp, #160]
    msr fpcr, x9
    msr fpsr, x10
    ldp d14, d15, [sp, #144]
    ldp d12, d13, [sp, #128]
    ldp d10, d11, [sp, #112]
    ldp d8, d9, [sp, #96]
    ldp x27, x28, [sp, #80]
    ldp x25, x26, [sp, #64]
    ldp x23, x24, [sp, #48]
    ldp x21, x22, [sp, #32]
    ldp x19, x20, [sp, #16]
    ldp x29, x30, [sp, #0]
    add sp, sp, #176
    ret
