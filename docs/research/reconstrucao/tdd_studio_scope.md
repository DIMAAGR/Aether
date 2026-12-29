# AET-241 · Origem e seleção dos registros do Studio

Plano anterior ao Red sobre f6f38697. [Revisão da página](revisao_logs_studio.md). Escopo funcional limitado à mudança de escopo na mesma página, à indicação de vazio em pausa e à seleção de tarefas. Sem mudar política de abertura ou formato de busca, cópia e exportação.

1. **R241-LOG1** · test_scope_switch. Data registra o escopo da última publicação no ponto em que pump aplica Feed::Logs. Data::release invalida base, loaded e seen na troca, incluindo outro diretório com mesmo ID. acquire deve soltar a lista derivada, a pausa, a seleção e a cauda anteriores. Reusar o estado pending da interface. Recusar publicação de turno anterior antes de aplicar o efeito. Preservar a fotografia e a seleção no refresh do mesmo escopo. Não interferir em exportação já capturada.
2. **R241-LOG2** · test_frozen_empty. A indicação de lista vazia deve consultar a mesma base que originou LogsCache, ainda que o coletor tenha publicado outra. Controlar as duas inversões de vazio e o caso vivo.
3. **R241-LOG3** · test_task_identity. Board Agents::refresh retém o par tarefa e agente. Conservar o agente estruturado em campo privado de Record com consulta emprestada. O campo owner_gate já impede literais externos. Chave de seleção distinta para esse par na UI. Preservar chave de arquivo, linha e segundo para demais registros. Testar mensagens visualmente iguais, troca de ordem, alteração de mensagem e de segundo, e tarefas diferentes do mesmo agente. Ajustar somente o contrato do dublê de R165-FILTER, preservando asserções.

Pilotos de extração de métodos reais em tests/reconstrucao/studio_scope.py. Seletores com prefixo tests.reconstrucao.studio_scope.StudioScope. Dados sintéticos em diretório temporário privado, execução por nome em série, rustc sem Cargo ou execução de provas antigas. Não inferir acessibilidade assistiva ou agendamento real do GPUI dessas extrações.

## Execuções e decisões

macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1 (20ddd0171). Os três comandos foram executados individualmente em cada etapa.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.studio_scope.StudioScope.test_scope_switch'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.studio_scope.StudioScope.test_frozen_empty'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.studio_scope.StudioScope.test_task_identity'
```

Evidências privadas com prefixo `run-20261228-`, exatamente um unittest por execução.

| Caso | Red, saída 1 | Divergência | Green, saída 0 | Refactor, saída 0 |
| --- | --- | --- | --- | --- |
| LOG1 | 214622.NOGtN2ea | Base anterior visível após trocar de caminho com mesmo ID | 214656.nmLD0t0y | 214713.iRoL6y4O |
| LOG2 | 214623.cYyPDeuT | No record yet em vez de No record matches sobre base congelada preenchida | 214659.Jv3txwgh | 214715.AXLOvfzb |
| LOG3 | 214623.lgTdA2BN | Segunda presença selecionava a primeira | 214659.aDBM3NJL | 214715.s6jzNlfI |

**Green.** collect.rs Data::release confere o escopo que gerou a publicação. Quando a origem muda, limpa o feed, seu marcador de primeira leitura e a informação de carga. Studio::acquire libera a lista filtrada e a âncora da vista antes de iniciar outra leitura. O trecho de publicação de pump rejeita a resposta de Logs de um turno anterior. O caso com o mesmo ID em diretórios diferentes inclui chegada fora de ordem e uma exportação já capturada. Nenhuma autorização de arquivo foi alterada.

pages/logs.rs Studio::logs usa a base da vista ao explicar o vazio. RecordKey discrimina arquivo e tarefa. key, selected e LogsCache::position preservam a chave física do primeiro e usam o par estruturado task/agent da última. No Admin, Record::task_agent expõe por empréstimo apenas o agente de presença. O campo privado foi acrescentado às construções em session, batch e administrative. A API de criação externa já era fechada por owner_gate. O campo adiciona um Option<Box<str>> por registro e armazena uma cópia adicional do agente apenas em presenças, até 256 publicações pela retenção de Agents. A comparação derivada de Record passa a distinguir agentes antes indistinguíveis pelo texto. A representação para exibição, número zero de tarefa, busca, máscara e emissão por Record::line permanecem intactas. Edições de stage, mensagem e horário não perdem a seleção do mesmo par. A origem pode desaparecer e retornar, continuando a representar o mesmo par por contrato da lista de presenças.

**Refactor.** pump mantém a origem já instalada nos ciclos do mesmo escopo, evitando nova cópia de caminho no ponto de publicação. Comentários registram a ligação entre troca, tela montada, suspensão e origem da mensagem vazia. O piloto LOG1 exercita o prefixo de acquire, release e o trecho de aplicação da mudança em pump, com dados inertes para os demais feeds. LOG2 extrai a expressão de vazio e LOG3 exercita a conversão de Presence e a resolução de posições reais. Não há verificação do desenho, temporização de GPUI ou de área de transferência do macOS.

O dublê de record_filter.py recebeu o novo tipo da seleção e o getter sem agente. O corpo inteiro de Filter é idêntico ao de f6f38697. Os dois focais da campanha foram repetidos com autorização específica e passaram individualmente.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.record_filter.Filter.test_filtered_indices'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.record_filter.Filter.test_paused_selection'
```

Evidências respectivas `run-20261228-214719.WE5bsIFk` e `run-20261228-214719.L2gWWLVt`, saída 0. Sem execução do legado ou Cargo. Módulos de testes finais de collect.rs e records.rs idênticos à base. Prefixos SHA-256 da edição final de logs.rs a884304fdf433b61, studio.rs 5a68d11fa0f59a6b, collect.rs 242bc9f7c9b9e933 e records.rs 90e2422257b1f955. RTK/daily em resumos, MCP local para busca por origem, processamento das fontes, diagnóstico e confronto dos registros e hashes. Sem sincronização paralela. Reversão conjunta de chave, publicação e dublê, sem migração de arquivos persistidos.
