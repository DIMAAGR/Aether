# AET-037 — Definir e testar o perfil de isolamento do runner

**Estado** — Concluída para o perfil experimental de fixtures próprias no macOS.

**Dependências** — [AET-003](003-validacao-cli.md).

## Entrega

Avaliar assinatura, configuração do runner e controles efetivos do Mac para fixtures próprias.

## Critérios de conclusão

- [x] Registrar o perfil reproduzível e demonstrar quais recursos o Mac permite ou nega efetivamente.
- [x] Registrar limitações de assinatura ou memória executável sem ampliar permissões por conveniência.

## Procedimento

Em 5 dez. 2026, no Apple M3 com macOS 27.0 (26A428), páginas de 16 KiB e SIP ativo, o roteiro compilou o Aether em `release` com Rust 1.100.1 e recompilou o Native Probe e a fixture de trap com o NDK r28c. Usou Apple Clang 21.0.0 para o executável do host. Cada perfil usou uma cópia do mesmo Mach-O em diretório temporário. O mesmo `libprobe.so`, com SHA-256 `b3e0f52e6e0280b689c4ce37b5dbe2afbbc3012306e943ccfe3e45e8e278df20`, foi copiado para dentro e para fora do bundle. O caso permitido confere o hash lido no filho, as proteções, o retorno e a liberação.

```sh
python3 tests/differential/host/runner_profile.py
```

O roteiro verifica a assinatura e os entitlements efetivos de cada cópia. Para App Sandbox, o único entitlement é `com.apple.security.app-sandbox`. Os bundles usam IDs fixos de teste e são invocados pelo terminal. O roteiro remove suas cópias temporárias ao sair. O macOS pode manter os contêineres associados a esses IDs. A gestão desses contêineres e assinaturas para distribuição fica em aberto. [Saída dos testes e diagnóstico do macOS](evidencias/037-runner-profile.txt) · [App Sandbox e acesso a arquivos](https://developer.apple.com/documentation/security/accessing-files-from-the-macos-app-sandbox)

## Resultado

| Perfil assinado ad hoc | Leitura do Native Probe | Entrada no ELF e supervisão |
| --- | --- | --- |
| CLI padrão, sem entitlements | Cópia em `/private/tmp` permitida | Retorno 42 e liberação de 49.152 bytes. A fixture com trap encerrou o filho com `SIGTRAP` e a CLI reportou saída 5. |
| CLI com Hardened Runtime, sem entitlements | Cópia em `/private/tmp` permitida | A região de código apareceu `r-x`. O primeiro fetch de instrução recebeu `SIGKILL` e a CLI reportou saída 5. |
| CLI avulsa com App Sandbox | CLI termina antes de ler a fixture | `SIGTRAP` durante `_libsecinit_appsandbox`, antes de apresentar o uso da CLI. |
| Bundle com App Sandbox | Leitura em `Contents/Resources` permitida. Cópia idêntica em `/private/tmp` negada com `EPERM` no filho antes de mapear. | Retorno 42, liberação de 49.152 bytes e trap controlado com saída 5. |
| Bundle com App Sandbox e Hardened Runtime | Leitura em `Contents/Resources` permitida. Cópia externa negada com `EPERM`. | O primeiro fetch do ELF interno recebeu `SIGKILL` e a CLI reportou saída 5. |

Nos dois perfis com Hardened Runtime, o macOS classificou a terminação como `CODESIGNING 2 / Invalid Page`, com PC igual à base mais o endereço de `aether_probe`. A proteção `r-x` da página e a autorização para executar suas instruções são verificações distintas. Os caminhos exercitados preservam W^X e pilha NX, sem `MAP_JIT` e sem exceções de memória executável ou de validação de bibliotecas. [Hardened Runtime](https://developer.apple.com/documentation/security/hardened-runtime) · [Memória executável no Apple Silicon](https://developer.apple.com/documentation/apple-silicon/porting-just-in-time-compilers-to-apple-silicon)

## Fronteira da prova

O bundle ad hoc com App Sandbox é um perfil experimental reproduzível para fixtures que viajam como recursos do próprio bundle. A negação observada cobre a abertura do ELF pelo worker. A [AET-038](038-isolamento-arquivos-e-rede.md) cobre acessos originados no código convidado, caminhos indiretos, descritores herdados e rede. O acesso autorizado a APKs externos e a execução de código não confiável seguem dependentes de prova.

A Apple exige Hardened Runtime para notarização. O perfil experimental atual, com o ELF copiado para páginas anônimas, deixa a distribuição notarizada dependente de outra prova. A [AET-026](026-jit-memoria-executavel.md) trata da publicação de código JIT. [Requisitos da Apple](https://developer.apple.com/documentation/security/hardened-runtime)

A [AET-092](092-publicacao-codigo-hardened-runtime.md) atribuiu a negação à exigência de assinatura das páginas executáveis. Ela mediu `MAP_JIT` com `allow-jit`, Mach-O assinado e `allow-unsigned-executable-memory` como controle, e registrou uma estratégia proposta. [Publicação de código no macOS](../docs/research/codigo-executavel-macos.md)

## Regressão

`tests/verify.sh --android` passou com a baseline M00, 131/131 testes convencionais, 72/72 classificações diferenciais esperadas e 11/11 verificações de segurança. Os 72 casos conservaram os hashes estáveis, os resultados, as proteções e a liberação do [registro diferencial do M03](../tests/differential/resultados/m03-native-android15-16k.json). As provas de TLS e relógio de CPU também passaram. A assinatura e o sandbox são controles do macOS, verificados pelo roteiro local da tarefa.

[Controle experimental de arquivos e rede](038-isolamento-arquivos-e-rede.md#controle-nativo-de-15-dez-2026) · A negativa observada no bundle ad hoc é específica ao perfil testado. A validação dos workers hospedados continua nas AET-038 e 039.
