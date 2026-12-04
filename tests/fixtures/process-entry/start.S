.text
.global _start
.hidden _start
.type _start,%function
_start:
    mov x0, sp
    b inspect_entry
.size _start, .-_start
