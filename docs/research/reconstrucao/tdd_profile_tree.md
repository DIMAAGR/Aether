# Árvore do perfil entre threads

[AET-244](../../../tasks/244-perfil-hierarquico.md) · 29/12/2026 · sobre `be2f97b1`, sem commit.

## Contrato

Continua um único sistema: `stages`, a ponte `core/app/profile.rs` e `core/services/telemetry`. Desligado, um ponto faz uma leitura atômica relaxada, sem relógio, trava, alocação ou formatação. O produtor nunca espera.

- `timed_result` informa se o `Result` falhou. `timed` não consegue inspecionar um tipo genérico e mantém `Returned`. No agregado, `unclassified` conta esses casos, então `errors` não é lido como total quando ele é maior que zero.
- `module` vem do arquivo do ponto de chamada. `thread` é o identificador do kernel, sem o endereço da pthread. `process` é o início do processo e zero significa desconhecido. O PID continua à parte.
- `stages::link()` captura o escopo aberto no ponto de criação da thread e `Link::run` o adota na thread nova. Não há registro global de pais. Um vínculo não usado até `finish` torna o relatório parcial.
- O tempo próprio desconta só filhos da mesma thread. No agregado a soma é feita ao fechar cada filho e a entrada sai quando o pai fecha. O total de entradas não passa do limite de eventos.
- `critical_ns` é a parte de cada evento no caminho crítico da raiz. Os trechos não se sobrepõem e somam a duração da raiz. Filhos paralelos não se acumulam.
- Com perda, descarte, expiração ou produtor sobrevivente, os valores derivados são `null`.

## Chamadores e contagens

`launch.admitted` é o único ponto convertido para `timed_result`, por ser o único nesta frente. `measure` tem dois chamadores, o pedido direto e o Next, com uma captura por abertura. `context` lê o uso do processo uma vez por captura. Os demais pontos continuam com uma chamada por emissão.

## Alternativas rejeitadas

- Trocar a assinatura de `Sink::timed` quebraria os casos congelados. Métodos com corpo padrão preservam os receptores existentes.
- Detectar `Result` por nome de tipo não informa a variante.
- Um campo novo em `Event` ou `Batch` quebraria literais congelados. O consumidor deriva os valores.
- Calcular o caminho crítico no modo agregado exigiria reter os intervalos que ele descarta. O campo só existe nos eventos.

## Provas

| Caso | Red | Green | Após refatoração |
|---|---|---|---|
| TREE1 resultado e módulo | SpXHqe3L | tZH7pp94 | tVbpVr6G |
| TREE2 vínculo entre threads | Kld3onQd | 2NLutmZN | gWRAS8Wx |
| TREE3 desligado | S9Bt4dbD | FTiiQWiv | FmBUuS6C |
| TREE4 próprio no agregado | hscaWh1b | UX1bim1h | jsx21sKk |
| TREE5 caminho crítico | 9m82ZW4o | goLxL1yN | zniJgamJ |
| TREE6 identidade e erro da abertura | xcJKgfTy | Kq7rRkQm | Ys8UG6lB |

Em TREE1, 2, 3, 5 e 6 o Red é a ausência da função ou do tipo. Em TREE4 é a falta de `exclusive_ns`. 14 casos dependentes de captura, exportação, reserva e `stages` passaram, e três de referência de traços também. `profile_gate.py` e `open_reservation.py` receberam só dublês na montagem (`current_usage` e, no segundo, `stages`). Nenhuma expectativa mudou.

## Limites

Sem evento de join, um filho concluído dentro do pai conta como dependência. Nenhum ponto de produção usa `link()` ainda, porque as threads da abertura pertencem a outras frentes. IPC e processos filhos seguem fora da árvore. CPU, espera e alocação continuam `null`. Os testes Rust internos e a compilação do projeto não foram executados aqui.

O formato segue em `v: 2`, com chaves acrescentadas. Não há leitor do JSON v2 em Admin ou Studio nesta árvore.

Reversão: retirar os métodos padrão de `Sink`, `Link` e `Handoff` e as chaves novas. Os demais pontos de `timed` não mudaram.
