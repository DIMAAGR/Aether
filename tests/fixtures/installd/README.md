# seapp_contexts da referência

`plat_seapp_contexts` foi extraído de `/system/etc/selinux` da imagem Android 15 fixada em [reference.lock](../../differential/reference.lock). Ele define o rótulo dos dados de cada app e acompanha a política SELinux da mesma imagem. O SHA-256 é `1c11a3948878598e79a798fb2dec66e610fccb8e3d53082c40535ca2a97fefbf`.

O arquivo vem de `system/sepolicy` do AOSP, em domínio público. Os arquivos equivalentes de vendor e system_ext estão vazios nessa imagem.

O `installd` da sessão o lê, e os testes unitários o usam para comparar os rótulos com os observados na referência. [AET-121](../../../tasks/121-installd-rust.md)
