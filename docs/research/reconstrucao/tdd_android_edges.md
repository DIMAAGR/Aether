# AET-249 · Controles de custo em Activity e Display

Partida em fce20bf4. Executar cada seletor isolado por `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.android_edges.AndroidEdges.test_chain` com nome substituído por caso. O contador de wire_text mede novas alocações e crescimento de buffers. Instrumentação de teste apenas em trechos temporários.

| ID | Método | Plano |
| --- | --- | --- |
| R249-AEX1 | test_chain | Até oito identidades sem alocar além da permissão P. Conferir ordem, salto da fonte, negação, cadeia longa, tamanho, UID, cauda e atualização. |
| R249-AEX2 | test_processes | Writer::counted em uma passagem sem vetor extra. Conferir lista vazia, processo dormente, companheiros, bytes e recusa de cauda. |
| R249-AEX3 | test_services | Confirmar projeção dos 21 serviços, ordenação por hash Java da lista original, nenhum hash no caminho da sessão, recusa de duplicatas e valores nulos. |
| R249-AEX4 | test_transaction | Nenhum temporário de nome de classe em quatro itens com buffers pré-alocados. Preservar campos repetidos de configuração, offsets e binder nulo. |
| R249-AEX5 | test_remote | Uma alocação sem crescimento para oito camadas. Comparar 644 bytes, recusa de corte inválido, alpha NaN, lista vazia e nona camada. |
| R249-AEX6 | test_bridge | Diagnóstico separado por stream privado. Observar sinal no ACK e ao terminar em fechamento, excesso e EOF. Nenhuma mudança de produto para este caso. |

## Evidências em 29/12/2026

macOS 27.0, rustc 1.100.1, edição 2024, Python 3.11.6. Prefixo de cada diretório privado de evidência `run-20261229-`. Red saiu com 1 por custo depois dos controles de comportamento. Green e Refactor saíram com 0 por seletor. Pares indicam alocações novas e realocações observadas na região medida de cada piloto. Não são tempos nem totais de uma sessão.

| Caso | Red | Green | Refactor | Observação |
| --- | --- | --- | --- | --- |
| AEX1 | 022415.xHl99Q5C | 022505.0PHqgPUK | 022522.AbeKRo9l | Oito UID de (2,1) a (1,0). Um UID de duas a uma alocação, mantida a permissão. |
| AEX2 | 022417.jSZoRUZV | 022505.BiiwG1Oj | 022524.FbjY6Sp5 | Lista de (1,0) a (0,0) com Writer já reservado. |
| AEX3 | 022418.l7IRyotA | 022505.2DV0EmgD | 022524.gpPl9et5 | 156 chamadas de java_hash a zero. Comparação contra a ordenação estável da lista anterior. |
| AEX4 | 022419.iIODiQmA | 022506.69zdeuUB | 022525.ME7mmoxP | Quatro itens de (4,4) a (0,0) com buffers reservados. |
| AEX5 | 022419.gbOU1bMg | 022506.4AI9EG7P | 022525.H9KPMkv6 | Oito camadas de (1,7) a (1,0). |

AEX1 usa o codec real com registro pré-alocado de consultas. O chamador 7, a fonte saltada, a negação de 99 e as recusas sem refresh controlam a autoridade. AEX2 compara os bytes esperados, inclusive processos ausentes e adormecidos. AEX3 controla automaticamente a ordem integral de COMMON com hash Java de UTF-16 assinado, sem depender de qualquer serviço ativo. A lista é literal, sem cfg por build. Mudanças deliberadas de composição exigirão rever o oráculo. O piloto inclui desconhecido, duplicata, Null, Handle(0) e Local(0). AEX4 usa Stop, NoResults, Destroy e Relaunch com configurações sintéticas, incluindo posição dos objetos. AEX5 inclui cor, slot de imagem sintético, geração, opacidade, recorte e limites de alpha. Nenhum piloto abre a GPU, inicia Android ou executa teste legado.

### AEX6 em separado

022419.Gwt1XOSR falhou na montagem do instrumento (E0425, importação de STORES corrigida na fixture). 022427.43GZ2AoE saiu com 1. Depois de fechar apenas a escrita do cliente, a leitura com limite de três segundos devolveu WouldBlock. A causa dessa espera segue aberta. 022441.iCxk1EDt saiu com 0 medindo EOF por descarte integral do cliente e observação de is_closed. Esse último controle não demonstra que o meio fechamento foi resolvido. CLOSE publicou duas vezes, excesso de WRITE uma vez (diagnóstico esperado de arquivo grande demais) e EOF uma vez. A primeira publicação normal precede o ACK. A publicação final cobre saídas por erro. Conservar ambas até provar o comportamento de meio fechamento, inclusive com o descritor duplicado do servidor.

Os cinco cortes são reversíveis por método conforme [revisão](revisao_android_edges.md). A comparação de bytes e chamadas não substitui a validação integrada e diferencial posterior. Não há configuração de produto nova.
