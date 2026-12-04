// A mesma seção .text é vinculada nos dois runners. Não usa x18 nem chama
// bibliotecas enquanto o ponteiro de thread convidado estiver instalado.
// x0 = célula TLS, x1 = pronto, x2 = continuar, x3 = callback, x4 = leituras.
.text
.p2align 2
#ifdef __APPLE__
.globl _tls_window
_tls_window:
#else
.globl tls_window
.type tls_window,%function
tls_window:
#endif
    stp x29, x30, [sp, #-64]!
    mov x29, sp
    stp x19, x20, [sp, #16]
    stp x21, x22, [sp, #32]
    stp x23, x24, [sp, #48]
    mov x24, x4
    mov x19, x0
    mov x20, x1
    mov x21, x2
    mrs x22, TPIDR_EL0
    msr TPIDR_EL0, x19
    mrs x9, TPIDR_EL0
    cmp x9, x19
    cset w23, eq                    // bit 0: escrita e leitura imediatas
    b.ne 1f
    ldr x10, [x9]
    str x10, [x24]
    msr TPIDR_EL0, x22              // contexto da ABI de origem no callback
1:  blr x3
    orr w23, w23, w0, lsl #1        // bit 1: TLS do host válido no callback
    mrs x22, TPIDR_EL0
    msr TPIDR_EL0, x19
    mov w9, #1
    stlr w9, [x20]
2:  ldar w9, [x21]                  // janela em código convidado puro
    cbz w9, 2b
    mrs x9, TPIDR_EL0
    cmp x9, x19
    b.ne 3f                         // o SO já substituiu o valor
    ldr x10, [x9]
    str x10, [x24, #8]
    msr TPIDR_EL0, x22
    orr w23, w23, #4                // bit 2: ponteiro preservado após retomada
3:  mov w0, w23
    ldp x23, x24, [sp, #48]
    ldp x21, x22, [sp, #32]
    ldp x19, x20, [sp, #16]
    ldp x29, x30, [sp], #64
    ret
#ifdef __APPLE__
.globl _tls_window_end
_tls_window_end:
#else
.size tls_window, .-tls_window
.globl tls_window_end
tls_window_end:
#endif

// x0 = iterações positivas, x1 = modo: 0 controle, 1 leituras independentes,
// 2 leitura e escrita, 3 leituras dependentes. No modo 3, o valor lido entra
// em sp por um deslocamento sempre nulo (bit 63 de um endereço de usuário ou
// de zero); um acesso adaptado, que usa a pilha, espera o anterior terminar.
#ifdef __APPLE__
.globl _tls_hot
_tls_hot:
#else
.globl tls_hot
.type tls_hot,%function
tls_hot:
#endif
    cmp x1, #1
    b.eq 2f
    cmp x1, #2
    b.eq 3f
    cmp x1, #3
    b.eq 4f
1:  nop
    nop
    subs x0, x0, #1
    b.ne 1b
    ret
2:  mrs x9, TPIDR_EL0
    nop
    subs x0, x0, #1
    b.ne 2b
    ret
3:  mrs x9, TPIDR_EL0
    msr TPIDR_EL0, x9
    subs x0, x0, #1
    b.ne 3b
    ret
4:  mrs x9, TPIDR_EL0
    lsr x12, x9, #63
    add sp, sp, x12
    subs x0, x0, #1
    b.ne 4b
    ret
#ifdef __APPLE__
.globl _tls_hot_end
_tls_hot_end:
#else
.size tls_hot, .-tls_hot
.globl tls_hot_end
tls_hot_end:
#endif
