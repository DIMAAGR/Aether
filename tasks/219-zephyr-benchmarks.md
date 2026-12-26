# AET-219 — Zephyr Z11: benchmarks contínuos antes/depois por estágio

**Estado:** Em andamento (contínua — acompanha `Z01–Z10`) · **Depende de:** [AET-208](208-zephyr-auditoria-baseline.md).  
**Trilha:** Zephyr (`Z11`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).

## Objetivo

Garantir benchmark reproduzível **antes e depois de cada alteração** de desempenho do Zephyr, sem acumular mudanças não medidas individualmente.

## Metodologia obrigatória

- [ ] Mesmo hardware (MacBook M3 8 GB), mesmo APK/versão, mesmos dados, mesmo regime QuickCore, mesmo perfil/features, mesma resolução, escala e energia (quando possível).
- [ ] Registrar pressão de memória (`kern.memorystatus_vm_pressure_level`), `loadavg`, swap e alimentação.
- [ ] Separar execução fria e quente; usar séries intercaladas `ABBA` quando houver dúvida de dispersão.
- [ ] Mínimo de `5` execuções válidas por cenário viável, com mediana, dispersão e amostras individuais (percentis de cauda apenas com amostras suficientes).
- [ ] Separar benchmarks limpos de execuções instrumentadas; registrar falhas, timeouts e descartes com justificativa.
- [ ] Nunca somar indiscriminadamente memória compartilhada ou picos individuais de momentos diferentes.

## Grupos de métricas obrigatórias

- **Startup:** `T0→T8`, tempo até 1º frame recebido, 1º frame apresentado (`startup_first_frame`: `wait_app_us`, `sf_own_us`, `wait_presenter_us`), 1ª interação funcional, init Metal/ANGLE/apresentador, compilação de shaders e criação da 1ª superfície.
- **Memória:** `phys_footprint` por processo (`aether`, `angle_display`, `aether-window`, `graphics-allocator`, `aether (app)`), pico simultâneo, repouso `10/30/60 s`, privada vs compartilhada vs comprimida, recursos Metal, texturas, buffers, alocações acumuladas/vivas, memória liberada ao fechar e incremental por app adicional.
- **Renderização:** FPS, `frame_time p50/p95/p99`, frames perdidos/redundantes, draw calls, command buffers, render passes, pipeline switches, bytes copiados/transferidos por frame, pixels efetivamente processados (damage tracking), readbacks, uploads, esperas síncronas e CPU/GPU utilization.
- **Segurança e estabilidade:** crashes, deadlocks, vazamentos, recursos órfãos, handles inválidos, falhas de sincronização, corrupção visual, isolamento entre apps, encerramento abrupto e recuperação.

## Formato padrão de entrega por estágio

| Métrica | Antes | Depois | Diferença |
| --- | ---: | ---: | ---: |
| Startup (`T0→T8`) | | | |
| Primeiro frame | | | |
| Pico de memória | | | |
| Repouso (`10/30/60 s`) | | | |
| CPU idle | | | |
| GPU idle | | | |
| Frame time p95 | | | |
| Cópias por frame | | | |
| Alocações por frame | | | |
| Processos residentes | | | |

## Bancada sem janela (26/12/2026)

Pedido do mantenedor: testes extremos pela linha de comando, para achar o que limita cada motor. O driver GLES do convidado roda no Mac contra o provedor gráfico entregue. Os mesmos quadros passam pelo Legacy (pixels no socket) e pelo Zephyr (superfícies compartilhadas). Nada abre na tela.

```sh
python3 tests/differential/host/graphics_bench.py resultado.jsonl
python3 tests/differential/host/graphics_bench.py --report resultado.jsonl
```

- [x] Ferramenta: [graphics_bench.c](../tests/differential/host/graphics_bench.c) e [graphics_bench.py](../tests/differential/host/graphics_bench.py). Confere o pixel final, o motor usado e os quadros entregues. Ordem ABBA. `--smoke` testa a ferramenta com quadros de 64×64.
- [x] Matriz completa com o Mac livre, em 26/12/2026 (`run-20261226-101440.rXkEnCil`): 324 execuções, 0 falhas, 6 amostras por caso, quase todas em `Warning`. Mede só o provedor, sem app nem janela.

| Mediana por quadro, ms | Legacy | Zephyr |
| --- | ---: | ---: |
| Limpar 1080×2400 a 60 por segundo | 9,07 | 1,69 |
| Limpar 1080×2400 sem pausa | 7,50 | 0,29 |
| Limpar 4096×4096 | 48,2 | 3,1 |
| 1.000 chamadas | 9,49 | 3,23 |
| 20.000 chamadas | 13,97 | 6,54 |
| 2.000 consultas com resposta | 17,07 | 11,87 |
| 64 camadas em 4096×4096 | 64,5 | 15,5 |
| Enviar textura de 1024×1024 | 10,67 | 6,58 |
| Enviar textura de 4096×4096 | 60,0 | 53,0 |
| Criar 1 programa | 19,6 | 12,5 |
| Criar 8 programas | 83,4 | 73,4 |

Pico de memória do provedor: 142 MB no Legacy e 177 MB no Zephyr. Em 4096×4096, 243 e 490 MB. O ganho vem de não copiar a imagem. O que sobra é criar programas, enviar texturas e esperar respostas, custos iguais nos dois.

- [ ] Causa de cada limite confirmada antes de mudar código.
- [ ] Piso de comparação: a mesma cena em Metal puro, na ANGLE e no Zephyr atual. Metal puro e ANGLE [medidos](evidencias/221/README.md) com 3 e 64 camadas. Falta o Zephyr atual. É a etapa 0 do [plano aprovado](../docs/architecture/zephyr-motor-proprio.md#7-plano-reestruturado).

**O que ela não mede.** ART, HWUI, Binder, SurfaceFlinger, a janela e o tempo até a tela. O custo de a janela ler o quadro também fica fora.

| Caso | Pergunta | Hipótese a testar |
| --- | --- | --- |
| `clear`, 4 tamanhos | Quanto custa entregar um quadro vazio | O Legacy cresce com a área, porque copia pixels. O Zephyr quase não cresce |
| `clear` com ritmo e sem | Quanto o Mac reduz a frequência da GPU num app calmo | A espera pela GPU é maior a 60 por segundo do que no máximo |
| `calls10` a `calls20000` | Quanto custa cada comando | Igual nos dois motores, no envio e na execução |
| `gets`, `errors` | Quanto custa cada pergunta | Cada uma vira ida e volta. O driver pode responder as constantes sozinho |
| `layers4` a `layers64` | Quando a GPU passa a ser o limite | Igual nos dois. Acima disso não adianta otimizar cópia |
| `upload256` a `upload4096` | Quanto custa mandar imagem para a GPU | Os dois copiam pelo socket. Memória compartilhada serviria para subir também |
| `programs1`, `programs8` | Quanto trava um efeito novo no meio da animação | Compilação na ANGLE. Assunto da `Z08` ([AET-216](216-zephyr-frontend-gles.md)) |

**Mapa da pilha.** [O que fazem GPU, driver, ANGLE, Vulkan e Metal](../docs/research/pilha-grafica.md) traz as hipóteses por etapa e o inventário das APIs.

**Fontes consultadas.** Servem para levantar hipóteses, não como medida daqui.

- O Chromium guarda no cliente as respostas de `glGet*` para evitar idas e voltas ([mudança](https://codereview.chromium.org/1067733003), [desenho](https://chromium.org/developers/design-documents/gpu-command-buffer)).
- O gfxstream, do emulador Android, usa um anel de memória para os comandos ([projeto](https://android.googlesource.com/platform/hardware/google/gfxstream)).
- A ANGLE tem evento Metal compartilhado para sincronizar superfícies ([extensão](https://chromium.googlesource.com/angle/angle/+/refs/heads/main/extensions/EGL_ANGLE_metal_shared_event_sync.txt)). A ANGLE do SDK não o oferece ([evidência](evidencias/212/README.md#espera-assíncrona-pela-gpu)).
- A Apple recomenda limpar em vez de carregar o alvo e evitar cópias, porque a memória é compartilhada ([Metal em GPUs Apple](https://developer.apple.com/videos/play/wwdc2020/10632)).
- Relatos de desenvolvedores citam o uso de dois `drawables` para reduzir a latência ([fórum](https://developer.apple.com/forums/thread/711033)). A AET-152 não viu efeito da contagem no Aether.

## Evidências já coletadas

- [x] `Z00` baseline (`0.23.24+182`, `run-20261225-172308.WuvMZsq0`, `Warning`): tabela completa em [zephyr.md](../docs/architecture/zephyr.md#5-baseline-dinâmica-z00-02324182-run-20261225-172308wuvmzsq0) e `target/profile/zephyr-z00-map.html`.
- [x] `Z01` (`0.23.25+183`, `run-20261225-175214.XuY5yW0n`): repouso sem regressão (`counter 197,4`, `math 201,2`, `uptodown 299,7 MiB`); medianas `T0→T8` comprometidas por `loadavg 15,33–15,69` e swap `6144 MiB`.
- [x] `Z02` (`0.23.27+185` `run-20261225-181345.7c7g1gzQ` + `0.23.28+186` `run-20261225-182500.1725aFGr` + `run-20261225-182629.PmQw2a9n`).
- [ ] **Baseline limpa sob pressão `Normal` e `loadavg` baixo** (pendente desde `Z00`/`Z01` para isolar ruído de sistema operacional e picos de `10–16 s`).
- [x] `Z04`: [Legacy × Zephyr em ordem ABBA](evidencias/212/README.md#medição), aberturas quentes de Calculadora e Notes. Faltam aberturas frias e p95/p99.
- [ ] Comparativo antes/depois para cada entrega na ordem do [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental).
