# AET-241 · Organização por fases

Decisão do mantenedor de 30/12/2026, complemento aos [requisitos](requisitos.md) e ao [mapa de migração](indices/migracao.tsv). A mudança rege o trabalho restante a partir de 2312598f. Preservar as ondas, commits, testes, provas, ADRs e critérios anteriores. Nenhum checkpoint encerra uma fila.

## Responsáveis e ordem

| Responsável | Produção | Checkpoint |
|---|---|---|
| Coordenação | src/core, arquivos da raiz de src, build.rs, integração, ferramentas e instalador | core_onda2 e governança |
| Subsystems | src/subsystems inteiro, inclusive Android, Linux, execution, guest_abi, environment e zephyr | por subpasta |
| Interfaces e Platforms | src/interfaces, src/platforms e interfaces externas em interfaces/ | separar as três origens |
| Shared | src/shared | algoritmos, codecs e utilitários |

Testes e materiais de evidência permanecem com o responsável pelo código testado. Coordenação mantém os arquivos comuns. O site é um repositório separado. Máximo de três subagentes. Somente coordenação publica, compila em lote, atualiza índices, limpa artefatos e administra recursos compartilhados. Preservar release, auxiliares, fixtures, APKs, volumes e aplicações pessoais. Separar compilação e indexação pesada sob pressão de memória.

1. Recuperar o pedido e adendos, [quadro](../../../tasks/README.md), ADRs, taxonomia, QGK, contratos por regime, fontes, inventários, testes e perfis pertinentes. Inventariar e compreender cada método original por identidade, sem somar revisitas.
2. Documentar responsabilidade, chamadores e chamados, consumo indireto, macros, FFI, callbacks, regime, estado, frequência, concorrência, duração de vida e liberação de recursos. Comparar equivalentes e registrar oportunidades de custo como hipóteses.
3. Consultar os outros agentes e o destino. Registrar símbolo, comportamento, diferenças, consumidores, alternativa, benefício, riscos e testes. Coordenação arbitra e aprova mudanças entre áreas.
4. Fixar contratos e reversão, testar primeiro, mover ou reutilizar, migrar consumidores, retirar redundâncias e verificar dependências e recibos. Registrar separadamente correções necessárias. Preservar contratos públicos, ordem, diagnóstico, ownership e isolamento.
5. Exigir cobertura individual, proprietários, reconciliação, duplicações resolvidas ou justificadas, dependências válidas, testes e revisão independente. Pendências explícitas não contam como aprovações. Responsáveis que esgotarem a fila ajudam nas auditorias.
6. Só após estabilização global rever custo por método, frequência, caminho crítico, complexidade de tempo e espaço, alocações, cópias, I/O, syscalls, esperas, contenção, paralelismo e preparação tardia. Registrar custo da solução, contrato em risco, ganho esperado e prova comparável antes de editar.
7. Usar Aether Traces opcional dentro do orçamento de overhead. Distinguir tempo total, próprio, CPU, espera, chamadas, PID/TID, paralelismo, caminho crítico, memória e alocações. Identificar amostras e builds equivalentes. Sobreposição ou contagem isolada não prova ganho na abertura.
8. Validar em lote e manter as condições de integração e M00. Separar revisão, custo, duplicação, Core, QGK, consumidores, instrumentação e validação.

Recuperar a posição de cada fila após compactação. Context Mode MCP para investigação, GitNexus para grafo e RTK para comandos compatíveis. A conexão MCP integrada expirou em 300 s. A conexão local stdio context-mcp --agent codex respondeu. O anexo de instruções externo à árvore exigiu leitura direta. Uma chamada com parâmetro ausente trouxe build.rs por engano, sem uso como evidência. A otimização experimental da prévia foi guardada separadamente no stash identificado por “AET-241 preview memory pilot”, sem publicação.

## Inventário arquitetural

Revisão independente de Shared após 084b6875. A comparação textual de posições aceitava substrings e ignorava colunas. O verificador agora reutiliza o recibo inteiro de --calls de src, exige arquivo, linha, coluna e nome, registra destinos atuais não conciliados, remove a possibilidade de manter uma identidade trocando seu nome ou arquivo sem declarar mudança, verifica remoções e congela o conjunto das 6.930 identidades originais. G04 entra na lista de revisão independente na unidade global @tree. Uma coincidência de posição ainda não prova equivalência semântica.

N9tMwEZq e yeIfhKEz cobriram os vermelhos. dpxrCB3g identificou argumento duplicado na fixture temporária, corrigido antes de EJ2LtdPq. AXxtBBUe passou 35 testes. A amostra g71ncpqN tinha 7.054 métodos correntes, 431 decisões submetidas, duas origens pendentes explícitas, 6.497 ausentes e uma criação. Os 6.623 métodos atuais sem correspondência com uma decisão ainda não são classificados como novos.

O [relatório incremental](../../../tools/architecture/README.md#phase-ledgers) cruza as 6.930 identidades de revisoes.tsv com os pareceres novos. A seleção de 5.471 posições em oito filas da segunda onda contém 11 deslocamentos documentados em posicoes_onda2.tsv. Uma posição deslocada conserva a identidade. A fila original do Core até 239 continua como evidência anterior. O responsável pela raiz também cobre entradas e responsabilidades do Core em outras filas, totalizando 985 origens no registro comum.

Primeiro checkpoint conjunto com 404 decisões submetidas, duas origens explicitamente pendentes e 6.524 ainda sem linha. Os 404 incluem registros à espera de revisão independente. Há uma criação suplementar. Não somar contadores de pendências, pois podem coincidir. [Shared](shared_continuo.md), [Subsystems](subsystems_arquitetura.md), [Interfaces e Platforms](interfaces_continuo.md) e [Core](indices/fase_core.tsv). Interfaces externas e declarações suplementares devem ser reconciliadas separadamente antes da estabilização.

EWTtJsCp e B9DOhn8w registram os vermelhos de governança. 1vOSpU9c passou 33 testes. O relatório parcial khyTG8IX manteve 37 requisitos sem prova de 39, sem violação determinística dos requisitos anteriores. v6nkM6dm e HCILJzLO passaram migração e consumidores. A atualização bVm6Dbnd confirmou no GitNexus a aresta entre o consumidor Android e o diretório ZIP via leitor APK no commit fefb1b58.

## ZIP e APK

Decisão conjunta dos três responsáveis e da coordenação. A origem shared/codecs/zip/directory.rs#206:19#apk_sig_block_from_file interpretava estrutura específica do APK. A leitura genérica do deslocamento do diretório permanece em ZipArchive::directory_offset_from_file. Android settings/signing/file.rs recebe a interpretação do bloco e verified_signing_info_from_file passa a chamá-la. Removido o método específico de Shared. O Core não decide o formato Android, Platforms não deve interpretar o arquivo e Interfaces só apresentam o resultado. Não foi criada dependência de Shared para Android.

Preservar leitura posicional, metadados ZIP privados, limites, erros, guarda keystore e verificações de assinatura. O caso legado passou a usar uma fixture ZIP fixa e exige InvalidData nos dois negativos. O inventário exige a identidade original congelada, a nova impressão do teste e a declaração condicional do módulo. Reversão conjunta dos dois leitores, chamada, teste e rota. Sem alegação de desempenho ou mudança de QGK.

R241-ZIP6. d4AWNjYq acusou ausência da nova API. 1E5mPWN9 falhou por falta do derive no piloto, JGAruTp3 passou os dois contratos. 9EdJqVYG detectou ID repetido, corrigido para ZIP6. NgnoHLMM passou sete pilotos. 1eYbq11e passou 19 nativos, com admitted_signing_records ignorado. PnTRl0Bz e N7R2Gv9J precederam Mqaa02Hx com sete testes do inventário aprovados. PiWTQpg1 conserva as 16 divergências anteriores. Migração U1HMjrca e consumidores peyNWsW3 passaram. PATDmyLk acusa formatação nos módulos preexistentes. Sem bateria integrada.

## Decisões em aberto e permanências

### Conversão no Binder

Subsystems e Shared conferiram com os pares a grafia hexadecimal minúscula da captura de referência. request e reply passam a digest_hex de Shared e a função local hex saiu. O formato não é uma política do Core. A seleção de mensagens, o limite de captura e o tratamento das escritas permanecem no Binder. Reverter importação e consumidores juntos se o formato divergir. O caso legado conserva a chamada original por alias exclusivo do teste.

2PlnTZsj revelou a ausência da fachada do Core nos pilotos. 8S9LbKlM falhou antes da importação. NrMK9QLE passou nove pilotos. KTAYPzLo passou 11 incluindo R241-DIST1 e catálogo. Gfa89QdQ usou argumento inválido de Cargo, corrigido em OjEiwgEW. 6JDt4j04 detectou a asserção alterada. Após restauração Lt0nMO7u passou três testes nativos e wyXCx8pK conservou as 16 divergências anteriores. uRVsEbLM e hvxc00J3 passaram migração e consumidores. O relatório uJdoFyRv recusou mudança de árvore durante a coleta. A repetição Pia8me9d, com alterações locais, registrou 537 decisões e quatro novos métodos de Shared separados. A correção da distinção entre pendência, ausência e homônimo tem vermelho 7J6Q7U52 e 36 testes verdes em TGN2nCHL.

### Marcador de GraphicBuffer

GB01 é parte do protocolo gráfico Android. Subsystems, Interfaces, Shared e coordenação concordaram em colocar GRAPHIC_BUFFER_MAGIC em android/graphics_allocator. A exportação em linux/ashmem::drawing já depende do alocador e a leitura em android/display/scene_wire/drawing::buffer_data usa o mesmo contrato. Saíram os dois literais produtivos. Permanece o literal independente na fixture. O Core não define o formato, Shared não conhece GraphicBuffer e a interpretação não depende da API do host. Continuam independentes as verificações de layout, identidade e permissão de exportação. Reversão conjunta nos dois consumidores e no proprietário.

R241-GB01. HTUEIjJp falhou antes da declaração. 0aaSMiCK, wsXmGArB e skKnnOb8 passaram, o último com três pilotos incluindo alteração do marcador e verificação do catálogo. N3prhBwU passou 13 testes nativos com o controle de recusa de encaminhamento gravável. Migração 6DEY8L6l e consumidores S1lLPn69 passaram. r6xZkNmk retém as mesmas 16 divergências históricas. Sem hipótese de aceleração, alteração de QGK ou instrumentação do runtime.

### Outras fronteiras

- built_for_4k em Android adapta uma entrada e delega a execution/elf. Preservar os dois papéis sem segundo verificador.
- timed_result em Platforms observa o host. A composição de telemetria permanece no Core. Verificar cobertura por regime antes de mudar.
- shared/testing.rs possui proteção nominal no inventário. Manter o código e registrar impedimento relativo a isolated e isolated_output enquanto a política de testes e a responsabilidade de process forem reconciliadas.
- A fachada keystore em src/lib.rs mantém hashing privado e expõe append_hex. Manter a composição de hosted, que atende também m03 por inclusão indireta, sem ampliar a API nem acoplar o oráculo diferencial à rotina medida.
