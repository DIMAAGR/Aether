// Custo da troca de ABI x18 (AET-090 e AET-091) no acesso ao TLS do convidado.
// Cada laço repete `n` vezes o corpo de um stub para `mrs x21, TPIDR_EL0`.
// Nenhuma rotina toca x19, x20 ou x22..x28 além do que salva.

    .tbss _bench_tp$tlv$init, 8, 3
    .section __DATA,__thread_vars,thread_local_variables
    .globl _bench_tp
_bench_tp:
    .quad __tlv_bootstrap, 0, _bench_tp$tlv$init

    .text
    .p2align 2

// Descritor TLV de _bench_tp.
    .globl _bench_descriptor
_bench_descriptor:
    adrp x0, _bench_tp@TLVPPAGE
    ldr x0, [x0, _bench_tp@TLVPPAGEOFF]
    ret

.macro enter
    stp x29, x30, [sp, #-96]!
    mov x29, sp
    stp x19, x20, [sp, #16]
    stp x21, x22, [sp, #32]
    stp x23, x24, [sp, #48]
    stp x25, x26, [sp, #64]
    str x18, [sp, #80]
    mov x19, x0
.endm

.macro leave
    ldr x18, [sp, #80]
    ldp x25, x26, [sp, #64]
    ldp x23, x24, [sp, #48]
    ldp x21, x22, [sp, #32]
    ldp x19, x20, [sp, #16]
    ldp x29, x30, [sp], #96
    ret
.endm

// Corpo do stub tlv de produção: quadro de 32 bytes e thunk TLV.
.macro tlv_body
    stp x0, x30, [sp, #-32]!
    stp x16, x17, [sp, #16]
    mrs x21, nzcv
    adrp x0, _bench_tp@TLVPPAGE
    ldr x0, [x0, _bench_tp@TLVPPAGEOFF]
    ldr x16, [x0]
    blr x16
    msr nzcv, x21
    ldr x21, [x0]
    ldp x16, x17, [sp, #16]
    ldp x0, x30, [sp], #32
.endm

// Quadro AAPCS64 completo (o da ponte de referência) mais x18.
.macro frame_save
    sub sp, sp, #704
    stp x0, x1, [sp, #0]
    stp x2, x3, [sp, #16]
    stp x4, x5, [sp, #32]
    stp x6, x7, [sp, #48]
    stp x8, x9, [sp, #64]
    stp x10, x11, [sp, #80]
    stp x12, x13, [sp, #96]
    stp x14, x15, [sp, #112]
    stp x16, x17, [sp, #128]
    stp x18, x30, [sp, #144]
    mrs x9, nzcv
    mrs x10, fpsr
    mrs x11, fpcr
    stp x9, x10, [sp, #160]
    str x11, [sp, #176]
    stp q0, q1, [sp, #192]
    stp q2, q3, [sp, #224]
    stp q4, q5, [sp, #256]
    stp q6, q7, [sp, #288]
    stp q8, q9, [sp, #320]
    stp q10, q11, [sp, #352]
    stp q12, q13, [sp, #384]
    stp q14, q15, [sp, #416]
    stp q16, q17, [sp, #448]
    stp q18, q19, [sp, #480]
    stp q20, q21, [sp, #512]
    stp q22, q23, [sp, #544]
    stp q24, q25, [sp, #576]
    stp q26, q27, [sp, #608]
    stp q28, q29, [sp, #640]
    stp q30, q31, [sp, #672]
.endm

.macro frame_restore
    ldp q30, q31, [sp, #672]
    ldp q28, q29, [sp, #640]
    ldp q26, q27, [sp, #608]
    ldp q24, q25, [sp, #576]
    ldp q22, q23, [sp, #544]
    ldp q20, q21, [sp, #512]
    ldp q18, q19, [sp, #480]
    ldp q16, q17, [sp, #448]
    ldp q14, q15, [sp, #416]
    ldp q12, q13, [sp, #384]
    ldp q10, q11, [sp, #352]
    ldp q8, q9, [sp, #320]
    ldp q6, q7, [sp, #288]
    ldp q4, q5, [sp, #256]
    ldp q2, q3, [sp, #224]
    ldp q0, q1, [sp, #192]
    ldr x11, [sp, #176]
    ldp x9, x10, [sp, #160]
    msr fpcr, x11
    msr fpsr, x10
    msr nzcv, x9
    ldp x18, x30, [sp, #144]
    ldp x16, x17, [sp, #128]
    ldp x14, x15, [sp, #112]
    ldp x12, x13, [sp, #96]
    ldp x10, x11, [sp, #80]
    ldp x8, x9, [sp, #64]
    ldp x6, x7, [sp, #48]
    ldp x4, x5, [sp, #32]
    ldp x2, x3, [sp, #16]
    ldp x0, x1, [sp, #0]
    add sp, sp, #704
.endm

// uint64_t bench_tlv(uint64_t n): modo normal; devolve a última leitura.
    .globl _bench_tlv
_bench_tlv:
    enter
1:  tlv_body
    subs x19, x19, #1
    b.ne 1b
    mov x0, x21
    leave

// uint64_t bench_tlv_x18(uint64_t n, uint64_t guest_x18, uint64_t *x18_out):
// modo custom ativo na entrada. Cada acesso salva o quadro AAPCS64 e x18,
// desliga o modo, chama o thunk, religa o modo e restaura x18.
    .globl _bench_tlv_x18
_bench_tlv_x18:
    enter
    mov x20, x2
    mov x18, x1
1:  frame_save
    mov w0, #0
    bl _os_set_custom_x18_abi_enabled
    adrp x0, _bench_tp@TLVPPAGE
    ldr x0, [x0, _bench_tp@TLVPPAGEOFF]
    ldr x16, [x0]
    blr x16
    ldr x21, [x0]               // destino callee-saved: atravessa a troca
    mov w0, #1
    bl _os_set_custom_x18_abi_enabled
    frame_restore               // x18 do convidado volta do quadro
    subs x19, x19, #1
    b.ne 1b
    str x18, [x20]
    mov x0, x21
    leave

// Só o quadro e o par de trocas, sem o thunk.
    .globl _bench_toggle_frame
_bench_toggle_frame:
    enter
    mov x18, x1
1:  frame_save
    mov w0, #0
    bl _os_set_custom_x18_abi_enabled
    mov w0, #1
    bl _os_set_custom_x18_abi_enabled
    frame_restore
    subs x19, x19, #1
    b.ne 1b
    mov x0, x18
    leave

// Só o par de trocas.
    .globl _bench_toggle
_bench_toggle:
    enter
1:  mov w0, #0
    bl _os_set_custom_x18_abi_enabled
    mov w0, #1
    bl _os_set_custom_x18_abi_enabled
    subs x19, x19, #1
    b.ne 1b
    leave

// uint64_t bench_tsd_x18(uint64_t n, uint64_t guest_x18, uint64_t *x18_out,
//                        uint64_t key, uint64_t offset): variante C com o modo
// ativo, sem troca. ABI privada do TSD Darwin: só referência de desempenho.
    .globl _bench_tsd_x18
_bench_tsd_x18:
    enter
    mov x20, x2
    mov x18, x1
    lsl x3, x3, #3
1:  mrs x21, TPIDRRO_EL0
    and x21, x21, #-8
    ldr x21, [x21, x3]
    ldr x21, [x21, x4]
    subs x19, x19, #1
    b.ne 1b
    str x18, [x20]
    mov x0, x21
    leave

// Controle: o laço sem acesso.
    .globl _bench_empty
_bench_empty:
    enter
1:  subs x19, x19, #1
    b.ne 1b
    leave
