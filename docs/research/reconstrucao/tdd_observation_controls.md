# AET-165 · R165-COST3 e COST4

Fase 3 em 8e9f9066 com [Trim](tdd_trim.md) na árvore local. [Plano de medição](revisao_custo_observacao.md) e [instrumento](../../../tests/reconstrucao/observation_controls.py). macOS 27.0 arm64, rustc 1.100.1, Rust 2024. O alvo do TDD é a sensibilidade do instrumento de contagem. Os defeitos de controle são introduzidos exclusivamente na cópia em diretório temporário. Uma falha de compilação, seleção ou configuração não conta como Red de contrato.

## Roteiro congelado antes da execução

* COST3 usa health_cost.instrument, o trecho compartilhado de HARNESS e selecao.pilot. O despacho, a inspeção, o conteúdo das notificações e o emissor de Health vêm das fontes do produto. A energia, os peers e o sink são dublês. Registrar após cada push e cada saída completada o par de tamanho e capacidade, antes da destruição do serviço. Uma variante deliberadamente omite a devolução do vetor ocioso e mantém o restante do fluxo.
* Para cada população n entre 1, 2 e 17, iniciar sem clientes, registrar n, repetir o último e remover em ordem crescente. Reativar com as mesmas inscrições e sair por mortes. A cada ciclo esperar n+1 leituras e entregas, n inscrições e retiradas, uma aquisição e uma liberação da notificação simulada, vetor com reserva constante nas retiradas parciais. Comparar os bytes entregues pelo proprietário. Nos dois ciclos observados esperar 4n+3 amostras e 4n+1 escritas incluindo a inicial. As duas duplicatas têm resposta e amostragem, sem nova linha. O direto não amostra. Detectar a reserva residual indevida ainda que o comprimento final seja zero.
* COST4 reutiliza suspend_broker.run interceptando em memória a entrega do fonte para selecao.pilot. O piloto inclui handshake, seleção de observador, despacho de suspensão do endpoint, SuspendBlockers, Delivery e append do produto. A autoridade local chama o trecho real Policy::suspend_blocker, query e exchange, com principal fixo e par adicional de UnixStream que oferece doze respostas afirmativas. Conferir cada tamanho e payload das consultas find, call e transfer, ordem e EOF. Não mede autorização externa de libsepol. Asserção IOKit simulada, relógio sequencial e journal em memória.
* Por endpoint executar adquirir A, repetir A, adquirir B, liberar A e B, desabilitar e habilitar autosuspend, repetir habilitação e fechar a escrita. Exigir oito ACKs de sucesso, quatro verificações de aquisição mesmo com a duplicata, doze consultas, duas aquisições e liberações efetivas e saldo zero. Direto sem entrega. Observado com seis deltas mais abertura e fechamento em duas gerações. A mutação publica indevidamente no segundo A. Mesmo fechamento, mesmo trabalho do dono, nove linhas. Identificar especificamente a repetição adicional na posição três e confirmar o restante da série integralmente.

O controle Red inicial de COST3 considera ocupação final. O de COST4 considera fechamento. Ambos deveriam deixar passar o desvio injetado, reprovando o respectivo piloto que exige sua detecção. A versão corrigida deve recusar a mutação pela razão exata e aceitar a série íntegra no mesmo processo. Nenhuma alteração de produto ou de testes anteriores.

## Resultado e limites

A árvore compartilhada avançou a 493f1283 durante a unidade. Na primeira tentativa de COST3, 212111.iNTkCcC4, o rustc rejeitou pub(super) na raiz do piloto com E0433. O helper call passou a ser compartilhado entre testes irmãos na fonte original. A tentativa de compilação não satisfaz o Red. A adaptação local para Red foi movida no Green para [health_cost.instrument](../../../tests/reconstrucao/health_cost.py), que remove apenas o prefixo de visibilidade ao extrair o helper para a raiz. Nenhuma asserção anterior mudou.

Prefixo local `run-20261228-`. Cada ID guarda stdout, stderr e status brutos em evidence-run. Cada invocação selecionou um único caso.

| Caso | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
|---|---|---|---|
| R165-COST3 | 212126.xXidEHRy | 212136.TGJfj2mp | 212154.X7E6QO5j |
| R165-COST4 | 212112.66AZ8r3p | 212138.calJ9n7L | 212156.MHDkINml |

COST3 falhou com None em vez de Some(4) na mutação de uma inscrição. Green busca o par com comprimento zero e capacidade positiva. O controle exige o valor retido no fim de cada ciclo. Refactor compara também os bytes do journal entre mutação e execução normal e conta crescimentos de capacidade entre mutações do vetor, incluindo a primeira inserção. Não há interceptação do alocador. Crescimento de capacidade não mede cópia física ou devolução de páginas ao sistema.

| Clientes | Amostras | Escritas | Bytes | Aumentos de capacidade por ciclo | Reserva final em u32, original e mutação |
|---|---|---|---|---|---|
| 1 | 7 | 5 | 1.219 | 1 e 1 | 0 e 4 |
| 2 | 11 | 9 | 2.183 | 1 e 1 | 0 e 4 |
| 17 | 71 | 69 | 16.733 | 4 e 4 | 0 e 32 |

A mutação não precisou aumentar a reserva no segundo ciclo. O journal permaneceu byte a byte igual. Assim, apenas a observação de transições do Gate deixaria passar a retenção. Os tamanhos usam PID e relógio sintéticos. O controle direto e a rota observada íntegra tiveram a mesma sequência de comprimentos e capacidades, os mesmos destinatários e o mesmo conteúdo entregue.

COST4 falhou com None em vez de Some(9) na publicação extra. Green compara a série completa, detecta nove observações, exige a linha adicional esperada na terceira posição e confronta a série restante com a sequência fixa. O refactor compartilha a delimitação do writer. Para cada execução houve oito respostas válidas e doze consultas verificadas. Na rota direta houve zero leituras do relógio de diagnóstico e zero bytes. Na observada íntegra, oito leituras e oito escritas, 2.219 bytes. Na mutação, nove e nove, 2.494 bytes. Os quatro avisos do rustc no piloto vêm de parâmetros de display e autenticação fora do recorte e da visibilidade do principal simulado. Não há prova de custo de disco, escalonamento, latência, leitura administrativa, identidade real ou autorização de sessão completa. COST5 e COST6 ficam no plano.

Controles da extração compartilhada após o ajuste, ambos com saída zero. COST1 em 212201.NcaJ1Nhn contou oito amostras. COST2 em 212202.vorRjsT7 detectou nove no controle negativo. Ambos conferiram sete escritas e 1.705 bytes.

## Reprodução um caso por vez

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 12 python3 -B -m unittest tests.reconstrucao.observation_controls.ObservationControls.test_health_reactivation
```

Substituir somente o último argumento para cada seletor restante.

* R165-COST4 usa `tests.reconstrucao.observation_controls.ObservationControls.test_suspend_accounting`.
* R165-COST1 usa `tests.reconstrucao.health_cost.HealthCost.test_owner_parity`.
* R165-COST2 usa `tests.reconstrucao.health_cost.HealthCost.test_extra_sample_rejected`.
