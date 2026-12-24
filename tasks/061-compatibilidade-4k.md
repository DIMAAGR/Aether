# AET-061 — Compatibilidade de ELF 4 KiB em hosts de 16 KiB sob W^X

**Estado** — Em andamento · antecipada oficialmente para o **M07.5** em 24/12/2026 por decisão do mantenedor.  
**Decisões** — [ADR 109](../docs/decisions/decisoes.md#adr-109--separação-entre-admissão-de-apk-e-compatibilidade-de-elf-4-kib-sob-wx) · [ADR 006](../docs/decisions/decisoes.md).  
**Dependências** — [AET-006](006-segmentos-e-protecoes.md), [AET-045](045-expansao-apks-proprios.md).

## Entrega

1. Separar estruturalmente a **admissão do APK** da **compatibilidade de carregamento das bibliotecas nativas** (`.so`), sem tratamento por nome de pacote e preservando integralmente a baseline M00 (`aether doctor`, `aether probe`, `aether call` com `libaether_fixture_4k.so`).
2. Investigar o modo de compatibilidade de 16 KiB do AOSP upstream (`bionic/linker/linker_phdr.cpp`), classificar layouts de segmentos ELF 4 KiB (`PT_LOAD`, `PT_GNU_RELRO`, relocações `RELA`, `ADRP` ARM64) e implementar carga e execução efetivas de ELFs 4 KiB compatíveis preservando **W^X estrito** (zero páginas `RWX`).
3. Provar a estratégia em fixture própria (NDK r28c, `-Wl,-z,max-page-size=4096 -Wl,-z,relro,-z,now`) com controle negativo de conflito W^X (`-Wl,-z,norelro`) e verificação das proteções reais no kernel macOS (`mach_vm_region`), além de validar nos fluxos reais de **microG**, **ES File Explorer**, **Uptodown** e **F-Droid**.

## Levantamento medido em APKs reais (24/12/2026)

| APK | Biblioteca `arm64-v8a` (`p_align = 0x1000`) | Última pág. 16 KiB `R-X` | Início `RW` mutável (pós-`PT_GNU_RELRO`) | Conflito W^X? |
| --- | --- | --- | --- | --- |
| microG GmsCore `v0.3.19.252432` | `libc++_shared.so` | `0x4e` (`rx_end=0x13bb40`) | `0x51` (`0x147000`) | Não (`WxSafe`) |
| microG GmsCore `v0.3.19.252432` | `libconscrypt_gmscore_jni.so` | `0x7a` (`rx_end=0x1ea34c`) | `0x80` (`0x202000`) | Não (`WxSafe`) |
| microG GmsCore `v0.3.19.252432` | `libcronet.102.0.5005.125.so` | `0x167` (`rx_end=0x59ead0`) | `0x170` (`0x5c0000`) | Não (`WxSafe`) |
| microG GmsCore `v0.3.19.252432` | `libimage_processing_util_jni.so` | `0x1` (`rx_end=0x7570`) | `0x2` (`0x9000`) | Não (`WxSafe`) |
| microG GmsCore `v0.3.19.252432` | `libmapbox-gl.so` | `0x251` (`rx_end=0x946bb0`) | `0x25c` (`0x973000`) | Não (`WxSafe`) |
| ES File Explorer `4.4.2.2.1` | `libcrashsdk.so` | `0x26` (`rx_end=0x99b3c`) | `0x27` (`0x9e000`) | Não (`WxSafe`) |
| ES File Explorer `4.4.2.2.1` | `lib7-Zip-JBinding.so` | `0x96` (`rx_end=0x25b908`) | `0x9c` (`0x271000`) | Não (`WxSafe`) |

Todas as 7 bibliotecas medidas seguem o layout `(RO|RX)* -> (RW prefixo RELRO) -> (RW mutável)*` do `bionic/linker/linker_phdr.cpp` no Android 15/16: a porção gravável que compartilha página de 16 KiB com `R-X` é 100% `PT_GNU_RELRO` (somente leitura após relocação), permitindo transição unidirecional `RW -> R-X` sem nenhuma página `RWX` em qualquer instante.

## Critérios de conclusão

- [x] Registrar os APKs reais, layout de segmentos (`PT_LOAD` + `PT_GNU_RELRO`), análise AOSP upstream e proteções W^X mantidas ([ADR 109](../docs/decisions/decisoes.md#adr-109--separação-entre-admissão-de-apk-e-compatibilidade-de-elf-4-kib-sob-wx)).
- [ ] Separar admissão de APK de compatibilidade de `.so` (`admission_check.rs`, `inspection.rs`, `doctor.rs`) preservando a baseline M00.
- [ ] Implementar classificador estrutural e loader compatível de ELF 4 KiB sob W^X (`elf/headers.rs`, `elf/mod.rs`, `loader/`), recusando conflitos reais W^X.
- [ ] Provar execução efetiva de ELF 4 KiB com `RELRO` + relocações + `.data`/`.bss` em fixture própria NDK r28c, com controle negativo de conflito W^X (`-z norelro`) e verificação de proteções no kernel macOS (`mach_vm_region`, zero `rwx`).
- [ ] Validar em fluxos reais com **microG**, **ES File Explorer**, **Uptodown** e **F-Droid**, preservando a baseline M00.

[Referência de escopo](../docs/foundation/estrategia.md#sequência-de-investimento)
