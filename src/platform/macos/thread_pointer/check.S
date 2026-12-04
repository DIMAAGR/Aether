// Fixture de regressão. Consome NZCV, dados SIMD, x16 e LR após o acesso.
.text
.p2align 2
.private_extern _aether_tls_check
_aether_tls_check:
    stp x29, x30, [sp, #-16]!
    mov x29, sp
    mov x16, #41
    movi v31.16b, #73
    cmp x16, #41
    msr TPIDR_EL0, x16
    mrs x30, TPIDR_EL0
    b.ne 1f
    cmp x30, x16
    b.ne 1f
    mrs x16, TPIDR_EL0
    umov w9, v31.b[15]
    add x0, x16, x9
    b 2f
1:  mov x0, #0
2:  ldp x29, x30, [sp], #16
    ret
.private_extern _aether_tls_check_end
_aether_tls_check_end:

// Fotografias dos GPR da ABI, SP, Q0..Q31, NZCV, FPCR e FPSR. x18 fica reservado.
.macro tls_snapshot base
    str x0, [\base, #0]
    str x1, [\base, #8]
    str x2, [\base, #16]
    str x3, [\base, #24]
    str x4, [\base, #32]
    str x5, [\base, #40]
    str x6, [\base, #48]
    str x7, [\base, #56]
    str x8, [\base, #64]
    str x9, [\base, #72]
    str x10, [\base, #80]
    str x11, [\base, #88]
    str x12, [\base, #96]
    str x13, [\base, #104]
    str x14, [\base, #112]
    str x15, [\base, #120]
    str x16, [\base, #128]
    str x17, [\base, #136]
    str x19, [\base, #152]
    str x20, [\base, #160]
    str x21, [\base, #168]
    str x22, [\base, #176]
    str x23, [\base, #184]
    str x24, [\base, #192]
    str x25, [\base, #200]
    str x26, [\base, #208]
    str x27, [\base, #216]
    str x28, [\base, #224]
    str x29, [\base, #232]
    str x30, [\base, #240]
    stp q0, q1, [\base, #256]
    stp q2, q3, [\base, #288]
    stp q4, q5, [\base, #320]
    stp q6, q7, [\base, #352]
    stp q8, q9, [\base, #384]
    stp q10, q11, [\base, #416]
    stp q12, q13, [\base, #448]
    stp q14, q15, [\base, #480]
    stp q16, q17, [\base, #512]
    stp q18, q19, [\base, #544]
    stp q20, q21, [\base, #576]
    stp q22, q23, [\base, #608]
    stp q24, q25, [\base, #640]
    stp q26, q27, [\base, #672]
    stp q28, q29, [\base, #704]
    stp q30, q31, [\base, #736]
    mov x9, sp
    str x9, [\base, #768]
    mrs x9, nzcv
    str x9, [\base, #776]
    mrs x9, fpcr
    str x9, [\base, #784]
    mrs x9, fpsr
    str x9, [\base, #792]
    ldr x9, [\base, #72]
.endm
.private_extern _aether_tls_snapshot
_aether_tls_snapshot:
    sub sp, sp, #160
    stp q8, q9, [sp, #0]
    stp q10, q11, [sp, #32]
    stp q12, q13, [sp, #64]
    stp q14, q15, [sp, #96]
    mrs x9, fpcr
    mrs x10, fpsr
    stp x9, x10, [sp, #128]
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
    mov x2, #42
    mov x3, #43
    mov x4, #44
    mov x5, #45
    mov x6, #46
    mov x7, #47
    mov x8, #48
    mov x9, #49
    mov x10, #50
    mov x11, #51
    mov x12, #52
    mov x13, #53
    mov x14, #54
    mov x15, #55
    mov x16, #56
    mov x17, #57
    cmp x3, x2
    tls_snapshot x0
    msr TPIDR_EL0, xzr
    mrs xzr, TPIDR_EL0
    tls_snapshot x1
    ldp x9, x10, [sp, #128]
    msr fpcr, x9
    msr fpsr, x10
    ldp q8, q9, [sp, #0]
    ldp q10, q11, [sp, #32]
    ldp q12, q13, [sp, #64]
    ldp q14, q15, [sp, #96]
    add sp, sp, #160
    ret
.private_extern _aether_tls_snapshot_end
_aether_tls_snapshot_end:
