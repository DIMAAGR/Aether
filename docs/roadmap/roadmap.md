# Roadmap técnico

O primeiro alvo é macOS ARM64 pela CLI, em modo headless. O recorte de admissão é ELF Android ARM64 compatível com páginas de 16 KiB, contrato documentado no AOSP a partir do Android 15. Antes das provas, fixar as ferramentas, os artefatos e o ambiente externo usado para comparação. [Contrato de páginas de 16 KiB](../research/viabilidade.md#android-15-arm64-com-páginas-de-16-kib)

O [quadro de tarefas](../../tasks/README.md) detalha as entregas, os critérios de conclusão e as dependências de cada prova.

## Provas incrementais

Cada linha exercita um contrato diferente. As duas primeiras provas após o ELF mínimo podem avançar separadamente quando suas dependências técnicas permitirem.

| Marco | Escopo | Critério de aceitação |
| --- | --- | --- |
| 1. ELF mínimo no Apple Silicon | Fixture NDK `arm64-v8a`, ELF64 `ET_DYN`, alinhado para 16 KiB, sem dependências externas, TLS, inicializadores nem syscalls. Mapear o formato validado com W^X e chamar o símbolo em processo filho. | A CLI produz os retornos esperados para dois pares de argumentos. Cabeçalhos, segmentos e símbolos são conferidos com ferramentas do NDK. ELF truncado, ABI errada e ELF exclusivo de 4 KiB são rejeitados antes da execução. Uma falha controlada encerra somente o filho e aparece no status da CLI. |
| 2. Memória, linking e ABI | Exercitar dados zero-inicializados, relocações relativas, uma importação conhecida e travessia da ABI com argumentos na pilha. Cobrir layouts com proteção representável no host de 16 KiB. | O resultado é igual no Aether e no Android de referência. Símbolo ausente e relocação fora do recorte geram diagnóstico. A página observada pelo convidado corresponde a 16 KiB, e as proteções efetivas e a liberação dos mapeamentos são verificadas no host. |
| 3. Entrada ELF, Bionic, TLS e Linux | Progredir para processo dinâmico com Bionic e linker originais selecionados. Exercitar resolução por namespace quando exigida. Exercitar identidade de thread, sincronização Linux e sinais exigidos pelo runtime. | O executável de teste inicializa Bionic e devolve o resultado de referência. Duas threads observam TLS independente, uma operação Linux tem retorno e erro comparáveis, e uma falha tratada retoma o contexto esperado. Registrar separadamente as chamadas por símbolo e as syscalls diretas que exigirem mediação. |
| 4. APK e DEX isolado | Inspecionar APK de teste. Executar uma classe mínima no ART Android original (`dalvikvm64`), inicialmente com interpretação e sem salvamento de perfis. Inventariar classes, bibliotecas, coletor e imagem de boot usados. | A CLI informa pacote, atividade de entrada quando presente, DEX e ABIs. O mesmo conjunto de artefatos Android produz saída e status conhecidos no Mac e na referência. Registrar revisão, configuração e dependências observadas. [Provas do ART](../research/art.md#ordem-das-provas) |
| Prova separada de JIT | Avaliar comportamentos de memória compartilhada, sincronização e publicação de código exigidos pelo ART. A execução interpretada é suficiente para o primeiro DEX. | Demonstrar geração, publicação, chamada em outra thread e invalidação na configuração efetiva de assinatura do macOS, com W^X. Se o padrão original não puder ser representado, registrar a limitação. |
| 5. IPC e serviço mínimo | Exercitar o primeiro serviço Android que o app exigir, com a estratégia de Binder e inicialização explicitada. | Dois processos descobrem o serviço e completam uma chamada com resposta esperada. O cliente observa a perda do serviço e a sessão encerra os recursos iniciados. |
| 6. APK próprio em janela | Abrir pela CLI o APK de uma Activity que mostra um botão. Adaptar superfície, apresentação, ciclo de vida e eventos. | O APK homólogo ao testado no Android abre uma janela no Mac. Um clique muda o estado visível a partir do código do app e o fechamento encerra a sessão. Registrar nível de API, estratégia gráfica e dependências do framework. |

Se uma prova não atingir o critério, preservar a menor reprodução e anotar a dependência bloqueante. Ao optar por refazer um contrato em vez de portar o componente, registrar a justificativa no ADR correspondente. A [engenharia](../engineering/engenharia.md) define os critérios adicionais para executar artefatos de terceiros.

A [matriz](../compatibility/matriz.md) registra os resultados e os [riscos e questões abertas](../research/registro.md) apontam os bloqueios por contrato.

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
