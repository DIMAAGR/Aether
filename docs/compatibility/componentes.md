# Grafo de dependências e reaproveitamento

A seta vai do consumidor à sua dependência. As camadas abaixo são cortes de investigação, com evidência estática nas arestas observadas e decisões de integração ainda em aberto. Uma aresta confirmada no Android descreve um contrato a entender. Ela só entra na composição do Aether quando o caso-alvo mostrar a necessidade de fornecê-la.

| Corte | Arestas e estado da evidência | O que fechar na próxima prova |
| --- | --- | --- |
| G1 · ELF mínimo | Fixture → segmentos ELF e ABI ARM64 → memória e execução do host. **Proposta.** A gABI e as duas ABIs são referências documentais. | Um símbolo, retorno conhecido e rejeição de alinhamento incompatível. |
| G1 · Importação ELF | `libaether_import.so` → `libaether_provider.so` → função ARM64 `aether_scale`. **Observada em execução** no macOS e Android. | A assinatura inteira da [AET-008](../../tasks/008-importacao-elf.md) continua na baseline diferencial. |
| G1 · Assinatura mista | Runner → função ELF resolvida → callback inteiro local. **Observada em execução** nas duas direções. A adaptação de pilha ocorre na entrada do ELF no Mac. | Exercitar outra assinatura somente quando um consumidor a exigir. [AET-009](../../tasks/009-abi-arm64.md) |
| G2 · Entrada do PIE | Execução do intérprete próprio → AT_ENTRY → leitura de argv/envp/auxv. Observada no Mac e no Android. | A cadeia da fixture termina no próprio PIE com resultado dependente dos dados. [AET-011](../../tasks/011-entrada-processo-elf.md) |
| G2 · Linker original | PIE → linker64 → libc.so e libdl.so → `getpagesize` e `_exit`. Cadeia observada até a execução do PIE nos dois ambientes. | O linker define os namespaces, resolve símbolos e reloca os ELF da referência. [AET-012](../../tasks/012-bionic-e-linker.md) |
| G2 · Processo nativo | Executável dinâmico → linker Bionic → pilha inicial, vetor auxiliar, bibliotecas e TLS. Bionic → contratos Linux de memória, threads e arquivos. **Confirmado em fonte.** | Distinguir dependências iniciais de símbolos e operações usadas só depois. Exercitar símbolos no namespace correto e sinais no processo filho. |
| G2 · x18 e ShadowCallStack | Bionic → x18 da thread → pilha sombra do código convidado. Escrita de x18 **confirmada em fonte** no linker e na libc. A aresta é **condicional**: só código compilado com SCS a desreferencia, e nenhum ELF da imagem de referência o faz. Divergência **observada em execução** numa biblioteca SCS própria. | Preservar x18 com prova diferencial ou recusar o código SCS com diagnóstico. [AET-091](../../tasks/091-x18-e-shadow-call-stack.md) |
| G3 · DEX isolado | `dalvikvm64` → JNI Invocation → `libart` → boot class path, `libsigchain`, `libnativeloader`, Palette e Bionic. ART → memória, sincronização, sinais e TLS Linux/Android. **Confirmado em fonte**, com caminho exato dependente da build. | O DEX interpretado roda na referência com seis JARs, sem imagem de boot. ART → heap com referências de 32 bits foi observado no Mac, bloqueado pelo espaço de endereços baixo. [AET-022](../../tasks/022-artefatos-art.md) · [AET-023](../../tasks/023-dex-interpretado.md) |
| G3 · Heap ART no Mac | ART original → janela abaixo de 4 GiB, **bloqueio observado**. APEX experimental → Bionic original → arena alta e heap SemiSpace, **observados em execução**. Bionic → `RLIMIT_STACK` → `/proc/self/stat`, **novo bloqueio observado**. Configuração opcional → autorização Apple → heap baixo, **a provar**. | Fornecer a visão da pilha em procfs e validar threads, DEX e coleta reais. [AET-023](../../tasks/023-dex-interpretado.md) · [AET-024](../../tasks/024-alternativas-art.md) |
| G4 · Serviço e Activity | Activity/framework → gestão de pacote, atividade e janela → interfaces Binder/AIDL → serviços e bibliotecas nativas. **Confirmado em fonte para o Android.** O recorte necessário à fixture é **hipótese**. | Rastrear primeiro serviço, permissões, recursos e callbacks. Identificar quais dependências do System Server podem ser atendidas por composição mais estreita. |
| G5 · Janela e entrada | Superfície Android → buffers, sincronização e composição → apresentação e entrada no Mac. **Confirmado** até a infraestrutura Android. Backend macOS é **proposta**. | Exercitar pixel, clique, foco e vida útil do buffer. Separar API de renderização de compositor. |
| Transversal | Artefatos e serviços → caminhos, propriedades e configuração. Chamadas IPC → identidade e permissões. Processo efetivo → isolamento imposto pelo host. **Confirmado como fronteiras**, estratégia a provar. | Testar negação, dependência ausente, inicialização incremental e limpeza de sessão. |
| Transversal · Runner macOS | Assinatura do Mach-O → App Sandbox → autorização de leitura pelo worker. Hardened Runtime → autorização de executar a página ELF. **Observadas em execução** no perfil experimental. | Medir acessos a recursos pelo código convidado e validar assinatura de distribuição. [AET-037](../../tasks/037-perfil-runner-macos.md) · [AET-038](../../tasks/038-isolamento-arquivos-e-rede.md) |

Referências dos cortes. [ELF e ABI](../research/viabilidade.md) · [ART, dependências e fontes pinadas](../research/art.md) · [Pilha Android](../foundation/android.md) · [SurfaceFlinger e WindowManager](https://source.android.com/docs/core/graphics/surfaceflinger-windowmanager)

Durante a execução da fixture, o Bionic consome memória, identidade, sinais, descritores e o gate de x18. O namespace da sessão fornece os arquivos e as propriedades da build pinada. A AET-015 possui o mapeamento de arquivo, com o descritor resolvido pela AET-067. [Contratos de memória](../../tasks/015-contratos-linux-memoria.md) · [Bootstrap](../../tasks/012-bionic-e-linker.md)

## Estratégia por componente

As classificações abaixo são preferências ou candidatos. A origem de cada componente escolhido deve registrar revisão, opção de build e a fronteira que ele satisfaz.

| Componente | Estratégia | Condição |
| --- | --- | --- |
| ART Android ARM64 e bibliotecas de classes da mesma build | **Reutilização direta** como preferência, disponibilizando o ambiente que os ELF e classes esperam | Validar DEX interpretado, TLS, sinais, linker e dependências do boot class path. |
| Linker e bibliotecas necessárias da Bionic | **Reutilização com adaptação**. O linker e as bibliotecas originais fazem a carga, com mediação localizada de TLS, SVC e usos explícitos de x18. | Admitir as janelas RX e PT_GNU_RELRO conferidas para cada revisão. Comparar a mesma fixture e seus contratos na referência. |
| ART Darwin/Mach-O | **Portabilidade para o host**, candidata de comparação | Considerar quando a prova da variante Android localizar um bloqueio concreto de custo elevado. |
| Loader ELF mínimo, operações Linux necessárias, propriedades e identidade do app | **Implementação de contrato equivalente** | Preservar semântica observável, incluindo erros, isolamento de identidade e granularidade de memória. |
| Classes, recursos e serviços AOSP | **Reutilização direta ou com adaptação**, decisão por classe, serviço e dependência | Confirmar a cadeia efetiva da fixture, inclusive JNI, AIDL, Binder e entradas de configuração. Uma interface de serviço pequena também pode receber implementação equivalente. |
| ANGLE, MoltenVK ou recursos de janela e apresentação do hospedeiro | **Substituição por componente existente**, candidata por API | Medir extensões, formato de buffers e sincronização. ANGLE atende a uma superfície GLES/EGL e MoltenVK a Vulkan sobre Metal. |
| Boot de aparelho, ROM, imagem Android e virtualização como execução do app | **Funcionalidade fora do escopo** | Artefatos extraídos de uma build e ambientes externos de comparação podem fundamentar os testes. |

Antes de combinar revisões, verificar SONAME e ABI de bibliotecas, símbolos versionados, dependências tardias, compatibilidade entre ART, libcore e imagens compiladas, e versões de AIDL onde aplicável. Começar com artefatos coerentes da mesma build para o primeiro DEX. Compatibilidade entre revisões exige um teste próprio. Selecionar por componente e registrar origem, licença e revisão sem trazer a árvore inteira para o projeto.

Os cortes G2 e G3 têm registro de build, hashes, avisos empacotados, fontes e patches. O caminho verificado reproduz os binários da referência por captura e o componente de heap alto por compilação. [Proveniência upstream](proveniencia-upstream.md) · [AET-063](../../tasks/063-proveniencia-upstream.md)

Em cada prova, acrescentar ao grafo o consumidor, o fornecedor, a condição de uso e a evidência. Marcar arestas como confirmadas em fonte, observadas em execução ou hipóteses a verificar. Dependências encontradas apenas em configurações alternativas ficam descritas como condicionais.

G2 · Linker → TLS da thread → primeira syscall Linux getpid. As duas primeiras arestas foram observadas no M3. A continuação depende da semântica Linux. [AET-014](../../tasks/014-tls-e-registros.md)
