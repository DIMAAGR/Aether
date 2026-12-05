// Mach-O ARM64 microbenchmarks. Each loop returns the same logical checksum.
.text

// x0 is a 4 GiB-aligned base. wN holds a byte offset and every load rewrites it.
.macro step op, reg
.ifc \op,native
    ldr x\reg, [x\reg, #8]
.endif
.ifc \op,fused
    ldr w\reg, [x0, w\reg, uxtw]
.endif
.ifc \op,add
    add x7, x0, w\reg, uxtw
    ldr w\reg, [x7]
.endif
.ifc \op,orr448
    orr x7, x\reg, #0x7000000000
    ldr w\reg, [x7]
.endif
.ifc \op,nullable
    add x7, x0, w\reg, uxtw
    cmp w\reg, #0
    csel x7, x7, xzr, ne
    ldr w\reg, [x7]
.endif
.ifc \op,stub
    b 1f
2:
    .pushsection __TEXT,__stubs_bench,regular,pure_instructions
1:
    ldr w\reg, [x0, w\reg, uxtw]
    b 2b
    .popsection
.endif
.endmacro

.macro accumulate
    add x9, x9, w3, uxtw
    add x10, x10, w3, uxtw
    add x11, x11, w3, uxtw
    add x12, x12, w3, uxtw
    add x13, x13, w3, uxtw
    add x14, x14, w3, uxtw
    add x15, x15, w3, uxtw
    add x16, x16, w3, uxtw
    add x17, x17, w3, uxtw
    add x19, x19, w3, uxtw
    add x20, x20, w3, uxtw
    add x21, x21, w3, uxtw
.endmacro

// x1 points to four starting offsets, x2 is the number of loop iterations.
// mode 1 walks one chain (four dependent accesses) and mode 4 walks four.
// mode 8 keeps 12 additional GPR values live across those four loads.
.macro kernel name, op, mode, spill=0
.p2align 6
.globl \name
\name:
    ldp w3, w4, [x1]
    ldp w5, w6, [x1, #8]
.ifc \op,native
    add x3, x0, w3, uxtw
    add x4, x0, w4, uxtw
    add x5, x0, w5, uxtw
    add x6, x0, w6, uxtw
.endif
.if \mode == 8
    sub sp, sp, #32
    stp x19, x20, [sp]
    str x21, [sp, #16]
    mov x9, #9
    mov x10, #10
    mov x11, #11
    mov x12, #12
    mov x13, #13
    mov x14, #14
    mov x15, #15
    mov x16, #16
    mov x17, #17
    mov x19, #19
    mov x20, #20
    mov x21, #21
.endif
0:
.if \spill
    str x21, [sp, #24]
.endif
    step \op, 3
.if \mode == 1
    step \op, 3
    step \op, 3
    step \op, 3
.else
    step \op, 4
    step \op, 5
    step \op, 6
.endif
.if \spill
    ldr x21, [sp, #24]
.endif
.if \mode == 8
    accumulate
.endif
    subs x2, x2, #1
    b.ne 0b
    uxtw x0, w3
.if \mode != 1
    add x0, x0, w4, uxtw
    add x0, x0, w5, uxtw
    add x0, x0, w6, uxtw
.endif
.if \mode == 8
    add x0, x0, x9
    add x0, x0, x10
    add x0, x0, x11
    add x0, x0, x12
    add x0, x0, x13
    add x0, x0, x14
    add x0, x0, x15
    add x0, x0, x16
    add x0, x0, x17
    add x0, x0, x19
    add x0, x0, x20
    add x0, x0, x21
    ldr x21, [sp, #16]
    ldp x19, x20, [sp]
    add sp, sp, #32
.endif
    ret
.endmacro

kernel _heap_dep_native, native, 1
kernel _heap_dep_fused, fused, 1
kernel _heap_dep_add, add, 1
kernel _heap_dep_orr448, orr448, 1
kernel _heap_dep_nullable, nullable, 1
kernel _heap_dep_stub, stub, 1
kernel _heap_ilp_native, native, 4
kernel _heap_ilp_fused, fused, 4
kernel _heap_ilp_add, add, 4
kernel _heap_ilp_orr448, orr448, 4
kernel _heap_ilp_nullable, nullable, 4
kernel _heap_ilp_stub, stub, 4
kernel _heap_pressure_native, native, 8
kernel _heap_pressure_fused, fused, 8
kernel _heap_pressure_add, add, 8
kernel _heap_pressure_orr448, orr448, 8
kernel _heap_pressure_nullable, nullable, 8
kernel _heap_pressure_stub, stub, 8
kernel _heap_pressure_fused_spill, fused, 8, 1

// The C probe copies this audited window, then replaces only the first word.
.p2align 2
.globl _heap_patch_input
_heap_patch_input:
    ldr w0, [x1]
Lheap_patch_return:
    ret
    ldr w0, [x0, w1, uxtw]
    b Lheap_patch_return
