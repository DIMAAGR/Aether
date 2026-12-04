// Fixture de proteção. A página de pilha contém uma instrução de trap
// conhecida. Falta de acesso comprova NX; SIGTRAP indicaria execução.
.text
.global aether_stack_nx
.type aether_stack_nx, %function
aether_stack_nx:
    sub sp, sp, #16
    mov w9, #0xd4200000
    str w9, [sp]
    mov x9, sp
    br x9
.size aether_stack_nx, .-aether_stack_nx
