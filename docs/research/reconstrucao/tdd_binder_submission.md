# AET-249 · Submissão Binder da UAPI Linux

[Inventário, escopo e reversão](migracao_binder.md). Base 1100ef62. Corte de localização de duas funções, preservando o contrato público. A mudança esperada sob Red é o dono físico. As contraprovas funcionais devem passar inclusive no arranjo antigo e permanecer verdes sem mudar a montagem. Nenhuma alegação de correção de comportamento da UAPI.

| Caso | Seletor em tests.reconstrucao.binder_submission.BinderSubmission | Resultado exigido |
| --- | --- | --- |
| R249-SUB1 | test_boundary | Fronteira ausente em Red. Depois um único dono para as duas funções com acesso restrito ao pai, uso na fila, sem mover a leitura de memória e sem expor a implementação. |
| R249-SUB2 | test_submission | Envio de chamada e resposta com metadados, bytes, offsets, identidade e nenhuma trava de FILES durante a chamada externa. Distinguir morte do alvo de recusa e erro de leitura. Validar limites antes de tocar a carga. |
| R249-SUB3 | test_refusal | Objeto local seguido de arquivo não exportável, sem envio parcial. Conferir resposta negativa separada, status, falha de entrega, envio permitido e liberação da referência. |

A prova funcional usa o corpo real de submissão e as funções de leitura de objeto e flags de Android, tabela de arquivos e memória convidada sintéticas e Domain registrador. Não abre dispositivo Binder nem requer sessão, APK ou direitos reais do usuário. Conferir por comparação direta com a origem os dois blocos sem o qualificador de acesso. Conferir ainda a identidade do bloco write_read, dos leitores e de delivery.rs. Esse confronto é evidência da mudança, sem travar edições futuras com hash permanente no piloto.

Executar cada nome exato com `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.binder_submission.BinderSubmission.test_boundary`, substituindo apenas o último nome. Rustc avulso na edição 2024 quando o piloto o requer. Sem Cargo.

## Execução focal em 29/12/2026

macOS 27.0, rustc 1.100.1, Python 3.11.6, diretório privado por piloto rustc. Prefixo run-20261229-. SUB1 falhou por ausência de mod submission na origem, código 1. SUB2 e SUB3 permaneceram com código zero desde a referência, pois são controles de preservação. Todos os recibos seguintes terminaram com zero.

| Caso | Antes | Green | Refactor | Final após excluir reformatação alheia |
| --- | --- | --- | --- | --- |
| SUB1 | 024631.qY3GKQe1 | 024651.YX5sdrq5 | 024702.74w5yWod | 024718.NuxZgKlo |
| SUB2 | 024631.nbJao3Xi | 024651.0v8WGaUy | 024702.PGejNmKe | 024718.91RzGFHn |
| SUB3 | 024633.6PWqdwOE | 024654.qxsSH96B | 024703.2tiYw4o7 | 024719.uwR41N8Y |

Green moveu os dois corpos para o filho. Refactor documentou a posse da fila e o fim do empréstimo da tabela antes do transporte. O formatador também realinhou uma chamada antiga a publication_pages. Desfiz apenas esse ajuste e confirmei novamente os três casos. O diff do arquivo pai após descontar a remoção dos dois métodos contém unicamente a declaração e os imports. A checagem de espaços do diff do pai passou.

SUB2 observou oito chamadas no domínio de controle, sem retenção da trava da tabela no ponto de chamada. O indicador inválido em resposta, a leitura indisponível e o comprimento 262145 não chegaram ao transporte. SUB3 não observou envio para o FD recusado em chamada nem resposta. Conferiu o retorno separado de falha ao solicitante, a perda do destino e a única submissão permitida com os dois offsets. A referência sintética voltou a duas posses, da fixture e da tabela, e a uma após retirar a tabela. As mensagens de recusa são as esperadas dos controles negativos.

## Identidade e referências

Comparação byte a byte contra 1100ef62 com ctx_execute. Prefixos SHA-256 de 16 caracteres calculados da declaração fn ao fechamento do corpo. Os dois métodos movidos receberam somente o qualificador pub(super) antes de fn. Todos os outros corpos permaneceram no arquivo pai. Mantidos integralmente delivery.rs com o bloco de teste e file_entry.py.

| Objeto | Prefixo antes e depois |
| --- | --- |
| refused_reply | db87cefab9cdd731 |
| submit_parcel | 8f67d3e44033c339 |
| write_read | eb9fd2902725d489 |
| read_bytes | 5333dc6b1c41f27f |
| u64_field | ae4ff667aa572f91 |
| ioctl | 809f040ba1fbeaab |
| receive_parcel | 1b81f9a7b2646215 |
| binder/delivery.rs inteiro | 7bc529db9f357296 |
| tests/reconstrucao/file_entry.py inteiro | 58325a5447a50c40 |

Após o corte, binder.rs:13 importa as duas funções e write_read conserva as chamadas em 381 e 389. submission.rs:14 e 20 contêm as declarações. As chamadas em 17 e 159 são métodos do Domain Android. O filho usa os mesmos leitores e resolve as mesmas constantes. A inspeção estática não identificou outro consumidor dessas funções privadas. Não houve nova interface para CLI ou Settings. Não se mediu o custo da sessão nem se compilou o produto nesta unidade. A compilação de integração e os cenários O16 completos, inclusive reentrada e revogação no broker, continuam com a coordenação do lote.
