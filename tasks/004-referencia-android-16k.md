# AET-004 — Fixar o Android de referência de 16 KiB

**Estado** — Concluída em 4 de dezembro de 2026.  
**Dependências** — —.

## Entrega

Definir o ambiente Android ARM64 usado nas comparações do Aether.

## Critérios de conclusão

- [x] Registrar versão, produto, revisão e configuração de build, com medição de páginas de 16 KiB no ambiente de referência.
- [x] Guardar origem e hashes dos artefatos usados e anotar a diferença entre a configuração Android de referência e a do Mac.

## Resultado

O Android de referência é o **Android 15 (API 35) do Android Emulator, com páginas de 16 KiB**, num AVD dedicado ao Aether. Ele roda o código ARM64 diretamente no Apple Silicon, pelo Hypervisor.framework. O [`reference.sh`](../tests/differential/reference.sh) cria o AVD, inicia ou reaproveita o emulador e confere o ambiente contra o [`reference.lock`](../tests/differential/reference.lock). O README da [suíte diferencial](../tests/differential/README.md#reproduzir-o-ambiente-em-outra-máquina) descreve como reproduzir o ambiente em outra máquina.

A escolha da API 35 segue a plataforma `android-35` das fixtures e a revisão `android-15.0.0_r1` usada nas leituras do código-fonte do AOSP.

### Ambiente observado

| Item | Valor |
| --- | --- |
| AVD | `Aether_API35_16K`, perfil `pixel_8`, criado pelo `avdmanager` sem alterar os AVDs existentes |
| Imagem | `system-images;android-35;google_apis_ps16k;arm64-v8a`, revisão 5 |
| Origem | `https://dl.google.com/android/repository/sys-img/google_apis/arm64-v8a-ps16k-35_r05.zip`, SHA-1 `9d834fe640beff22d25025a8028b98ab4366be4d` (repositório do SDK) |
| Fingerprint | `google/sdk_gphone16k_arm64/emu64a16k:15/AE3A.240806.043/12960925:userdebug/dev-keys` |
| Versão e API | Android 15, API 35, build `AE3A.240806.043`, `userdebug`, patch de segurança 2024-09-05 |
| Produto e ABI | `sdk_gphone16k_arm64`, `arm64-v8a` (lista de ABIs só `arm64-v8a`) |
| Kernel | `Linux 6.6.30-android15-8-gdd9c02ccfe27-ab11987101 aarch64` |
| Páginas | `getconf PAGE_SIZE` = 16384 e `KernelPageSize: 16 kB` em todas as regiões de `/proc/self/smaps`. O runner diferencial também lê 16384 por `sysconf(_SC_PAGESIZE)`. |
| CPU | Implementador `0x61` (Apple), com `paca`, `pacg`, `bf16` e `sb`, entre outras extensões |
| Configuração | 2 GiB de RAM, 4 núcleos, partição de dados de 2 GiB, GPU `swiftshader_indirect`, sem áudio, sem janela e boot frio (`-no-snapshot`, `fastboot.forceColdBoot=yes`), serial fixo `emulator-5584` |
| Ferramentas | Android Emulator 36.1.9.0 (build 13823996), `adb` 36.0.0 (SHA-256 `0e8bb380…defe94`), aceleração Hypervisor.Framework |

| Arquivo da imagem | SHA-256 |
| --- | --- |
| `kernel-ranchu` | `e8ac73e75665e94ae692c782cdde9a5f98f905d47eee4d9fde48892510232a58` |
| `ramdisk.img` | `5c5bd7b9577fe26df5f8b531dd8e0c7cbd432b7943e85a2cb84663fdb53a2e24` |
| `system.img` | `f540461938c431f81bc00d07d3e8f7154811133193282615984424cca1ed77a5` |
| `vendor.img` | `966beabfa21a6ac8a3d3d45c78c062f055a433f6d4222dd05c888ec86f14e90e` |
| `build.prop` | `ace08312e534e01c14b533c3e3702d378ff90a9fd5e6518e45510ae03c220721` |

### Verificação

- O boot frio levou 24 s. Uma segunda chamada a `reference.sh start` reaproveitou o emulador já iniciado sem reiniciá-lo.
- `reference.sh check --hashes` conferiu a revisão, os cinco hashes e o dispositivo em execução.
- Com o `reference.lock` alterado para `api=36`, a conferência falhou com `divergente: api=35, esperado 36`.

### Diferenças entre a referência e o Mac

| Aspecto | Android de referência | Aether no Mac |
| --- | --- | --- |
| Kernel e sinais | Linux 6.6. Acesso contra a proteção gera `SIGSEGV` com `SEGV_ACCERR`. | XNU. O mesmo acesso gera `SIGBUS` ([R01](../docs/research/registro.md)). |
| Carga de ELF | Linker do Android (`linker64`) por `dlopen` | Loader do Aether, com admissão restrita ao recorte |
| Página | 16 KiB | 16 KiB no Apple Silicon |
| Processo | Shell `adb` como usuário `shell`, SELinux do build `userdebug` | Processo filho supervisionado pela CLI, assinatura ad-hoc |
| Ambiente | Máquina virtual do emulador, não um aparelho físico | Host nativo |

### Limitações

- O emulador não é um aparelho físico. Kernel, firmware e drivers do `ranchu` diferem dos de aparelhos de 16 KiB, como os Pixel 8 com a opção de desenvolvedor de 16 KiB. Comparações que dependam de hardware exigem outra referência.
- A imagem é `userdebug` com `dev-keys`. Comportamentos ligados a builds `user` não estão cobertos.
- Para preparar o espaço em disco, foram removidos, com autorização, a imagem de 4 KiB `android-35;google_apis_playstore`, que nenhum AVD usava, e o cache `~/.gradle/caches`.

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)
