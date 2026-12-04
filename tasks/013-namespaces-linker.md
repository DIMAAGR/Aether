# AET-013 — Testar namespaces e visibilidade do linker

**Estado** — Concluída.

**Dependências** — [AET-012](012-bionic-e-linker.md).

## Entrega

Exercitar isolamento de símbolos e caminhos no linker original do Bionic, preservando a responsabilidade do linker pela busca, pelo vínculo do SONAME e pelas rejeições.

## Critérios de conclusão

- [x] Resolver dois arquivos de mesmo SONAME no escopo esperado e rejeitar símbolo e caminho fora do namespace permitido.
- [x] Registrar a dependência Android que motivou a prova e o comportamento de referência.

## Motivação no M03

Na execução observada de `dalvikvm64`, o linker abriu `/linkerconfig/com.android.art/ld.config.txt`, selecionou `libart.so` no APEX e abriu `libnativeloader.so` da mesma build. A implementação upstream de libnativeloader seleciona o namespace associado ao class loader e entrega a busca e o linking ao Bionic. Na ausência de uma segunda biblioteca com SONAME coincidente no DEX Probe, a fixture própria isola e testa diretamente esse contrato. [Artefatos do ART](022-artefatos-art.md) · [libnativeloader no AOSP](https://android.googlesource.com/platform/art/+/refs/tags/android-15.0.0_r7/libnativeloader/)

## Validação

As cópias de `libcollision.so` vieram do NDK r28c, com PT_LOAD compatíveis com 16 KiB e hashes distintos. O PIE abriu as duas pelo SONAME através de `android_dlopen_ext`. As chamadas aos símbolos resolvidos devolveram 7 e 35. O símbolo ELF interno ficou indisponível e a função pública dos provedores ficou fora da busca `RTLD_DEFAULT` do PIE. Por fim, o linker abriu o provedor direito por caminho absoluto no contexto esquerdo e negou sua carga com o diagnóstico de `aether_left`. As duas execuções encerraram com 42, valor obtido somente depois das verificações do PIE. [Fixture e reprodução](../tests/fixtures/linker-namespace/README.md) · [Evidência](../tests/differential/resultados/aet-013-namespaces.json) · [Entrada de namespaces do Bionic](https://github.com/aosp-mirror/platform_bionic/blob/android-15.0.0_r1/linker/dlfcn.cpp)

O worker fornece caminhos, descritores e mapeamentos RX explícitos. A busca de símbolos, a identidade dos handles e a política de isolamento permanecem no Bionic. A prova cobre namespaces e visibilidade no mesmo processo. O isolamento de aplicações no host tem critérios próprios.

O Android registrou a recusa em `/dev/socket/logdw`. No Aether, a família Unix datagrama fica indisponível no contrato de log deste perfil e o linker usa o `writev` real para stderr. Em uma rodada diagnóstica separada, a injeção de `EAFNOSUPPORT` na referência ativou o mesmo fallback e preservou a saída 42. A execução normal da referência, sem injeção, é o oráculo diferencial. [Código do log do Bionic](https://github.com/aosp-mirror/platform_bionic/blob/android-15.0.0_r1/libc/async_safe/async_safe_log.cpp)

[AET-018 e os contratos Linux do ART](018-dependencias-de-syscall.md) · [ADR 014](../docs/decisions/decisoes.md#adr-014--mediação-localizada-de-syscalls-linux)
