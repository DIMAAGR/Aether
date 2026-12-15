# Aether Probe

Aether Probe é a família permanente de fixtures do projeto. Cada prova usa uma biblioteca, um executável, um DEX ou um APK próprio para exercitar uma capacidade identificável. Criar o artefato quando o marco exigir, começando pela [fixture ELF já existente](../../tests/fixtures/elf-minimal/README.md). O [roadmap](../roadmap/roadmap.md) define a ordem, as dependências e o que conta como resultado em cada marco.

## Contrato de uma fixture

- Registrar finalidade, contrato exercitado, fonte, dependências e revisão das ferramentas. Quando houver build, registrar comando, opções, ABI, nível de API quando aplicável e hash do artefato.
- Declarar entradas, saídas, estado observável, falhas esperadas e configuração do Android de referência. Usar o mesmo artefato nos dois ambientes quando viável e registrar diferenças inevitáveis de host, como PID, timestamp e endereço.
- Automatizar quando houver uma execução reproduzível. Manter fontes em `tests/fixtures/` e artefatos gerados fora do Git. Usar suites de integração, conformance, diferenciais, regressão e segurança conforme existirem casos reais. Testes unitários Rust podem ficar junto dos módulos.
- Identificar se o resultado é inspeção estática, execução observada ou comparação diferencial. Um stub pode ajudar no diagnóstico e deve ficar identificado como capacidade ausente. Um resultado simulado não satisfaz uma prova de execução.

## Native Probe

1. Manter a biblioteca isolada `libaether_fixture.so` para validar argumentos, símbolo e retorno com valores distintos. O projeto já registra seu build e a verificação do artefato. Os resultados esperados estão na [AET-001](../../tasks/001-fixture-elf-arm64.md).
2. Acrescentar uma segunda fixture ELF isolada, com a assinatura C `int aether_probe(void)` e retorno `42`. Ela exercita o carregamento real em Apple Silicon como a primeira demonstração do Aether Probe. Para ligar o resultado ao binário, executar também uma variante controlada com retorno diferente pelo mesmo caminho e verificar qual artefato foi carregado. [AET-065](../../tasks/065-native-probe-42.md)
3. Empacotar exatamente o ELF da prova de `42` em um APK controlado, em `lib/arm64-v8a/libprobe.so`. O pacote terá manifesto e poderá conter DEX e recursos. A prova lê o ZIP/APK, seleciona a entrada ARM64, valida a biblioteca extraída, resolve `aether_probe` e executa o ELF pelo mesmo runner. Confirmar que o hash da biblioteca empacotada corresponde ao artefato isolado. [AET-066](../../tasks/066-native-probe-apk.md)

Saída observada na [AET-066](../../tasks/066-native-probe-apk.md), resumida. O manifesto e o DEX são validados no inventário, e a prova executa apenas a biblioteca nativa.

```text
$ aether probe tests/fixtures/probe-apk/build/probe.apk
APK analisado: pacote dev.aether.probe, 4 entradas, ABIs arm64-v8a
biblioteca extraída: lib/arm64-v8a/libprobe.so (1960 bytes, CRC-32 conferido)
sha256: b3e0f52e6e0280b689c4ce37b5dbe2afbbc3012306e943ccfe3e45e8e278df20
ELF: ELF64 AArch64 ET_DYN, SONAME libprobe.so
PT_LOAD 0x0425c..0x04264 r-x offset 0x25c align 0x4000
assinatura: int32_t aether_probe(void)
retorno: 42
```

## Provas seguintes

| Probe | Artefato inicial | Evidência principal |
| --- | --- | --- |
| System Probe | Executável nativo e fixtures pequenas | Comportamento Linux/Bionic comparado, incluindo erros, recursos e concorrência. |
| DEX Probe | Classe Java compilada para DEX | Execução do DEX original, resultado e exceção observados. |
| JNI Probe | DEX e biblioteca NDK, empacotados juntos quando o caminho exigir | Java chama uma função C. Casos posteriores exercitam callbacks, referências e threads. |
| Activity Probe | APK Android mínimo, com execução headless | Identidade, recursos, Application/Context, Intent e callbacks da Activity. |
| Visual Probe | APKs Java com texto, contador, entrada e layout | O clique altera o estado do app Android e o novo valor aparece na janela do Mac. |
| Flutter Probe | APK Android ARM64 em release do Flutter Counter App | O engine carrega, Dart AOT executa e um clique no app gera novo frame. Hot reload, DevTools e ADB continuam em provas distintas. |

## Provas gráficas nativas

| Probe | APK ou cenário | Oráculo |
| --- | --- | --- |
| 01 · Hello | Activity Java com texto | Primeiro frame, conteúdo, foco e fechamento |
| 02 · Counter | Activity Java com botão | Clique modifica o estado e o frame Android |
| 03 · Multi-instance | Mesmo Counter em duas sessões e combinação de APKs distintos | Valores divergentes, foco, estado independente, falha e encerramento de uma sessão sem afetar a outra, incluindo IPC, memória e posse dos buffers |
| 04 · Input | Activity com campos editáveis | Unicode, inserção via teclado físico, seleção, foco e cancelamento |
| 05 · Layout | Activity com lista rolável | Layout, scroll, densidade, redimensionamento e clipping |

As fontes dos quatro APKs dependem apenas do SDK Android. A prova Multi-instance acrescenta condições de execução ao Counter. As etapas de referência Android e de execução no Aether têm resultados separados. [AET-069](../../tasks/069-fixture-visual-probe.md)

As próximas provas reaproveitam o Activity Probe para Lifecycle e os testes de recursos e processo existentes onde houver contrato equivalente. Storage, Database, Network, Document e Clipboard dependem da admissão e das operações de sessão correspondentes. Graphics, Animation e Media ampliam as superfícies e codecs sob demanda. Thread, Service, Permission, Crash, Resource e Stress exercitam identidade, concorrência, autorização, contenção de falhas e liberação no recorte implementado.

## Apps reais após os Probes

Depois dos APKs controlados, priorizar apps open source com builds reproduzíveis. A sequência proposta começa com uma calculadora Android para framework e um editor para teclado e armazenamento. Depois vêm persistência local, networking/TLS, Flutter com navegação, Flutter com REST, plugins nativos, áudio e gráficos 3D. Apps comerciais selecionados entram depois que o perfil de isolamento e a admissão de APKs de terceiros tiverem evidência. [AET-045](../../tasks/045-expansao-apks-proprios.md) · [AET-062](../../tasks/062-admissao-apks-terceiros.md) · [AET-070](../../tasks/070-compatibilidade-apps-reais.md)

Para cada APK, registrar versão, origem, hash, ABI, requisitos, contratos, fluxos verificados, incompatibilidades, falhas e limites de segurança. A evidência se refere aos fluxos executados e fica na [matriz](../compatibility/matriz.md). O [plano de validação](validacao.md) define critérios para testes diferenciais, diagnóstico e segurança.
