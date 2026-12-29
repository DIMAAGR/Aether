# AET-249 · Foco, alarmes e mídia

Método. Testes sintéticos da classe tests.reconstrucao.audio_alarm.AudioAlarm, um processo isolado por seletor. Compilar apenas módulos necessários, Wire e Bundle locais. Substituir relógio por tempos fixos, App por registro de watch, forget e envio, primitivas não exercitadas de Intent e push_binder por sentinelas. Preservar código legado. Primeiro observar falha de cada critério no método original, depois aplicar o ajuste e refatorar. Reversão por unidade de responsabilidade, sem migração persistente.

- R249-AAM1 test_focus. Se o segundo watch falhar, esquecer apenas a aquisição nova. Cobrir dispatcher compartilhado, cliente repetido, alias e morte.
- R249-AAM2 test_handles. Dois nomes distintos não devem exigir vetor próprio em aquisição ou descarte. Preservar tentativa de ambas as liberações se a primeira falhar.
- R249-AAM3 test_replace. Uma localização na substituição do listener, sem watch novo, anexar ao final. Preservar cota de 500 e diagnóstico de falha antes da cota. Medir comparações por equivalente de PartialEq para Target.
- R249-AAM4 test_remove. Um finish por REMOVE e REMOVE_ALL, anteriores à mutação.
- R249-AAM5 test_metadata. Só alterar duração e metadados juntos após validação e sanitização.
- R249-AAM6 test_queue. GET_QUEUE deve escrever diretamente em Writer já provisionado. Evitar a serialização para controlador ausente e conferir bytes, inclusive ausência, vazio, fragmentos e envio real ao dublê.
- R249-AAM7 test_rest. Verificar objetos ignorados ou transmitidos sem criar Vec temporário. Provar manutenção de posse para objetos retidos.
- R249-AAM8 test_ended. Diagnóstico separado, leitura tardia e fila após encerramento. Sem modificar a política.

## Execução e instrumentos

macOS 27.0, rustc 1.100.1 (20ddd0171 2026-11-25), edição 2024. Exemplo de reprodução da primeira linha, mudando só o método para cada foco seguinte, sem Cargo. A fixture usa diretório temporário privado e medidor de alocações global do piloto wire_text para processo de uma thread. O contador de finish incrementa ao entrar no método real da fachada. A comparação de Target usa a mesma igualdade por variante e valor, aumentando um contador antes de cada comparação.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.audio_alarm.AudioAlarm.test_focus
```

| Caso | Red | Green | Refactor | Medição ou resultado |
|---|---|---|---|---|
| AAM1 | 234834.lBu5B91T | 235013.JqDhEpGG | 235038.xIeRU6yi | faltava forget(7,false) após falhar watch(8), agora presente. Sem perda de referência compartilhada |
| AAM2 | 234837.J3tTHFQz | 235015.imDzjrJa | 235040.Q9lUrfqQ | descarte (1,1) → (0,0), aquisição (3,1) → (2,0) |
| AAM3 | 234932.EmL2ukAj | 235016.rSbysqRs | 235041.rlwtRPah | 507 → 7 comparações, em 500 com sétimo alvo substituído. Mesmos 500 disparos e ordem observada |
| AAM4 | 234934.NGIlfIkr | 235017.pD2H1ipt | 235041.57ZpKuaP | 1,2,1,2 → 1,1,1,1 conferências em REMOVE inválido e válido, seguidos de REMOVE_ALL inválido e válido |
| AAM5 | 234945.hx4HmOSe | 235017.ldhH7d6P | 235042.EhYNriU9 | duração de 47 alterada para 100,101,102,103 em recusas consecutivas no original. Agora 47 nas quatro e 104 na atualização aceita |
| AAM6 | 234945.Ndna3uVS | 235019.AvTk83RX | 235043.q2hJq1CQ | GET_QUEUE ausente, vazio, dois itens e RESET_QUEUE sem controladores (2,0), (1,0), (1,5), (2,0) → (0,0) nos quatro |
| AAM7 | 234946.U4FqLnr3 | 235019.CRj3olzi | 235045.23PPciXL | objetos descartados (1,0) → (0,0) nas duas formas. Extras retidos permanecem (1,0) |

Evidências de 2026-12-28. Todos os Red acima saíram 1 por asserção funcional ou de custo. Green e Refactor saíram 0. Nos primeiros dois Red o compilador alertou sobre visibilidade do push_binder sintético, depois restrita a pub(crate). A montagem inicial dos quatro pilotos de mídia errou a profundidade de super::super em 234935.sfhUNbm0, 234935.19l6Jb4f, 234935.2F7xzNCZ e 234936.vk8joB4W. Corrigida com módulo pai facades, antes de mudar o produto. Esses quatro erros E0433 não são Red.

Pares representam (alocações, realocações) dentro do escopo medido. Reservas prévias na pilha de áudio, no registro de eventos e no Writer da resposta isolam os temporários. AAM2 retém duas strings de cliente e chamador. AAM3 não mede o deslocamento linear de Vec::remove. AAM6 também compara bytes de fila em duas partes e notificação dos dois controladores, sem afirmar custo zero para callbacks. AAM7 cobre recusa de objetos não permitidos, ausências com corpo, presença sem corpo e discriminante inválido. Em AAM5 a ausência de descrição, cauda, tabela de objetos e tipo de metadado recusado são casos distintos.

## Diagnóstico AAM8

234947.XEk80reM saiu 0 nos controles de encerramento, sem callback tardio e sem forget duplicado. A linha observada foi `late accepted=true queue=true pending=false`. A fila que havia sido apagada pelo encerramento foi recomposta a partir de um SEND_LIST posterior. O piloto não afirma que esse resultado seja o correto. Nenhum ajuste ao critério de aceitação da fila tardia. Ver [análise de compatibilidade e oportunidades](revisao_audio_alarm.md).

A prova cobre o dono local, sem transporte real de morte, disparo no macOS, boot, suíte Android nem baseline. Falha de watch induzida e forget ordenado no dublê não garantem liberação de recurso no broker se o próprio forget falhar. Para integração testar cliente com dispatcher indisponível e contagem de referências no domínio real. Para metadados, cliente AIDL tipado não envia a forma malformada. Comparação futura exige transação própria de laboratório com posição de reprodução conhecida, antes e depois da recusa. Não há nova opção de política para Aether Settings.
