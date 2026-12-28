# Diagnóstico da AET-241

Investigação da base 977a6640 com as 18 mudanças locais de abertura. Fechamento do inventário em 9d4aa120. A evidência é leitura de código, documentação, artefatos e reprocessamento de resultados históricos. Nenhuma comparação de desempenho com uma nova implementação foi executada.

## Onde o Core faz diferença

Hoje o fluxo está concentrado em core/app. Dos 28.120 linhas Rust do Core, 27.831 estão ali. A concentração importante é de decisões. O chamador CLI escolhe o alvo, a camada visual decide como resolver a instalação, o regime volta a decidir que fatos usar e os workers recebem representações derivadas. Repetir uma decisão de posse após obter uma reserva é necessário. Ler, hashear e analisar de novo o mesmo conteúdo estável exige uma justificativa distinta. O Core precisa transportar essa diferença até o último consumidor sem aumentar a cadeia de chamadas do convidado.

O [QGK real](fluxos_core.md#releitura-das-dez-perguntas-do-qgk) está nos donos, concessões, verificações e chamadas diretas. O ciclo de Activity concentra despacho e progresso de muitas autoridades. No [mapa dos 22 fluxos](fluxos_android.md), a unidade de decisão útil é a tentativa com identidade, usuário, geração e recursos definidos. Um registro universal acrescentaria resolução aos caminhos que já têm acesso direto. SystemServer e Hybrid permanecem necessários para contratos com escrita, observadores, barreiras e validação independente. A presença de um nome registrado não basta para retirar seu produtor original.

## Autoridade por mecanismo

| Pergunta | Decisão observada e origem | Garantia a preservar e lacuna |
|---|---|---|
| Quem oferece um serviço e decide prontidão? | [Binder](binder.md), [regime](governo.md) e [ativação](ativacao_servicos.md) separam nome publicado, dono real e primeira resposta. | A composição precisa manter um único escritor por operação e revogar por geração. Não iniciar o pool inteiro pela existência de um índice. Não retirar as barreiras que permanecem alcançáveis. |
| Quem observa e cancela? | [Janela](janela.md), [serviços Android](servicos_android.md) e [controle de sessão](core.md) operam callbacks, Binder, FIFO e fontes de eventos com ordem própria. | Notificação substituível pode ser agregada. Close no FIFO cheio não deve virar confirmação de entrega. Recusar ou registrar a demanda com prazo. Preservar cancelamento de uma inscrição sem retirar as demais. |
| Quem possui o estado persistente? | [Catálogo](catalogo.md), [instalação](instalacao.md), [volume](armazenamento.md) e [autorizações](autorizacoes.md) controlam fatos diferentes. | Assinatura e conteúdo pertencem ao conjunto instalado. A escolha do usuário tem geração própria. Ausência, dano, bloqueio e dado obsoleto não podem virar o mesmo estado. |
| Como mensagens liberam recursos? | [Supervisor](worker.md), [sockets](sockets.md), [Binder](binder.md) e [encerramento](encerramento.md) têm validações de framing e efeitos distintos. | EOF ou resposta de transporte não é quiescência. Cobrir chamada reentrante, posse do FD recebido, falha de spawn, timeout, geração expirada e recebimento após revogação. |
| Quem decide limites, caminhos e configurações? | [Fronteiras](fronteiras.md), [ambiente](indices/ambiente.tsv) e [inventário de valores](duplicacoes.md#literais-e-configuração) mostram preferências, variáveis de laboratório, ABI e perfis locais. | Unificar leitura e política de fallback por configuração compartilhada. Manter bits do host, semântica convidada e tabelas de oráculos sob seus donos. A escolha de perfil não substitui política de admissão. |
| Como os erros ficam distinguíveis? | [ELF](elf.md), [CLI](comandos.md), [integração](integracao.md) e [Linux](linux.md) distinguem resultado, recusa, errno e operação fora do perfil. | Preservar causa e fase com erro local. O texto localizado não é critério de fallback. Provar código de saída, canal e inexistência de efeito em cada falha. Não expor payload. |
| Quando a reserva termina? | [Concorrência](concorrencia.md), [macOS](hospedeiro.md), [apresentação](apresentacao.md) e [encerramento](encerramento.md) identificam guardas, ramo parcial e retirada. | Separar ordenação lógica de locks do ciclo de imports. Provar leitura procfs concorrente com saída de thread, rollback de cada registro de sinal e recuperação de publicação de launcher. Nunca manter lock de autoridade ao aguardar consumidor externo. |

## O que exige prova antes de substituir

1. **Perda de dados e autoridade.** Propriedade da área de preparação, identidade do conjunto completo e continuidade da autorização sob substituição e interrupção. [Análise de distribuição](distribuicao.md) e [controle de instalação](fluxos_core.md).
2. **Progresso.** A inversão potencial entre THREADS e SPACE e o Close perdido sob saturação são hipóteses com interleavings específicos. Um timeout externo apenas detecta perda de progresso. [Análise de concorrência](concorrencia.md).
3. **Fronteiras.** Há um ciclo lógico Android ↔ Linux por APIs escritas. Há também ocorrências exclusivas de teste que uma proibição por texto confundiria com ciclos de produção. [Grafo e alcance](dependencias.md).
4. **Medição.** Atribuição de CPU perde amostras, o gráfico de boot duplica intervalos e o timing atual não demonstra integridade de pais em saturação. [Perfis](perfis.md), [relatórios](artefatos.md) e [custos](custos.md) separam as causas.
5. **Cobertura.** O último [registro integral de M00](../../engineering/baseline-m00.md#L81), em 23/12/2026 no encerramento do M07, é run-20261223-134458.KcGEk6Db. Com macOS 27.0 26A428 ARM64 e Android API 35 de 16 KiB, são 1.001 convencionais e 78 classificações esperadas, das quais 67 equivalentes, dez conhecidas e uma divergente. O caso externo com Notes foi separado. O [manifesto atual](engenharia.md#comparação-contra-android-e-riscos-do-executor) tem 79 IDs com resource_file_parts. Não inferir fechamento integral para a versão de abertura 0.23.71+229. A [AET-238](../../../tasks/238-papel-de-loja.md#L13) nessa versão não incluiu abertura da loja.

## Antes e depois

| Grandeza | Antes | Depois |
|---|---|---|
| Base inventariada, lida e analisada | 3.642, 3.642 e 3.642 | Recontar o delta de todos os arquivos ao consolidar |
| Texto e estrutura | 22 e 40 grupos adicionais no corte documentado | Recalcular nos mesmos filtros e inspecionar introduções |
| Mecanismos compartilháveis no corte | 17 grupos selecionados, 35 preservados e dez distintos | Demonstrar contrato por grupo ou motivar revisão |
| Implementações consolidadas e consumidores migrados nesta campanha | 0 e 0 | Registrar antigas removidas e consumidores comprovados |
| Propriedade e violações | 3.642 campos de proprietário preenchidos, sem prova de ausência de conflito operacional | Reconciliar cada operação com um escritor e cada exceção com ADR |
| Ciclos de grupo no recorte de imports | Um componente de dois grupos | Esperado zero, complementar com resolução por perfil |
| Código morto | Doze nomes isolados no filtro final, nenhum declarado removível | Exigir compilação, inspeção de símbolos e consumidores antes de retirar |
| Trabalho repetido | Duas seleções na rota externa condicionada. Demais contagens e limites em [custos](custos.md). | Contar chamadas, bytes e recusas por geração |
| Partida, repouso, CPU, processos, I/O, estabilidade | [Quatorze metas e históricos comparáveis](custos.md). Sem nova medição na base local. | Medir controle e candidata nas mesmas condições |
| Testes e apps | Nenhum teste nesta fase. [14 Perfect históricos](../../../README.md#app-compatibility). | Informar resultados, incidentes e denominadores após autorizações |
