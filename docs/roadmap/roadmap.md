# Roadmap técnico

O primeiro alvo é macOS ARM64 pela CLI, em modo headless. O recorte de admissão é ELF Android ARM64 compatível com páginas de 16 KiB, contrato documentado no AOSP a partir do Android 15. Antes das provas, fixar as ferramentas, os artefatos e o ambiente externo usado para comparação. [Contrato de páginas de 16 KiB](../research/viabilidade.md#android-15-arm64-com-páginas-de-16-kib)

O [quadro de tarefas](../../tasks/README.md) detalha as entregas, os critérios de conclusão e as dependências de cada prova.

## Provas incrementais

O [Aether Probe](../engineering/aether-probe.md) fornece fixtures permanentes e controladas. As dependências abaixo são condições para validar cada marco. A preparação de fontes e a inspeção de artefatos podem avançar em paralelo quando houver evidência suficiente.

| Marco | Dependência | Evidência de conclusão | Tarefas |
| --- | --- | --- | --- |
| **M00 · Native Execution** | Toolchain e fixture ELF ARM64 de 16 KiB | Validar ELF64 AArch64, cabeçalhos, alinhamento e permissões de PT_LOAD. Mapear com W^X, resolver o símbolo, executar código do ELF no filho, capturar o retorno e liberar recursos. Preservar os casos com argumentos e demonstrar `aether_probe(void) → 42` com um caso de controle que devolve outro valor. Depois, extrair do APK o mesmo ELF e repetir o retorno. Rejeitar entradas inválidas e relatar falhas do filho. | [ELF isolado](../../tasks/002-execucao-elf-minima.md) · [Diagnóstico](../../tasks/003-validacao-cli.md) · [Probe 42](../../tasks/065-native-probe-42.md) · [Empacotamento](../../tasks/066-native-probe-apk.md) |
| **M01 · Native Compatibility** | Runner da prova ELF isolada e ambiente Android de referência | Usar fixtures pequenas para provar argumentos, retorno, variáveis globais, relocações, imports e dependências declaradas, incluindo `DT_NEEDED`. Testar inicializadores/finalizadores quando exigidos, ABI, alinhamento de pilha, registradores, TLS e proteção. Diagnosticar dependência ausente com erro explícito. | [Segmentos](../../tasks/006-segmentos-e-protecoes.md) · [Relocações](../../tasks/007-relocacao-e-relro.md) · [Imports](../../tasks/008-importacao-elf.md) · [ABI](../../tasks/009-abi-arm64.md) · [TLS](../../tasks/014-tls-e-registros.md) · [Inicializadores](../../tasks/068-ciclo-de-bibliotecas-elf.md) |
| **M02 · System Compatibility** | Contratos nativos exercitados em M01 | System Probe compara o subconjunto Bionic/Linux usado pela fixture. Exercitar mapeamento de memória, arquivos, descritores, ambiente, threads, sincronização, temporizadores e sinais conforme a necessidade. Verificar retorno, `errno`, concorrência, posse e liberação de recursos e negação de acessos fora do perfil. | [Bionic](../../tasks/012-bionic-e-linker.md) · [Memória Linux](../../tasks/015-contratos-linux-memoria.md) · [Sincronização](../../tasks/016-sincronizacao-e-identidade.md) · [Sinais](../../tasks/017-sinais-e-contexto.md) · [System Probe](../../tasks/067-system-probe-recursos.md) |
| **M03 · Managed Runtime** | Contratos Bionic/Linux requeridos pelo runtime e conjunto coerente de artefatos | DEX Probe roda o bytecode original, primeiro com ART interpretado. Comparar saída, resultado, status, exceções e falhas de resolução. Expandir casos de aritmética, classes, inicialização estática, objetos, arrays, strings e memória por capacidade. Registrar os bloqueios antes de avaliar outra estratégia. | [Artefatos](../../tasks/022-artefatos-art.md) · [DEX interpretado](../../tasks/023-dex-interpretado.md) · [Alternativas](../../tasks/024-alternativas-art.md) |
| **M04 · JNI Integration** | DEX interpretado e ABI nativa | JNI Probe começa com Java chamando uma função C da biblioteca Android original. Comparar argumentos, retorno, registro/resolução e referências locais e globais. Exercitar exceção, callback e threads nas fixtures que precisarem desses caminhos. | [JNI](../../tasks/025-jni-minimo.md) |
| **M05 · Android Application Lifecycle** | DEX e contratos de JNI e serviços efetivamente usados pelo APK | Activity Probe resolve pacote, recursos e Activity do manifesto, inicializa Application/Context, entrega Intent e executa callbacks do app. Provar Binder quando o serviço exigir. Comparar ordem de eventos e finalizar a sessão em modo headless. | [Inventário](../../tasks/020-inventario-apk.md) · [Activity Probe](../../tasks/027-fixture-activity.md) · [Binder](../../tasks/029-binder-transacao.md) · [Activity headless](../../tasks/031-activity-headless.md) |
| **M06 · Graphical Application** | Ciclo de vida M05 | Visual Probe exibe a Activity Kotlin com texto, botão e contador. A saída vem do app Android e passa pelo contrato de superfícies e composição. Um clique altera o contador, o novo frame aparece e fechar a janela encerra a sessão. Verificar foco e redimensionamento no recorte suportado. | [Superfície](../../tasks/032-superficie-2d-macos.md) · [Entrada e foco](../../tasks/033-entrada-e-foco.md) · [Visual Probe](../../tasks/069-fixture-visual-probe.md) |
| **M07 · Flutter Compatibility** | JNI, Activity e gráficos do perfil do Counter App | Flutter Probe carrega o APK ARM64 original em release, inicializa o Flutter Engine, executa Dart AOT e renderiza o Counter App. Um clique atualiza o estado e produz outro frame. Verificar encerramento e registrar Platform Channels e demais dependências exercitadas. | [Flutter Probe](../../tasks/050-flutter-apk-release.md) |
| **M08 · Real Application Compatibility** | Probes controlados e política de isolamento validada para o recorte escolhido | Avançar de calculadora e editor a persistência, rede/TLS, Flutter com navegação e plugins, áudio e 3D. Registrar versão, origem, hash, ABI, requisitos, riscos e fluxos efetivamente exercitados. | [Expansão](../../tasks/045-expansao-apks-proprios.md) · [Admissão](../../tasks/062-admissao-apks-terceiros.md) · [Apps reais](../../tasks/070-compatibilidade-apps-reais.md) |

A [prova separada de JIT](../../tasks/026-jit-memoria-executavel.md) deve verificar publicação, execução em outra thread e invalidação de código conforme o perfil de assinatura e W^X do macOS. M03 pode ser demonstrado com interpretação. A [integração de ferramentas](../research/ferramentas-android.md) segue como etapa posterior ao Flutter Probe em release.

## Critério para fechar um marco

Satisfazer os critérios do marco com evidência reproduzível, executar testes relevantes e regressões anteriores e registrar os contratos demonstrados, limitações e riscos conhecidos. Marcar claramente stubs, operações ausentes e testes condicionais. Um caso fora do recorte não herda a aprovação de outro. Ao fechar, atualizar o quadro, a [matriz](../compatibility/matriz.md), os [riscos](../research/registro.md) quando necessário e o [README](../../README.md) na mesma entrega.

## Prioridades que acompanham os marcos

| Momento | Critério adicional |
| --- | --- |
| Primeira prova ELF | Diagnosticar arquivo inválido, ABI errada, alinhamento incompatível e encerramento anormal. Registrar o retorno da fixture de referência e condições de execução. |
| Linking, runtime e serviços | Exercitar um contrato por vez em provas diferenciais. Comparar ART original e alternativas conforme os bloqueios observados. Registrar causa e etapa de cada falha. |
| Antes de APKs de terceiros | Validar isolamento de recursos e identidade no host com testes positivos e negativos, incluindo concorrência entre sessões e limpeza após falha. |
| Primeira Activity estável | Medir startup, CPU ociosa, memória e frame time. Usar a referência para decidir se lazy initialization, cache ou compartilhamento trazem ganho sem comprometer isolamento. |
| Desenvolvimento Android | Começar por CLI, logs, reset e testes repetíveis. Depois provar descoberta ADB, instalação, lançamento e depuração autorizada. Hot reload e DevTools exigem uma prova Flutter em debug. |

[Diagnóstico, conformance e metas](../engineering/validacao.md) · [Integração com ferramentas Android](../research/ferramentas-android.md)

## Depois do fluxo pela CLI

Expandir a compatibilidade com um APK de referência por vez. Avaliar integração gráfica acelerada, serviços adicionais e o porte para Windows com os testes existentes como referência. Retomar o launcher Flutter em uma fase posterior, com o fluxo do terminal estabilizado e uma interface de integração definida pelo uso real.
