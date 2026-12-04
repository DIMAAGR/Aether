// Casos de preservação da ABI em torno de um único acesso a TPIDR_EL0.
// Assinatura: void caso(uint64_t antes[100], uint64_t depois[100]).
// Cada retrato grava x0..x30 (x18 zerado), Q0..Q31, SP, NZCV, FPCR e FPSR
// relativos a sp, de modo que nenhum GPR serve de base durante a medição.
// O código é independente de posição: os testes o copiam para a janela RX.

.macro tls_snap sp_bias
    sub sp, sp, #800
    stp x0, x1, [sp, #0]
    stp x2, x3, [sp, #16]
    stp x4, x5, [sp, #32]
    stp x6, x7, [sp, #48]
    stp x8, x9, [sp, #64]
    stp x10, x11, [sp, #80]
    stp x12, x13, [sp, #96]
    stp x14, x15, [sp, #112]
    stp x16, x17, [sp, #128]
    str xzr, [sp, #144]
    str x19, [sp, #152]
    stp x20, x21, [sp, #160]
    stp x22, x23, [sp, #176]
    stp x24, x25, [sp, #192]
    stp x26, x27, [sp, #208]
    stp x28, x29, [sp, #224]
    str x30, [sp, #240]
    str xzr, [sp, #248]
    stp q0, q1, [sp, #256]
    stp q2, q3, [sp, #288]
    stp q4, q5, [sp, #320]
    stp q6, q7, [sp, #352]
    stp q8, q9, [sp, #384]
    stp q10, q11, [sp, #416]
    stp q12, q13, [sp, #448]
    stp q14, q15, [sp, #480]
    stp q16, q17, [sp, #512]
    stp q18, q19, [sp, #544]
    stp q20, q21, [sp, #576]
    stp q22, q23, [sp, #608]
    stp q24, q25, [sp, #640]
    stp q26, q27, [sp, #672]
    stp q28, q29, [sp, #704]
    stp q30, q31, [sp, #736]
    add x9, sp, #\sp_bias
    str x9, [sp, #768]
    mrs x9, nzcv
    str x9, [sp, #776]
    mrs x9, fpcr
    str x9, [sp, #784]
    mrs x9, fpsr
    str x9, [sp, #792]
    ldr x9, [sp, #72]
.endm

.macro tls_case name, insn:vararg
.private_extern _aether_probe_\name
.p2align 2
_aether_probe_\name:
    stp x29, x30, [sp, #-16]!
    mov x29, sp
    sub sp, sp, #224
    stp x19, x20, [sp, #0]
    stp x21, x22, [sp, #16]
    stp x23, x24, [sp, #32]
    stp x25, x26, [sp, #48]
    stp x27, x28, [sp, #64]
    stp q8, q9, [sp, #80]
    stp q10, q11, [sp, #112]
    stp q12, q13, [sp, #144]
    stp q14, q15, [sp, #176]
    mrs x9, fpcr
    mrs x10, fpsr
    stp x9, x10, [sp, #208]
    stp x0, x1, [sp, #-16]!
    mov x9, #0x400000
    msr fpcr, x9
    mov x9, #0x8000000
    msr fpsr, x9
    movi v0.16b, #32
    movi v1.16b, #33
    movi v2.16b, #34
    movi v3.16b, #35
    movi v4.16b, #36
    movi v5.16b, #37
    movi v6.16b, #38
    movi v7.16b, #39
    movi v8.16b, #40
    movi v9.16b, #41
    movi v10.16b, #42
    movi v11.16b, #43
    movi v12.16b, #44
    movi v13.16b, #45
    movi v14.16b, #46
    movi v15.16b, #47
    movi v16.16b, #48
    movi v17.16b, #49
    movi v18.16b, #50
    movi v19.16b, #51
    movi v20.16b, #52
    movi v21.16b, #53
    movi v22.16b, #54
    movi v23.16b, #55
    movi v24.16b, #56
    movi v25.16b, #57
    movi v26.16b, #58
    movi v27.16b, #59
    movi v28.16b, #60
    movi v29.16b, #61
    movi v30.16b, #62
    movi v31.16b, #63
    movz x0, #0x1000, lsl #16
    movz x1, #0x1001, lsl #16
    movz x2, #0x1002, lsl #16
    movz x3, #0x1003, lsl #16
    movz x4, #0x1004, lsl #16
    movz x5, #0x1005, lsl #16
    movz x6, #0x1006, lsl #16
    movz x7, #0x1007, lsl #16
    movz x8, #0x1008, lsl #16
    movz x10, #0x100a, lsl #16
    movz x11, #0x100b, lsl #16
    movz x12, #0x100c, lsl #16
    movz x13, #0x100d, lsl #16
    movz x14, #0x100e, lsl #16
    movz x15, #0x100f, lsl #16
    movz x16, #0x1010, lsl #16
    movz x17, #0x1011, lsl #16
    movz x19, #0x1013, lsl #16
    movz x20, #0x1014, lsl #16
    movz x21, #0x1015, lsl #16
    movz x22, #0x1016, lsl #16
    movz x23, #0x1017, lsl #16
    movz x24, #0x1018, lsl #16
    movz x25, #0x1019, lsl #16
    movz x26, #0x101a, lsl #16
    movz x27, #0x101b, lsl #16
    movz x28, #0x101c, lsl #16
    movz x29, #0x101d, lsl #16
    movz x30, #0x101e, lsl #16
    mov x9, #0xa0000000
    msr nzcv, x9
    movz x9, #0x1009, lsl #16
    tls_snap 0
    \insn
    tls_snap 800
    ldr x0, [sp, #1600]
    ldr x1, [sp, #1608]
    add x2, sp, #800
    mov x3, sp
    mov x4, #100
1:  ldr x5, [x2], #8
    str x5, [x0], #8
    ldr x6, [x3], #8
    str x6, [x1], #8
    subs x4, x4, #1
    b.ne 1b
    add sp, sp, #1616
    ldp x9, x10, [sp, #208]
    msr fpcr, x9
    msr fpsr, x10
    ldp q8, q9, [sp, #80]
    ldp q10, q11, [sp, #112]
    ldp q12, q13, [sp, #144]
    ldp q14, q15, [sp, #176]
    ldp x19, x20, [sp, #0]
    ldp x21, x22, [sp, #16]
    ldp x23, x24, [sp, #32]
    ldp x25, x26, [sp, #48]
    ldp x27, x28, [sp, #64]
    add sp, sp, #224
    ldp x29, x30, [sp], #16
    ret
.private_extern _aether_probe_\name\()_end
_aether_probe_\name\()_end:
.endm

.text
tls_case mrs_x0, mrs x0, TPIDR_EL0
tls_case mrs_x1, mrs x1, TPIDR_EL0
tls_case mrs_x8, mrs x8, TPIDR_EL0
tls_case mrs_x9, mrs x9, TPIDR_EL0
tls_case mrs_x15, mrs x15, TPIDR_EL0
tls_case mrs_x16, mrs x16, TPIDR_EL0
tls_case mrs_x17, mrs x17, TPIDR_EL0
tls_case mrs_x19, mrs x19, TPIDR_EL0
tls_case mrs_x21, mrs x21, TPIDR_EL0
tls_case mrs_x28, mrs x28, TPIDR_EL0
tls_case mrs_x29, mrs x29, TPIDR_EL0
tls_case mrs_x30, mrs x30, TPIDR_EL0
tls_case mrs_xzr, mrs xzr, TPIDR_EL0
tls_case msr_x0, msr TPIDR_EL0, x0
tls_case msr_x8, msr TPIDR_EL0, x8
tls_case msr_x16, msr TPIDR_EL0, x16
tls_case msr_x17, msr TPIDR_EL0, x17
tls_case msr_x21, msr TPIDR_EL0, x21
tls_case msr_x30, msr TPIDR_EL0, x30
tls_case msr_xzr, msr TPIDR_EL0, xzr

// Laço de leitura para a prova de isolamento entre threads.
// x0 = valor esperado, x1 = iterações. Devolve o número de leituras divergentes.
.private_extern _aether_probe_spin
.p2align 2
_aether_probe_spin:
    mov x2, #0
1:  mrs x3, TPIDR_EL0
    cmp x3, x0
    cinc x2, x2, ne
    subs x1, x1, #1
    b.ne 1b
    mov x0, x2
    ret
.private_extern _aether_probe_spin_end
_aether_probe_spin_end:
