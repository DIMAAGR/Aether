// Variantes da AET-090 e medição de componentes. Fora do build de produção.
// O quadro é o mesmo da ponte de referência em slot.S.
.macro frame_save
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
.endm

.macro frame_restore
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
.endm

.text
.p2align 2
// Variante A: quadro completo e pthread_getspecific(chave da sessão).
.private_extern _aether_tls_pthread_bridge
_aether_tls_pthread_bridge:
    stp x29, x30, [sp, #-16]!
    mov x29, sp
    frame_save
    adrp x0, _AETHER_TLS_KEY@PAGE
    ldr x0, [x0, _AETHER_TLS_KEY@PAGEOFF]
    bl _pthread_getspecific
    // Thread sem acoplamento: resolve a célula pelo acessor TLV.
    cbnz x0, 1f
    bl _aether_current_tls_cell
1:  mov x16, x0
    frame_restore
    ldp x29, x30, [sp], #16
    ret

// Componente: só salvar e restaurar o quadro da ponte. x0 = iterações.
.private_extern _aether_bench_frame
_aether_bench_frame:
    stp x29, x30, [sp, #-16]!
    mov x29, sp
1:  frame_save
    frame_restore
    subs x0, x0, #1
    b.ne 1b
    ldp x29, x30, [sp], #16
    ret

// Componente: acessor AAPCS64 da célula (quadro próprio e thunk TLV).
.private_extern _aether_bench_accessor
_aether_bench_accessor:
    stp x29, x30, [sp, #-32]!
    mov x29, sp
    str x19, [sp, #16]
    mov x19, x0
1:  bl _aether_current_tls_cell
    subs x19, x19, #1
    b.ne 1b
    ldr x19, [sp, #16]
    ldp x29, x30, [sp], #32
    ret

// Componente: só a chamada ao thunk TLV pelo descritor, sem quadro.
.private_extern _aether_bench_thunk
_aether_bench_thunk:
    stp x29, x30, [sp, #-32]!
    mov x29, sp
    str x19, [sp, #16]
    mov x19, x0
1:  adrp x0, _aether_guest_tp@TLVPPAGE
    ldr x0, [x0, _aether_guest_tp@TLVPPAGEOFF]
    ldr x16, [x0]
    blr x16
    subs x19, x19, #1
    b.ne 1b
    ldr x19, [sp, #16]
    ldp x29, x30, [sp], #32
    ret
