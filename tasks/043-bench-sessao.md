# AET-043 — Medir startup, memória, CPU, IPC e frames

**Marco de aceite** · [M07](../docs/roadmap/roadmap.md#provas-incrementais)

### Séries exploratórias de 21/12 · QuickCore

Releitura das saídas temporárias da sessão anterior (`ab.json`, `ab/*.txt`, `ab-notes/*.txt`). Os binários intermediários 108 e 109 precedem as alterações de diagnóstico. Nenhum resultado aqui qualifica o release final nem confere Perfect. Foram cinco aberturas por combinação com ordem alternada entre builds. As 20 saídas de Currencies e Markor registraram CLI até Metal, sem gestos registrados. Tempos em ms.

| Aplicativo | CLI → Metal 108, mediana [mín–máx] | CLI → Metal 109, mediana [mín–máx] | Serviços até spawn, mediana 108 → 109 |
| --- | --- | --- | --- |
| Currencies | 3592 [3376–3972] | 3574 [3332–3702] | 412 → 413 |
| Markor | 3763 [3483–3803] | 3685 [3511–3812] | 437 → 476 |

As faixas totais se sobrepõem. Investigar os 39 ms adicionais na fase de serviços do Markor com o mesmo APK e a mesma revisão dos componentes. O intervalo inclui preparação do ambiente até disparar o processo.

Na série separada de Notes e CalcYou, 5 das 24 saídas disponíveis registraram CLI → Metal. Houve 18 recusas de domínio nos dois builds e uma exceção do Notes no 109. Em `notes-109-0.txt` o quadro 9 já estava apresentado quando chegaram dois pares de eventos de teclado, com uma recusa de registro de observador entre eles. A pilha encadeada não foi preservada. Não atribuir a exceção ao observador ou à prioridade sem essa prova. Em duas outras execuções de Notes (`notes.out`), a pilha mostrou `SecurityException` em `queued-work-looper` ao chamar `Process.setThreadPriority`. Manter esses diagnósticos separados.

**Supervisão QuickCore · 21/12.** Em `presenter::observe`, uma desconexão no mesmo lote de eventos que uma exceção Java pode ocultar a falha já escrita. Conferir o log na retirada antes de retornar a perda de conexão. Preservar a recusa se houver apenas texto comum ou linha incompleta, sem esperar pelo processo em sessão saudável. Reproduzir com canal já fechado e log já escrito. Esse controle não atribui a queda do Notes à desconexão.

**M07 · Falha de abertura em 21/12.** Na série exploratória do Notes, o build 109 registrou apenas `InvocationTargetException` na thread principal. Essa classe pode envolver outra exceção. Antes de remover os logs temporários de uma medição QuickCore que falhou, reaproveitar em `activity/diagnostics.rs` a leitura limitada do Aether Crash. Depois da saída dos processos, `presenter.rs` poderá acrescentar a classe da causa mais interna observada na primeira pilha. Preservar o erro original e a reprovação da amostra. Controlar mensagens privadas, segunda falha, arquivo ausente e pilha incompleta. Sem retenção adicional ou leitura no caminho de sucesso. Reverter retirando esse enriquecimento do erro.

G12.2am · O tempo mínimo de dez segundos não basta para demonstrar repouso. No apresentador real emitir a confirmação do temporizador e detectar interação entregue, resize ao vivo e mudança de tela cheia, sem registrar o conteúdo da entrada. Preservar a geometria inicial de AppKit e animações do app. No supervisor, conferir a ordem até revogação e excluir sessão alterada. Controles de fechamento manual, inversão de eventos, recebimento de quadros durante espera e variação do layout inicial.

G12.2al · Na CLI e no comparador de G, preservar nanossegundos das nove fases observáveis em cada amostra, conferir soma contra CLI → Metal e agregar cada coluna. Controlar truncamento, sinal, excesso e inclusão acidental de teardown. Sem alterar o supervisor ou repetir lançamentos na etapa C.

**G12.2ak.** O ? na conferência dos logs gerenciados podia sair antes de Scratch::finish. Separar o resultado da validação da política de retenção e continuar recusando a amostra com erro. Manter os fluxos obrigatórios da Activity e do apresentador, e do servidor quando presente. O filtro de erro deve preservar exceções não capturadas, sem converter avisos em falha nem expor dados além do solicitado. Controles locais e matriz futura de D com e sem evidência.

**G12.2aj.** No laboratório, uma entrada real com --bench -l por caso, SystemServer → Hybrid → QuickCore, repetir a ordem sem sobreposição. Sessões completas pelo executor comum, mesma identificação de build, pressão inicial e energia final. Exigir 60 s de ociosidade por sessão. Guardar tempos brutos, memória e contagens em unidades inteiras. Relatar mínimo, média, mediana, p95, p99, máximo e desvio padrão da população. Controles sintéticos para mudança de regime, metadados incompletos, ordenação, truncamento, páginas indisponíveis e falha fatal. A comparação do app em G depende de D–F. Não misturar amostras com e sem coleta de evidência ou inferir equivalência com b55 por duração total.

**G12.2ai.** Reutilizar cada amostra da árvore e a leitura de repouso para calcular os máximos simultâneos de processos e de threads, que podem ocorrer em momentos diferentes. Manter as contagens no pico físico e em repouso. Comparar threads por processo nesses dois instantes. Rejeitar séries truncadas e máximos impossíveis, preservar as linhas de memória e duração. Controle unitário com três instantes distintos e desaparecimento de processo. Sem ativar o rastreio de ofertas Binder.

**Extensão aprovada em 20/12, AET-169 G12.2ah.** Preservar CLI → primeiro Metal. Adiar a retirada automática por 10 s para observar o repouso. Medir a árvore da CLI de cada execução com libproc, identidade por PID e instante de criação, pico amostrado simultâneo e detalhamento por processo. Distinguir footprint de RSS e estimar separadamente os objetos residentes compartilhados por membros da sessão. Sem caminhos de memória ou argumentos. Recusar perda do app, recorte truncado e tempo prematuro. Conferir alias, identidades, repetição e agregação, além dos três regimes, com e sem evidências, em D.

**[Build 68](evidencias/043/cli.md), implementação.** run --no-evidence e alias plural nos três regimes. Manter verificações, filtros de terminal e tempos de cada repetição. Descartar a área privada no encerramento, inclusive em falha, sem tocar nas sessões anteriores. Testar sintaxe, saída e retenção em separado. Em D comparar recibos e estado de saída.

**Instrumentação G12 da AET-169, etapa C.** [Build 67](evidencias/043/cli.md) implementa run --bench [--repeat N] nos três regimes. A CLI mede cada entrada até apresentação do produtor pelo Metal, solicitava fechamento normal após recibo e separava retirada. A extensão G12.2ah adiciona a espera de repouso. Preservar admissão, ciclo de vida e isolamento. Registrar fases observáveis, build e estado do Mac. Recusar amostras sem recibo ou com falha e testar parsing, ordem, percentis e ausência de dados. Validar em lote com APK instalado e temporário, falha, repetição e controle sem coleta. Reversão pela retirada das opções.

[Saída do Pós-M06](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06) · Separar [efeito dos gestos](137-gestos.md) e [pacing e repouso](143-quadros.md) do tempo de inicialização.

[Frente pós-M06](evidencias/043/README.md) · Preservar a diferença entre primeiro recibo Metal, evidência de conteúdo legível e abertura completa pela CLI.

**Dependências** — M06 gráfico validado e controles M05 da AET-031. A medição headless existente permanece disponível.

**[Consolidação pós-M06](../docs/research/consolidacao-pos-m06.md)** — A fila do compositor antecede o conteúdo utilizável. Separar tempos inclusivos, espera e primeira utilização por consumidor. Comparar coleta nativa e instrumentação existente com o controle sem coleta.

**Aceite e reversão** — Entregar rastros correlacionados por PID, geração e operação, custo residual e percentis por estado. Rejeitar séries com frames sem correlação, segredos ou trabalho oculto. Desligar a coleta e repetir o controle. [Dois rastros exploratórios](evidencias/043-hello-start.tsv). Aplicar os controles comuns de segurança, lote e evidência do plano.

[Sessão protegida](evidencias/030-sessao-protegida.md) · [Baseline da campanha 1](evidencias/130-lab/m05-guarded.tsv) com dez processos novos no volume inicializado sem HOME. Repetir antes da entrada no M06 se mudar a composição. Usar também aplicações com interface na segunda campanha.

**[Abertura direta](evidencias/130-lab/README.md#perfil-direto)** · Separar volume provisionado sem HOME dos volumes com HOME. Medir comando até Application, custos de retirada e mediana de sessões válidas por revisão. A espera remota de 5 s só se sobrepõe parcialmente ao caminho crítico.

**[Segundo ciclo da AET-130](evidencias/130-lab/README.md)** · O laboratório separa boot observado, instalação, processo novo, PID reaproveitado e retirada de prontidão. Completar a cobertura de recursos no AVD, consumo após o último consumidor e abertura com capacidades já concedidas no Aether. Para APK instalado perseguir menos de 5 s, 2 s, 1 s e 500 ms a frio e 100 ms a quente, sem interromper a busca de trabalho dispensável.

**Prioridade vigente pelo [ADR 069](../docs/decisions/decisoes.md#adr-069--fechamento-funcional-e-segunda-campanha).** Preservar a baseline e corrigir regressões agora. Executar a segunda campanha da [AET-130](130-consolidacao-qgk.md) após M06 e antes de M07.


**Estado** — Concluída em 23/12/2026, com a M00 e a [matriz de encerramento](149-confinamento-hospedado.md#matriz-de-encerramento-do-m07--23122026).

Na consolidação, usar os [controles de HOME e WindowManager](../docs/research/home-window-manager.md) validados pela AET-119 como referência. Medir separadamente tempo em WMS, espera pelo backend, foco e boot. Registrar fronteiras de amostragem e evitar comparar diretamente PSS Android e footprint macOS.

**[Campanha hospedada de 15 dez.](evidencias/119-ab.md)** Preservar os estratos de coleta, os tempos inclusivos e exclusivos e a distinção entre processos frios e perfil persistente. Completar a correlação de threads ART e Darwin, escalonamento, I/O e alocações.

## Sequência de trabalho

Antes do M06, a AET-030 e a AET-031 entregam [capturas exploratórias](evidencias/030-qgk.md). A linha de base completa abre o intervalo entre M06 e M07 e precede AET-125.

- [x] Isolar provisionamento inicial, abertura a frio em volume existente e reabertura com ambiente ativo. Declarar quais caches, processos e artefatos persistiram e separar custo da instrumentação.
- [x] Correlacionar pedido, resolução, autorização, spawn, Application, resume, primeiro frame verificável, destroy e saída do último consumidor com relógio monotônico. Marcar tarefas paralelas e caminho crítico sem somar intervalos sobrepostos.
- [x] Medir latência, CPU, memória física atribuível, wakeups e I/O por etapa e por processo, inclusive após a saída. Registrar indisponibilidade de contador, tamanho da amostra e condições do host. Os 15 s históricos não são meta de aceitação.

## Entrega

Criar a linha de base da sessão, da primeira janela e do serviço mínimo.

## Critérios de conclusão

- [x] Registrar startup frio, memória atribuível, CPU ociosa, latência IPC e frame time com cenário reproduzível.
- [x] Publicar mediana, p95 e falhas quando aplicável e distinguir as métricas de memória de cada host.

[Referência de escopo](../docs/engineering/validacao.md)

### Counter instalado · instrumentos da AET-133

[Quadro navegável](../docs/research/counter_execution_audit.html) · [sessão pública](evidencias/043/133/public-9bf3ece27d.jsonl) · [experimento de janela](evidencias/043/133/window.jsonl) · [efeito da coleta](evidencias/043/133/logs.json).

- [x] Separar origem pública, session.prepare, criação dos processos, despacho e Metal. Em 9bf3ece27d, 163,450 ms até preparação, mais 7.059,191 ms até spawn e 1.544,208 ms até Metal. As três parcelas cobrem 8.766,849 ms. O trecho final inclui trabalho concorrente do apresentador.
- [x] Reproduzir os [293 intervalos positivos](evidencias/043/133/spans.json) e isolar um término sem início no controle 08fe22a14a. O residual da thread inclui bloqueio e filhos sem marcação.
- [x] Comparar diagnósticos em ordem desligado, completo, completo, desligado. Release keystore, mesmo Counter e hold 3, /usr/bin/time -lp, tempos totais 12,66 / 12,25 / 13,56 / 15,26 s. Duas amostras por modo incluem encerramento. Não demonstram ganho nem custo causal. A variante sem log conserva a ausência de relógios adicionais.
- [x] Usar o mesmo gesto de AET-133 para separar fila de autorização, trabalho do InputManager e execução do callback. Nenhum contador de despachos distintos é throughput. Comparar a carga de coleta e as esperas por thread antes de mudar o transporte.
- [x] Validar reabertura, pressão de memória e longo repouso. Manter regressões de propriedade e a comparação com o Android. Um processo novo sobre instalação persistente não caracteriza cache de disco frio.

### Counter em QuickCore · 22/12/2026

[quickcore_open.py](evidencias/043/quickcore_open.py), lote `quickcore-open-20261222-123427`, evidência `run-20261222-123427.3dFl95ie`. Build 116 da branch com `counter-audit`, Mac de 8 GB, sem compilação em curso. A pressão de memória inicial era `Warning` em todas as aberturas. Sem falha nas 8 aberturas medidas.

| Medida | Primeira abertura, volume novo (3) | Reabertura, mesmo volume (5) |
|---|---|---|
| CLI até Metal, mediana | 2.383 ms (1.999 a 2.469) | 2.220 ms (2.144 a 3.285) |
| Processo e ART até attach, mediana | 1.260 ms (973 a 1.264) | 1.014 ms (949 a 1.805) |
| Vínculo até finishAttach, mediana | 371 ms (368 a 379) | 365 ms (363 a 520) |
| Encerramento, mediana | 115 ms (102 a 123) | 117 ms (90 a 192) |
| Pico físico, mediana | 219 MiB (219 a 246) | 220 MiB (214 a 225) |
| Repouso de 10 s, mediana | 146 MiB (142 a 155) | 145 MiB (143 a 149) |

Em repouso por 20,1 s, os 7 processos somaram 0,15% de um núcleo, todo na janela. Os valores são do Counter próprio e o físico é o footprint do macOS, não comparável ao PSS Android.

**Repetição com o Mac parado, build 119.** Lote `20261222-172129-quickcore-open`, run-20261222-172129.yaJaRSMK, sem falha nas 8 aberturas. Mac no carregador, com cerca de 20% de bateria.

| Medida | Primeira abertura (3) | Reabertura (5) |
|---|---|---|
| CLI até Metal, mediana | 2.396 ms (2.181 a 2.417) | 2.332 ms (2.266 a 2.523) |
| Processo e ART até attach, mediana | 1.187 ms (989 a 1.202) | 1.048 ms (1.029 a 1.104) |
| Vínculo até finishAttach, mediana | 365 ms (363 a 367) | 370 ms (365 a 382) |
| Encerramento, mediana | 98 ms (87 a 110) | 96 ms (80 a 107) |
| Pico físico, mediana | 220 MiB (214 a 221) | 224 MiB (210 a 226) |
| Repouso de 10 s, mediana | 142 MiB (142 a 143) | 146 MiB (142 a 148) |

Em repouso por 20,1 s, os 7 processos somaram 0,05% de um núcleo. As faixas se sobrepõem às da série anterior: não há ganho nem perda demonstrados entre os builds 116 e 119. O maior trecho continua sendo o processo e o ART até o attach, cerca de 45% da reabertura.

- **Limites.** Com cinco amostras o p95 é o máximo. As faixas dos dois grupos se sobrepõem, então não há diferença demonstrada entre volume novo e reabertura. Os caches do framework e do macOS já estavam prontos: nenhuma das duas é partida com disco frio.
- **Continua aberto.** Disco frio, reabertura com ambiente ativo, latência IPC, tempo por quadro, wakeups e I/O por processo, repouso longo e a comparação com o Android. Nenhum item acima foi fechado por esta medição.

### Conferência dos arquivos em paralelo · 22/12/2026

**Fato medido.** O worker do app confere o SHA-256 de cerca de 242 MB por abertura, um arquivo por vez. Em uma sessão, bibliotecas e classpath (167 MB) tomaram 245 ms de relógio e só 95 ms de CPU: a maior parte é espera de leitura. O `sample` sugeria 45% da CPU, mas exagera este trecho. Os tempos `artifact-io` valem mais.

**Mudança.** `Artifact::open_all` aplica a mesma prova de `open` a até quatro arquivos ao mesmo tempo e devolve os resultados na ordem pedida. A publicação continua um a um, e o primeiro arquivo ruim ainda interrompe. Usado no snapshot da sessão, nos JARs Mainline e no fecho do HWUI.

**Resultado.** Mesmo código e mesmo apresentador, com 1 e com 4 arquivos por vez, seis pares alternados (run-20261222-175848.6hJ3eIDO, [quickcore_open_ab.py](evidencias/043/quickcore_open_ab.py)):

| Medida, mediana | Um por vez | Quatro por vez | Ganho pareado |
|---|---:|---:|---:|
| CLI até Metal | 2.102 ms | 2.044 ms | 71 ms, 6 de 6 pares |
| Processo e ART até attach | 930 ms | 885 ms | 63 ms, 6 de 6 pares |
| Pico físico | 227 MiB | 223 MiB | sem diferença demonstrada |

O restante até o attach é interpretação, verificação de métodos e abertura dos DEX, sem imagem de boot. [quickcore_profile.py](evidencias/043/quickcore_profile.py) amostra esse trecho.

### Fontes sob demanda no QuickCore · plano de 22/12/2026

**Fatos medidos.** Linha do tempo do log do app, observada de fora a cada 1 ms, três aberturas do Counter:

| Trecho | Custo | Origem |
|---|---:|---|
| Conferência das 208 fontes, 85 MB, uma por vez | 127 ms | worker |
| Conferência do `framework-res.apk`, 35 MB | 44 ms | worker |
| Abertura e verificação dos DEX do classpath | 118 a 131 ms | ART |
| Inicialização estática de `Typeface` (`fonts.xml`) | 130 ms | framework interpretado |
| Montagem do mapa de fontes (`font_fallback.xml`) | 65 ms | framework interpretado |

O cálculo não é o limite. Com os 120 MB em memória, quatro leitores levam 19 ms. Lidos do disco, 139 ms. Numa série de duas aberturas, as fontes caíram de 100% para 11% residentes ainda durante a primeira, com o Mac de 8 GB sem página livre.

**Causa.** O worker confere toda fonte antes de o app existir, e `Typeface.setSystemFontMap(null)` abre todas para montar o mapa. No Android 15 r1, o `FontManagerService` monta o mapa uma vez, e cada app recebe a memória pronta em `bindApplication`. As fontes só são abertas no primeiro uso.

**Plano.**

1. Conferir fontes e `framework-res.apk` em grupo, para os perfis que ainda precisam de todas.
2. Guardar o mapa serializado pelo `FontManagerService` original sobre as mesmas 208 fontes, com SHA-256 fixado. O Core entrega esse mapa somente para leitura pelo transporte que já existe.
3. No worker visual, publicar cada fonte com o SHA-256 e o tamanho esperados e conferir na primeira abertura pelo app. Arquivo divergente não é entregue.

**Recusado.** Guardar o mapa feito por um app: um app escreveria um dado que outros leem. Reduzir a lista de fontes: mudaria o contrato. Deixar de conferir: perderia a integridade.

**Aceite.** Mesmo desenho de texto em latim, chinês, árabe e emoji com e sem o mapa. Fonte alterada recusada. Mapa alterado recusado. Escrita no mapa pelo app recusada. Ganho pareado na abertura e no volume lido. Modo SystemServer sem mudança.

**Resultado · 22/12/2026.** Entregue como planejado.

- **Mapa.** 554.962 bytes, SHA-256 `9dd7c9a0…`. Três capturas do `FontManagerService` original, em dois ambientes criados do zero, saíram idênticas. Cita 204 fontes, todas da lista fixada, e nenhum caminho de `/data`. Fica em `target/store/sha256`. Para refazer: aplicar [font-map-capture.patch](evidencias/043/font-map-capture.patch), compilar com `counter-audit`, abrir o Counter em `--regime systemserver -l` e ler a linha `font-map` de `activity-probe.stderr`.
- **Fontes.** O Counter abre 2 das 208. A primeira abertura confere tamanho, SHA-256 e versão do arquivo. Até lá, `open` responde `EIO`, também por link e por `O_PATH`.
- **Texto.** 13 escritas, emoji, 7 famílias e estilos na fixture própria [text-probe](../tests/fixtures/text-probe), pixel a pixel iguais antes e depois ([font_map_pixels.py](evidencias/043/font_map_pixels.py), run-20261222-183639.vUBK2b7Z). A primeira versão da prova digitava o texto, e o teclado simulado só aceitou o latim: foi substituída.
- **Recusas.** Testes unitários: mapa ou fonte alterados, tamanho errado, arquivo trocado depois da publicação e mapa aberto para escrita.
- **SystemServer.** Counter abre com saída 0 e sem falha. Só o SystemServer monta o mapa.
- **Suíte.** 1173 testes, 0 falhas, 18 ignorados (run-20261222-183515.G7VyVUnF).

| Medida, mediana de 6 pares | Antes | Depois | Ganho pareado |
|---|---:|---:|---:|
| CLI até Metal, série 1 | 1.891 ms | 1.798 ms | 57 ms, 4 de 6 |
| CLI até Metal, série 2 | 2.113 ms | 1.985 ms | 110 ms, 6 de 6 |
| Processo e ART até attach, série 1 | 768 ms | 682 ms | 97 ms, 5 de 6 |
| Processo e ART até attach, série 2 | 903 ms | 780 ms | 117 ms, 6 de 6 |
| Vínculo até finishAttach, série 1 | 372 ms | 309 ms | 65 ms, 6 de 6 |
| Vínculo até finishAttach, série 2 | 372 ms | 311 ms | 60 ms, 6 de 6 |

Séries run-20261222-183008.4VDoBZef e run-20261222-183757.HJsnv2Sm. Pico físico sem diferença demonstrada: melhor em 6 de 6 na primeira e em 2 de 6 na segunda.

**Ainda aberto no trecho.** Os DEX do classpath (cerca de 120 ms), a inicialização estática de `Typeface` (130 ms) e o registro do framework (cerca de 110 ms). No Android, o Zygote faz os três uma vez.

## Fechamento dos critérios · 23/12/2026

| Critério | Evidência |
| --- | --- |
| Instalação, primeira abertura e reabertura separadas | [Sessão por etapa e por processo](evidencias/043/README.md#sessão-por-etapa-e-por-processo--23122026), com o que persiste entre elas |
| Pedido até a saída do último consumidor | As nove fases de `run --bench` e as três parcelas de 9bf3ece27d acima, mais o encerramento medido na mesma tabela |
| Latência, CPU, memória, despertares e disco por etapa e processo | Mesma tabela, com os limites do contador |
| IPC e tempo de quadro | [Latency Probe](evidencias/043/README.md#chamadas-ao-sistema-quadros-e-toque), comparada com o Android de referência |
| Fila, InputManager e callback no mesmo gesto | Latency Probe mede chegada ao app, clique e desenho. A [AET-142](142-janelas.md) mede do evento do Mac até a tela |
| Reabertura, pressão e repouso | Reabertura e 63 s de repouso na tabela. As sessões de 22/12 correram com o macOS em alerta de memória. Provocar a pressão crítica fica na [AET-146](146-escala.md) |

Disco frio não foi medido: esvaziar o cache do macOS exige administrador.
