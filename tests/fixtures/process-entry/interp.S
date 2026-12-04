// Intérprete exclusivo da fixture, sem bibliotecas ou relocações.
// Consome a pilha inicial intacta e chama AT_ENTRY. A entrada da fixture
// devolve o resultado em x0. No Android, este intérprete encerra o processo.
.text
.global _start
.type _start,%function
_start:
    mov x20, x30
    ldr x9, [sp]
    add x9, sp, x9, lsl #3
    add x9, x9, #16
1:  ldr x10, [x9], #8
    cbnz x10, 1b
    mov x19, #0
    mov x12, #0
2:  ldp x10, x11, [x9], #16
    cbz x10, 3f
    cmp x10, #9
    csel x12, x11, x12, eq
    // AT_AETHER_TEST_RETURN: marcador privado de término cooperativo.
    mov x13, #0x6a11
    cmp x10, x13
    csel x19, x11, x19, eq
    b 2b
3:  blr x12
    cbz x19, 4f
    br x20
4:  mov x8, #93
    svc #0
.size _start, .-_start
