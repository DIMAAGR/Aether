# AET-245 · vocabulário de amostras de processos filhos

Em 6c97e75c com Next local, [recomendação](migracao_telemetria.md), novos.tsv linha 4. Recorte de contrato, separado da mudança física AET-248. binder_domain.rs declara child_sample por path. O evento da amostra vai do chamador até record, que mede o relógio, consulta o filho, distingue ausência de zero, saída e falha e escreve uma linha JSONL. A coleta depende de trace do dono e independe do perfil telemetry. Um vocabulário de dados sem I/O nem dependência de app pertence a contracts. Nenhum novo destino, filtro, campo, relógio ou permissão. O contrato não precisa de controle novo em Settings.

* artd.rs pede started depois do spawn, before_cleanup antes de consultar o estado, e kill_requested.reaped ou already_exited.reaped depois. Preservar o u32 de geração e a saída antecipada de event. Remover format! do nome, mantendo os nomes de arquivos do processo.
* binder_services.rs escolhe cinco serviços em Pending depois do ACK de PID. Active só toma o valor na operação T com settings resolvidas. A representação do slot é usada pelo teste congelado com provider. Conservar o slot e uma única tabela de classificação que também rejeita um nome inesperado na saída. A classificação repetida em T é o custo de manter essa representação. Guardar a falha da amostra até solicitar a parada uma vez. Erro de parada precede o de diagnóstico.
* installer.rs possui três eventos estáticos de amostra e managed.rs dois. Usar variantes, preservar as condições e precedências. Oito chamadas de activity/mark sem contadores em app_worker, installer, managed, activity e regime seguem separadas. O consumidor continua recebendo os mesmos bytes no mesmo canal. Nenhum efeito no ciclo do broker.
* R245-DCE1 DiagnosticEvent.test_samples extrai event e o braço T e usa record com filho e destino inertes. Verifica custo de alocações novas, relógios, consultas, geração nos extremos, fases, cinco nomes, desligado e parada mesmo na falha. R245-DCE2 DiagnosticEvent.test_closed exige recusa de tipo para texto livre com diagnóstico preciso, além de controle positivo para os cinco nomes fixos. O ensaio de escrita curta injeta WriteZero no destino. Fixtures não acessam processos supervisionados nem sessões.
* Reversão conjunta de produtores, contrato e montagens. Não reverter módulos vizinhos ou outras alterações em contracts/mod.rs. Transferência física de child_sample e contratos para mark/activity seguem pendentes.
## Execução focal

macOS 27.0, rustc 1.100.1, Python 3.11.6. Um seletor por invocação, diretório privado, sem Cargo. Reproduzir com o nome final test_samples ou test_closed no lugar de METODO.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.diagnostic_event.DiagnosticEvent.METODO
```

Recibos run-20261229, primeiro e segundo seletores respectivamente.

| Passo | DCE1 | DCE2 | Resultado |
|---|---|---|---|
| Red | 030435.T9eY7h0A | 030435.yduJlSif | exit 1 em ambos. Dezoito alocações além das dezoito linhas. O compilador aceitou texto livre. |
| Green | 030511.Q92o0ZKb | 030512.GxYQQLYd | exit 0 em ambos. Display no buffer final e aceitação restrita a ChildEvent. |
| Refactor | 030534.86es5b0e | 030536.c1N8oWCj | exit 0 em ambos após rustfmt, retirada da montagem transitória do Red e adaptação dos dublês. Dezoito linhas, zero alocações novas além dessas linhas. |

O primeiro Red usou as fases textuais então vigentes e o segundo passou uma string literal a record. A montagem final importa o contrato real e exige E0308 com os dois tipos, sem aceitar erro de outro tipo. DCE1 conferiu os prefixos do JSON incluindo evento, início e PID, oito chamadas sem coleta, oito amostras artd ativas e dez paradas, cinco com falha injetada em append. A contagem de alocações não inclui realloc, abertura, destino real nem criação do processo. O teste não mede latência, término físico, escrita em disco ou requisição por socket. Usou um substituto da parada com contador e o destino em memória. Os campos restantes continuam no mesmo record.

Mudaram artd::{start, retire, event}, installer::{unlock, send, serve}, managed::serve, binder_services::advance, child_sample::record e a declaração de módulo. Entraram ChildEvent::before_stop e Display::fmt, ArtdPhase e ChildEvent. A classificação repetida no serviço só ocorre em T com slot ocupado. A nova recusa InvalidData nesse ramo exigiria violar a invariante do produtor interno. Nenhuma entrada nova pelo protocolo. Os blocos cfg(test) das origens conferem com o índice Git.

Montagens de reconstrução. child_sample.py compartilha os dublês de contagem e conserva a etiqueta sintética probe por alias local exclusivo de CS. trace_decision.py converte o evento do dublê à linha esperada pelo oráculo de sufixo e prefixo. managed_drain.py recebe o evento tipado sem formatar. CS1–2, PLAN1–3 e MD1–2 ficam para a repetição coordenada. Não há nova semântica de compatibilidade Android. Sem boot nem execução da baseline.

Context Mode consultou origens e controles pelo índice da árvore, com processamento de grafo, trechos, diferenças, comparações dos blocos e recibos em ctx_execute. A recomendação nova e a declaração local em contracts/mod.rs foram conferidas na árvore por defasagem do índice. daily/RTK para revisão e estado local, evidência bruta para pilotos. Sincronização e auditoria consolidadas pelo coordenador. Sem estimativa de economia do MCP a partir destes seletores.
## Conferência dos consumidores

Após a ligação real, repetidos em isolamento com código de saída zero em 29/12/2026. R244-CS1 e CS2 030637.iBQnf39D e 030637.yEjgnYev. R165-PLAN1–3 030638.I0e2PYcH, 030639.eK7ysrHw, 030639.SdiQcECg. R248-MD1–2 030640.RwOi1R1p e 030640.Zk3NOIg5. A seleção fechada é refeita na saída porque o slot compartilhado com o legado só carrega nome e raiz. Nenhuma prova de boot nesta etapa.
