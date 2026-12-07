// Copied to a separate guest RX page only by the clock diagnostic build.
// A single relocation supplies the same mediator used by adapted Bionic SVCs.
.section __DATA_CONST,__const
.balign 8
.globl _aether_vdso_start
_aether_vdso_start:
Lelf:
    .byte 0x7f, 0x45, 0x4c, 0x46, 2, 1, 1, 0
    .quad 0
    .short 3, 183                    // ET_DYN, EM_AARCH64
    .long 1
    .quad 0, Lprograms-Lelf, Lsections-Lelf
    .long 0
    .short 64, 56, 2, 64, 4, 0
Lprograms:
    .long 1, 5                       // PT_LOAD, PF_R|PF_X
    .quad 0, 0, 0
    .quad Lend-Lelf, Lend-Lelf, 0x4000
    .long 2, 4                       // PT_DYNAMIC, PF_R
    .quad Ldynamic-Lelf, Ldynamic-Lelf, Ldynamic-Lelf
    .quad Ldynamic_end-Ldynamic, Ldynamic_end-Ldynamic, 8
Ldynamic:
    .quad 5, Lstrings-Lelf           // DT_STRTAB
    .quad 6, Lsymbols-Lelf           // DT_SYMTAB
    .quad 10, Lstrings_end-Lstrings // DT_STRSZ
    .quad 11, 24                     // DT_SYMENT
    .quad 4, Lhash-Lelf              // DT_HASH
    .quad 14, Lsoname-Lstrings       // DT_SONAME
    .quad 0, 0
Ldynamic_end:
Lhash:
    .long 1, 2                      // One bucket, two dynamic symbols.
    .long 1, 0, 0                   // Bucket zero points to symbol one.
.balign 8
Lsymbols:
    .quad 0, 0, 0
    .long 1
    .byte 0x12, 0                    // STB_GLOBAL, STT_FUNC
    .short 3
    .quad Lclock-Lelf, Lclock_end-Lclock
Lstrings:
    .byte 0
    .asciz "__kernel_clock_gettime"
Lsoname:
    .asciz "linux-vdso.so.1"
Lstrings_end:
.balign 8
Lsections:
    .space 64                        // SHT_NULL
    .long 0, 11                      // SHT_DYNSYM
    .quad 2, Lsymbols-Lelf, Lsymbols-Lelf, Lstrings-Lsymbols
    .long 2, 1
    .quad 8, 24
    .long 0, 3                      // SHT_STRTAB
    .quad 2, Lstrings-Lelf, Lstrings-Lelf, Lstrings_end-Lstrings
    .long 0, 0
    .quad 1, 0
    .long 0, 1                      // SHT_PROGBITS
    .quad 6, Lclock-Lelf, Lclock-Lelf, Lclock_end-Lclock
    .long 0, 0
    .quad 4, 0
.balign 8
Lclock:
    stp x16, x30, [sp, #-16]!
    mov x8, #113
    ldr x16, Lbridge
    blr x16
    ldp x16, x30, [sp], #16
    ret
Lclock_end:
.balign 8
Lbridge:
    .quad _aether_diagnostic_vdso_bridge
Lend:
.globl _aether_vdso_end
_aether_vdso_end:
