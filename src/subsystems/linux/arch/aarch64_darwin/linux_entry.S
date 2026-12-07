// Pontes entre a ABI Linux AArch64 e os destinos C do worker.
.text
.p2align 2
aether_save_frame _aether_linux_svc_bridge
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
aether_restore_frame

aether_save_frame _aether_linux_clone_bridge
    mov x0, sp
    // x30 aponta para stub+12. O B em stub+24 codifica a continuação RX.
    add x1, x30, #12
    ldr w2, [x1]
    sbfx x2, x2, #0, #26
    add x1, x1, x2, lsl #2
    bl _aether_linux_clone
    str x0, [sp]
aether_restore_frame

aether_save_frame _aether_linux_teardown_bridge
    mov x0, sp
    bl _aether_linux_teardown_frame
    b _aether_linux_leave_thread
aether_restore_frame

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
