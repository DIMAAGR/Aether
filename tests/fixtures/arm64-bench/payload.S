#ifdef __APPLE__
#define NAME(x) _ ## x
#define TYPE(x)
#define SIZE(x)
#else
#define NAME(x) x
#define TYPE(x) .type x, %function
#define SIZE(x) .size x, .-x
#endif

.text
.p2align 6
.globl NAME(aether_bench_echo)
TYPE(aether_bench_echo)
NAME(aether_bench_echo):
.Lecho:
    ret
SIZE(aether_bench_echo)

.p2align 6
.globl NAME(aether_bench_body)
TYPE(aether_bench_body)
NAME(aether_bench_body):
.Lbody:
    eor x2, x0, x0, ror #17
    mvn x3, x0
1:
    add x0, x0, #0x37
    eor x0, x0, x0, ror #13
    add x2, x2, #0x59
    eor x2, x2, x2, ror #23
    add x3, x3, #0x83
    eor x3, x3, x3, ror #31
    subs x1, x1, #1
    b.ne 1b
    eor x0, x0, x2
    eor x0, x0, x3
    ret
SIZE(aether_bench_body)
.globl NAME(aether_bench_body_end)
NAME(aether_bench_body_end):
.Lbody_end:

// The loader keeps the image mapped until the callback returns. The call
// through this entry and the callback itself are outside the timed region.
.p2align 2
.globl NAME(aether_bench_targets)
TYPE(aether_bench_targets)
NAME(aether_bench_targets):
    stp x29, x30, [sp, #-48]!
    mov x29, sp
    mov x9, x0
    adr x10, .Lecho
    adr x11, .Lbody
    adr x12, .Lbody_end
    stp x10, x11, [sp, #16]
    str x12, [sp, #32]
    add x0, sp, #16
    blr x9
    ldp x29, x30, [sp], #48
    ret
SIZE(aether_bench_targets)

#ifndef __APPLE__
.section .note.GNU-stack,"",%progbits
#endif
