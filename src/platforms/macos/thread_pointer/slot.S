// Ponte entre uma instrução convidada e o TLS público da ABI Darwin.
// A continuação e o x16 originais já estão salvos pelo stub do sítio.
.text
.p2align 2
aether_save_frame _aether_tls_slot_bridge
    bl _aether_current_tls_cell
    mov x16, x0
aether_restore_frame

aether_save_frame _aether_x18_bridge
    bl _aether_x18_cell
    mov x16, x0
aether_restore_frame
