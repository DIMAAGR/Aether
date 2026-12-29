# AET-245 · Reserva da próxima captura na CLI

Plano em 6c97e75c. src/main.rs:13–46 despacha janela e modo hospedado antes da CLI. src/interfaces/cli/mod.rs:85–145 separa verbos explícitos antes de natural::translate. O ramo de profile e run já resolve a captura imediata, inclusive vocabulário natural e extensões. A reserva precisa de alvo exato e um comando literal independente. Não acrescentar tradução natural, alias, completion, fallback para laboratório ou lançamento implícito.

## Contrato e escopo

- Colocar o ramo explícito antes de profile e run. Exigir keystore e telemetry juntos porque o módulo profile depende de keystore. As configurações sem telemetria não anunciam o recurso e conservam o tratamento de verbos desconhecidos. Reutilizar verb sem novo acesso ao primeiro argumento. Manter as fatias usadas por R252-VERB1 e R245-PARSE1–2.
- Em profile/mod.rs declarar next privado e reexportar para a CLI o comando e a ajuda estática apenas com telemetry. profile/next.rs consome os argumentos emprestados. Usar exclusivamente os tipos do Core, sem misturar ProfileMode de profile/request.rs e a enumeração de aether::activity. O Core recebe o pacote intacto uma vez e decide validade do nome, identidade, ocupação, política e persistência. Não tocar em arquivos, ambiente, callbacks de abertura ou relógios na CLI.
- Formas aceitas: `aether profile-next arm <pacote>`, sufixo opcional `--deep` só nessa posição, e `aether profile-next status <pacote>` ou `aether profile-next cancel <pacote>`. Recusar pacote vazio e opção no lugar do pacote. Sem Trace. Um sucesso imprime uma linha com campo state e valor off, aggregate ou detailed conforme a resposta efetiva. A saída independe dos argumentos. Código 2 para gramática, 3 para recusa do Core, 4 para indisponibilidade Unsupported, Trace inesperado ou erro de entrega. Mensagens fixas sem eco, sem repetição após erro de saída. Uma mutação confirmada pode ter ocorrido mesmo se a saída falhar. Consultar status antes de repetir uma operação.
- O [plano de reserva](revisao_reserva_abertura.md) atribui a posse ao Core. Esta unidade não valida consumo na abertura nem implementa a interface Settings. A integração administrativa futura precisa da mesma API e das mesmas restrições, sem estado local.

## Pilotos novos propostos

| ID | Seletor da classe ProfileNextCli | Evidência |
| --- | --- | --- |
| R245-NCLI1 | test_dispatch | Verbos existentes mantêm suas rotas. A rota explícita não traduz, não abre aplicativo e só aparece na ajuda com os recursos ativos. |
| R245-NCLI2 | test_grammar | Matriz de comandos malformados, argumentos deslocados, repetidos e extensões proibidas, sem chamada ao Core nem saída de dados. |
| R245-NCLI3 | test_states | Tipos transmitidos, pacote literal e uma invocação por pedido. JSON exato e independente do comando. |
| R245-NCLI4 | test_privacy | Recusa, indisponibilidade, Trace inesperado e falha de escrita. Nenhuma saída de dados sensíveis do simulador, argumentos nem erro interno, sem repetir chamada. |

Um seletor por processo via `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.profile_next_cli.ProfileNextCli.test_dispatch`. Os demais casos substituem o nome final. Rustc direto com edição 2024, fonte de despacho real e serviço sintético. Nenhum Cargo ou teste legado.

## Evidência em 29/12/2026

macOS 27.0, Python 3.11.6, rustc 1.100.1, edição 2024. Diretório privado removido após cada piloto. Os registros têm prefixo run-20261229-. Cada Red saiu com 1 por falha da expectativa. Green e Refactor indicados saíram com zero.

| Caso | Red | Green | Refactor |
| --- | --- | --- | --- |
| NCLI1 | 025045.U2s3ohlC | 025112.o7d7rqFm | 025141.OqKHaxWi |
| NCLI2 | 025047.KCWoF3P4 | 025114.6MT8JDCO | 025142.mI0nGoMn |
| NCLI3 | 025048.8ZHHek3J | 025114.UlYHvzNW | 025142.pIVW350D |
| NCLI4 | 025049.xhubIBk6 | 025126.11VdDh4m | 025142.y7nxMXD0 |

Primeiro diagnóstico Red em 025029.0CXp7xsq, 025030.Bz13QZ7N, 025030.pFdO8PNt e 025031.avZKKyMX. O recorte inicial trazia uma variável mutável usada apenas depois do despacho. A contagem de chamadas ausente nos casos 3 e 4 provocava panic do próprio instrumento. Antes do corte retirei a variável da montagem e tornei o desacordo de contagem observável pelo código privado 89. O segundo Red confirmou ausência do comando na ajuda, queda até a tradução (90) e nenhuma invocação para as operações válidas (89).

No primeiro Green de NCLI4 (025115.CDhoO8Ws, saída 1), um descritor de stdout aberto somente para leitura não produziu erro observável pela escrita de stdout neste ambiente. O filho saiu com 0 em vez de 4. Para induzir erro de escrita reprodutível, o piloto passou a fornecer um pipe sem leitor desde antes da criação do filho. As expectativas de erro e privacidade permaneceram. O resultado 4 comprova tratamento de falha devolvida pela API de escrita. A prova não garante a detecção de descritor de saída inválido em toda situação nem confirma leitura pelo cliente.

### Decisões por chamada

1. cli/mod.rs:85,105–108,132–133. run reutiliza a mesma leitura de verb. O pedido explícito recebe apenas a cauda intacta e retorna antes da tradução. Com keystore sem telemetry, o instrumento observa chegada ao fluxo comum, sem anunciar esse comando. Os demais verbos consultam seus tratadores preexistentes. O controle cobre runner, conclusão, perfil imediato, run, open e um prefixo parecido. O dublê de tradução marca apenas a chegada à fronteira.
2. profile/mod.rs:3–4,11–12. O módulo privado depende de telemetry e é alcançável somente através da fachada compilada com keystore. A enumeração local de perfil instantâneo não entra nessa API. A comparação com a base confirma apenas inserções no despacho, na ajuda e na declaração de módulo, sem alteração de blocos legados.
3. profile/next.rs:13. O Refactor extraiu parse para casar fatia e opções de uma vez, sem indexar argumentos ou repetir a emissão de ajuda. Quinze negativas com código 2, nenhuma chamada, stdout vazio e sem eco de pacote. Nenhuma segunda interpretação por nome de aplicativo.
4. profile/next.rs:30. run chama uma vez aether::activity::profile_next, usa só o estado retornado e grava o literal com quebra de linha sob uma trava de stdout. Sete cenários positivos, inclusive resposta diferente do modo solicitado, e quatro negativos de privacidade e entrega. Os contadores pertencem ao piloto. Não há medição de tempo da operação nem de inicialização do aplicativo. A CLI não abre o aplicativo para estabelecer reserva.
5. Para reverter retirar o ramo de run, ajuda e exportação de next em conjunto. Não limpar reservas pela CLI. A integração com o dono real e a prova de consumo na abertura exigem controles próprios. Não foi feito build do produto nesta unidade.

## NCLI5 · Recibo consistente com a operação

Revisão em 6c97e75c com o corte local NCLI1–4 ainda em andamento. O contrato inicial de NCLI3 aceitava uma resposta detailed para uma solicitação agregada. Isso conflita com a validação por ação em interfaces/settings/src/cli.rs:96–110 e com os retornos da API em visual/next_profile.rs:26–53. Nova decisão antes de alterar o adaptador: preservar os seis pares coerentes e transferir o sétimo para a contraprova R245-NCLI5, método test_inconsistent. Cruzar arm comum, arm --deep, cancel e status com os quatro estados conhecidos. Os dez pares restantes, inclusive Trace, devem retornar 4 sem stdout, sem dados do pacote, sem tentar corrigir o estado e com uma chamada. A resposta inconsistente não prova recusa do pedido pelo Core. O dublê deve reproduzir a semântica Copy das duas enumerações reais.

### Resultado NCLI5 em 29/12/2026

Mesmo comando e ambiente acima, nome final test_inconsistent. Red 025918.nmo1Wub8, código 1. Houve seis confirmações falsas com JSON e código zero. As quatro combinações com Trace já eram recusadas. Green 025938.ox3lC2uk, código zero, com NCLI3 em 025939.Sy79Cn2H e NCLI4 em 025940.0wgXWrxv. A única expectativa anterior transferida foi arm agregado recebendo detailed. Os seis sucessos válidos conservam a comparação de bytes e a chamada única. Refactor 025947.w90X2sZ4, saída zero, com conferência NCLI1 a NCLI4 em 025949.gAWreGbO, 025949.f3LJ4B9M, 025947.uppyQ14J e 025948.5grCqOO1 respectivamente. Espaço livre acima de 2 GiB e memória acima de 20% nas verificações antes dos seletores. Nenhum Cargo.

Só next.rs::run mudou no produto. O match conjunto do comando e do resultado produz off para cancel ou status, aggregate para arm comum ou status e detailed para arm --deep ou status. Qualquer outra resposta bem formada do Core é incoerente e devolve 4, mensagem fixa em stderr e zero bytes em stdout. A validação em Settings continua necessária porque consome um processo externo que pode pertencer a outra versão. Não houve leitura extra de status nem nova tentativa de arm ou cancel. A mudança substitui a expectativa inicial descrita no item 4 da seção anterior.

### Leitura do contrato de --no-evidence

- Em src/interfaces/cli/mod.rs:571–652 a gramática tradicional registra discard, incluindo o plural. Com -l esse bit escolhe Terminal ou TerminalOnly, que ficam fora de Next. Sem log nem filtro, com ou sem descarte, a decisão é Off. O controle legado launch_logging_is_opt_in:701–706 inclui Off para o benchmark com descarte. Não alterar esse valor por dedução.
- natural/parser.rs:358–359 exige logs ou benchmark para a forma natural. As linhas 381–382 então emitem a opção tradicional. [Referência natural, linha 90](../../reference/natural-cli.md) sugere uma forma isolada que essa verificação recusa, como já observado em [comandos](comandos.md). [Interfaces, linha 80](../../architecture/interfaces.md) distingue a ausência de evidência na observação do processo. Essas fontes não estabelecem uma permissão de captura privada sobre uma recusa do operador.
- Em src/core/app/activity/visual.rs:878–895 profile_request seleciona Next por instalação, guarda, janela interativa e Off. O pedido tradicional sem -l perde a distinção entre opção omitida e veto explícito. Portanto pode consumir uma reserva presente e publicar relatório. O .app comum não envia o veto. Um alvo sem reserva não ganha captura por esse caminho.
- Recomendação sujeita à decisão de contrato. Transportar a indicação explícita de descarte separadamente do tipo de logging caso o veto deva impedir Next. Preservar o pedido para a próxima abertura elegível e não publicar relatório nessa tentativa. Cobrir CLI tradicional no singular e plural, natural com e sem logs, benchmark, reserva direta incompatível e o .app sem veto. O parser, seu comportamento público e o Core permanecem inalterados por NCLI5.
