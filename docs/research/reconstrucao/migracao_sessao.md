# AET-248 · Sessão e protocolo visual

## Conferência anterior ao corte

Em 1100ef62 confrontei [a tarefa](../../../tasks/248-ciclo-sessao.md), [origens](indices/migracao.tsv), [projeção](indices/arvore_proposta.txt) e [plano do Core](plano_core.md) com os nomes do índice Git e os bytes em disco. Das 29 linhas da tarefa, 12 pedem revisão local e 17 redistribuição. Das 17, 16 ainda existem iguais ao índice e diagnostics.rs já saiu. Contando destinos presentes como em tools/architecture/migration.py, três linhas têm todos, quatro têm parte e dez não têm nenhum. Assim, das 14 incompletas, 13 pertencem ao Core. Presença sozinha não demonstra migração funcional.

Caminhos relativos a src/core/app/activity, salvo indicação em contrário. As frações incluem destinos que preservam a própria origem.

| Origem | Presentes | Responsabilidade e decisão |
| --- | --- | --- |
| diagnostics.rs | 4/4 | mod, guest, receipt e retention existem. [Diagnóstico](tdd_diagnostic.md) e [retenção](tdd_retention.md) justificam manter a divisão e o descarte. |
| binder_policy.rs e ../supervisor.rs | 2/2 cada | Cada fachada e o mesmo services/supervision.rs. [Guarda](tdd_supervisao.md) e [cancelamento](tdd_cancel.md) não dispensam provar retirada real. |
| ../activity.rs | 2/7 | session/mod.rs e assets.rs presentes. Faltam mod, bootstrap, provision, session/adapter e collection. O include de activity.args na linha 20 e a extração de trechos de session por [AR1–2](tdd_activity_root.md) exigem migração conjunta. |
| app_worker.rs | 1/7 | A fachada permanece. processes/{mod,profile,initial,companions,direct,managed} mexe com identidade e inclusão relativa na linha 1419. [AW1–2](tdd_app_worker.md) cobrem a entrega ao apresentador. |
| binder_domain.rs | 0/3 | Separar mod, participants e broker depois de conferir os nove caminhos explícitos nas linhas 10–26 e 263–266, incluindo layout e session que não mudam nesta linha. |
| artd.rs, binder_grants.rs, binder_services.rs, child_sample.rs, installer.rs, managed.rs | 0/1 cada | Os seis arquivos são filhos lógicos remapeados por path. Futuro binder_domain/{artd,grants,services,child_sample,installer,managed}. Não mover isoladamente sem resolver os testes inline e o mapeamento do pai. [Drenagem](tdd_managed_drain.md) é uma prova do fluxo anterior. |
| direct_domain.rs | 0/2 | binder_domain/direct/{mod,participants} exige reconciliar angle e presenter nas linhas 12 e 14 e preservar o escopo dos pares. |
| regime.rs | 1/5 | Ficam manifesto e fachada. Faltam domínio e quickcore/{mod,binding,settings}. Adiar a divisão da composição de autoridades. |
| startup.rs | 0/2 | mod e receipt isolariam parse na linha 153. [SR](tdd_startup_reader.md) ainda extrai o leitor pelo caminho antigo. |
| visual_request.rs | 0/3 | Primeiro dispatch, depois code e mod. [VR1–2](tdd_visual_request.md) dependem do caminho do arquivo e da implementação de InstalledCode. |
| src/subsystems/linux/mod.rs | 1/3 | entry e supervision ficam com Linux. Não alterar ABI ou shutdown durante a separação do protocolo. |

## Decisão e contrato anterior ao Red

Em activity.rs:679,782 a montagem adquire VisualRequest e fornece a autorização após o envio da entrada. A aprovação de armazenamento não é o início do processo. Na origem visual_request.rs, manter Decisions e cache_decision (7–51), Hosted, VisualOutcome, VisualRequest, código verificado e acquire (423) na fachada. Levar os métodos de protocolo para visual_request/dispatch.rs com um único leitor privado de recibos de 17 bytes. Eliminar a repetição textual de leitura e validação, sem economizar observações vivas. Não mover arquivos locais, profile ou visual.rs.

* selector (438), check_dispatch (452), check_storage (462) e supervise_finish (485) são chamados pelo protocolo e pelos testes irmãos das linhas 725, 803, 904 e 1097. Escopo máximo do módulo visual_request. authorize (536) precisa chegar a activity e ao teste da linha 1188. Manter with_installed_code e o bloco desde 653 byte por byte. Só o filho usa o leitor.
* Ler 81 bytes, conferir geração, digest, interatividade e dono. Cada recibo exige geração, etapa e vínculo vivo. Hosted exige C, decisão, I, registro, seletor e, após prova e admissão, J. Sem Hosted só o seletor. O dono continua verificado após C, I e seletor. J não contém essa verificação adicional. A prova de 56 bytes é verificada antes de consumir a testemunha e de novo depois da projeção e confirmação. Preservar a ordem de envio, o timeout de quatro segundos e o erro que chega primeiro.
* Em app_worker.rs:1108 ManagedWorker::start só ocorre após nova confirmação do dono. A janela aceita A, F, D com o mesmo PID e geração, L apenas depois de A. Manter tempo ilimitado após A, prazo de 15 segundos nas respostas seguintes, shutdown em erro e join antes do retorno. Não antecipar despacho nem reusar metadados.
* O passo futuro para code.rs e mod.rs depende de ajustar apenas a origem do piloto novo visual_request.py, conferir privacidade dos campos e conferir a impressão dos blocos pelo destino de tools/architecture/inventory.py. Nesta etapa a origem permanece. Não reivindicar a linha completa.

Plano de controles com protocolo original extraído e dublês locais determinísticos. R248-VD1 confere sequência, respostas e contadores com e sem Hosted. VD2 interrompe e altera recibos, identidade e prova entre etapas, exigindo que o próximo efeito não ocorra. VD3 acompanha janela, perda, troca de PID, timeout e encerramento. Cada seletor exige também o módulo de destino e confere a fronteira estrutural. O Red estrutural deve vir depois de conferir a semântica original. Nenhum Android, arquivo de usuário ou processo convidado. Reversão conjunta da declaração e do módulo, mantendo a ordem do protocolo. A prova de concorrência com processos reais e a validação em lote continuam pendentes.

## Execução focal de 29/12/2026

[VisualDispatch](../../../tests/reconstrucao/visual_dispatch.py) compila o protocolo em diretório privado no macOS 27.0 arm64, rustc 1.100.1 edição 2024. Rodar separadamente para cada sufixo da tabela, com umask 077 restrito à invocação. Recibos locais run-20261229- mais o identificador.

```sh
(umask 077 && ~/.local/share/aether-context-tools/bin/evidence-run nice -n 15 python3 -m unittest tests.reconstrucao.visual_dispatch.VisualDispatch.test_receipt_sequence)
```

| R248 | Sufixo | Red 1 | Green 0 | Refactor 0 |
| --- | --- | --- | --- | --- |
| VD1 | test_receipt_sequence | 024903.y9oWT6h9 | 024934.AbxSqjZL | 024950.em9IxNWL |
| VD2 | test_partial_and_revocation | 024906.Dng31uWl | 024936.bLixIyyw | 024951.xjYkmRYm |
| VD3 | test_owner_finish | 024906.8wtHampe | 024936.J5XldN1K | 024951.x1j8BXYH |

Cada Red passou pelas asserções do protocolo da fachada e falhou na falta da declaração de dispatch. O Green extraiu os cinco métodos e reuniu as quatro leituras de recibo em read_dispatch privado. O piloto retirou um parâmetro sem uso e evitou despejar a fachada na mensagem da mesma asserção. O Refactor documentou o motivo da checagem por etapa e conferiu os quatro usos e o alcance das declarações. Os seis recibos de sucesso registram um caso cada. Os bytes da fachada desde o primeiro cfg(test) coincidiram com o índice. O estado físico esperado após incorporar dispatch é 1/3.

VD1 observou na execução não interativa sem Hosted e com Hosted, respectivamente, 2 e 6 observações de metadados, 2 e 5 verificações explícitas do dono, 1 e 2 leituras de raízes no dublê. São chamadas diretas instrumentadas. Os custos internos do despacho, da admissão e do sistema de arquivos real ficam fora da contagem. A redução é de quatro sítios de leitura de recibo para um. As mensagens no fio permanecem. VD2 testou os 205 prefixos incompletos antes do início, nove alterações de conteúdo e perda do vínculo em cada uma das seis observações, inclusive depois da projeção. VD3 verificou A/F/D, sete variações de identidade, etapa e perda, programação de prazos e shutdown em erro. Não mede vencimento real do relógio ou escalonamento. Nenhum legado foi executado.

O levantamento usou buscas locais direcionadas e processamento Context Mode das origens, mapa, índice e recibos. Conferi revisão e estado via daily/RTK, sem filtrar provas. A ausência da antiga origem diagnostics.rs no índice de busca foi conferida na projeção e no índice Git. Não houve sincronização paralela, alteração de configuração, nova capacidade de Settings ou mudança no contrato CLI.
