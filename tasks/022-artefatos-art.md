# AET-022 — Fixar os artefatos coerentes de ART e libcore

**Estado** — Concluída no perfil interpretado de 16 KiB da referência.

**Dependências** — [AET-004](004-referencia-android-16k.md) e [AET-012](012-bionic-e-linker.md).

A prova usa a build Android 15 `AE3A.240806.043/12960925`, API 35 e kernel Linux 6.6.30. O conjunto foi capturado com o Android de referência ativo e comparado aos hashes originais antes de publicar o snapshot. APEX `com.android.art` versão 352090000, `com.android.i18n` e `com.android.runtime` versão 1, todos ativos e de fábrica. [Referência](../tests/differential/reference.lock) · [Lock ART e recursos](../tests/differential/art.lock)

| Componente | Identidade ou dependência verificada |
| --- | --- |
| `dalvikvm64` | `25d6cfdb0c6fd92d3076df03ec969bebeade7e6e59519501e937c8590a543d47`, ELF ARM64, intérprete `/system/bin/linker64`, `PT_TLS` vazio com alinhamento de 64 bytes. |
| `libart.so` | `a5012fc665ac8aaa42ddc0466be721bc1275370914e7d4b4c003dcb34bb03c0e`, GNU build ID `05bfa63ad29b97d7dde4e764ce193f37`, mais bibliotecas da mesma APEX e dependências explicitamente registradas. |
| Boot class path | `core-oj.jar`, `core-libart.jar`, `okhttp.jar`, `bouncycastle.jar` e `apache-xml.jar` da APEX ART, seguidos de `core-icu4j.jar` da APEX i18n. A execução com os cinco JARs ART isolados abortou durante o registro nativo da classe ICU. |
| Imagem de boot | O perfil solicita um caminho inexistente e desativa a geração de imagem. O próprio ART escolhe o fallback sem imagem e abre os JARs originais. |
| Recursos | Namespace ART do Bionic e lista explícita de cinco bibliotecas públicas do perfil. O inventário separa arquivos capturados e diretórios. Os dados necessários incluem ICU e o DEX próprio. |

O `dalvikvm64` do Android executou com `-Xint`, JIT desativado e sem solicitação de salvamento de perfil. A saída confirmou o coletor CMC. O caso normal exibiu `dex: 42` e `exception: NumberFormatException`, com status 0. O controle `throw` exibiu uma `IllegalStateException` real e terminou com status 1. A prova testa ambos com o mesmo SHA-256 do DEX. [Fixture e reprodução](../tests/fixtures/dex-probe/README.md) · [Trace por contrato](018-dependencias-de-syscall.md)

O script de captura prepara um namespace virtual limitado aos recursos observados. Os ELF, JARs e dados da referência permanecem fora do Git. [Inventário](../tests/differential/art-resources.txt) · [Captura](../tests/differential/art-assets.py) · [Janelas RX auditadas](../src/subsystems/linux/arch/aarch64_darwin/art-images.tsv)
