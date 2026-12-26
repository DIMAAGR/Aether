# AET-221 — Zephyr Z12: núcleo gráfico em Rust sobre Metal

**Estado:** Em andamento · núcleo mínimo fora da tela ([evidências](evidencias/221/README.md)) · **Depende de:** [AET-209](209-zephyr-fundacao-core.md), [AET-210](210-zephyr-qgk-ciclo-vida.md), [AET-219](219-zephyr-benchmarks.md).
**Trilha:** Zephyr (`Z12`) · **Decisão:** [ADR 113](../docs/decisions/decisoes.md#adr-113--zephyr-subsistema-gráfico-dinâmico-em-migração-incremental) · **Plano:** [motor próprio](../docs/architecture/zephyr-motor-proprio.md#7-plano-reestruturado)

## Objetivo

A base que o compositor, a janela, o motor 2D, o GLES e o Vulkan vão usar: dispositivo, filas, recursos, passes, pipelines e sincronização. Roda no processo gráfico isolado, sem janela e sem app.

## Implementação

- [x] Escolher a ligação com o Metal por medida: `objc2-metal`, que custa o mesmo que Objective-C puro e que uma ponte C. Licença Zlib, Apache 2.0 ou MIT. Incluir no `THIRD_PARTY_NOTICES.md` quando entrar na build pública.
- [ ] Regras e estado em `src/subsystems/zephyr/`. Metal em `src/platforms/macos/`. Sem `Box<dyn Trait>`, trava ou alocação no caminho de cada quadro.
- [x] Comparar Metal 4 e Metal clássico no mesmo teste e fixar um caminho só: Metal 4. O macOS mínimo do projeto é o 26.
- [ ] Alinhar o alvo declarado no código ao macOS 26. Hoje a `build.rs` e o provedor ANGLE usam 14.
- [x] Capacidades lidas do dispositivo com `supportsFamily`. Nada fixo para o M3.
- [ ] Shaders próprios compilados na build e conferidos por digest. Nenhum texto de shader compilado na abertura. **Bloqueio:** o compilador `metal` não vem com as Command Line Tools deste Mac. Hoje o núcleo compila o texto ao abrir, em cerca de 2 ms, ou 232 ms na primeira vez.
- [ ] Buffers, texturas e IOSurface com dono claro e reaproveitamento por classe.
- [x] Passes com ação de carga e gravação explícitas.
- [x] Sincronização por evento Metal, sem espera na CPU por quadro. Até três quadros ao mesmo tempo. O quarto é recusado.
- [x] Orçamento, repouso e pressão pelos estados do QGK, no primeiro uso ([AET-213](213-zephyr-compositor.md)).

## Validação

- [x] Testes de imagem fora da tela: limpar, retângulo, textura, mistura e recorte, contra pixels esperados.
- [x] Mesma cena em Metal puro, ANGLE e núcleo novo. Sem custo próprio medido sobre o Metal puro.
- [x] Negativos: recurso em uso liberado, tamanho inválido, textura de outro dono, orçamento estourado.
- [ ] Negativo: dispositivo perdido ou erro da GPU no meio de um quadro.
- [ ] Memória em repouso e pico, com pressão `Normal` e `Warning`. Pico em `Normal` [medido](evidencias/221/README.md#memória): 105,1 MiB, igual ao Metal puro. A ANGLE usa 203,3 MiB na mesma cena.
- [ ] Avaliar a exposição no [Aether Settings](182-configuracoes-android.md).

## Topologia dos processos gráficos

Pedido do mantenedor em 26/12/2026. O driver reserva memória uma vez por processo que desenha, e não por fila, janela ou imagem ([medição](evidencias/213/README.md#custo-da-mistura-na-gpu)). Então o número de processos que usam a GPU decide boa parte do consumo.

Hoje, cada app com GPU tem até três deles: o provedor (ANGLE), o Core quando mistura camadas, e a janela.

| Arquitetura | Processos com GPU para N apps | O que se ganha | O que preocupa |
| --- | ---: | --- | --- |
| A. Atual, com mistura no Core | 3N | Já existe | Uma reserva a mais só para misturar, e uma falha do Metal atinge o Core |
| B. Mistura e apresentação na janela | 2N | Sem imagem intermediária e sem espera entre processos. Dispositivo, fila e pipelines são os mesmos | Exige o núcleo na janela ([AET-211](211-zephyr-apresentador-rust.md)) |
| C. Um processo gráfico do Zephyr por app | N | Destino depois da ANGLE: desenho, mistura e apresentação juntos | O processo que interpreta comandos do app também seria dono da janela |
| D. Um processo gráfico para todos os apps | 1 | Menor consumo | Isolamento, contenção e queda de um app que derruba todos |

- [x] Medir A, B e D fora do Aether, com 1, 2, 4 e 8 apps ([resultado](evidencias/213/README.md#processos-gráficos-com-1-2-4-e-8-apps)). Com 8 apps: 1.686, 1.124 e 225 MB. A variante A chegou à pressão `Critical` uma vez.
- [ ] Medir no Aether com apps reais, até o limite seguro do Mac.
- [ ] Decidir C contra B por segurança: o que um comando malicioso alcança se o interpretador e a janela estiverem no mesmo processo.
- [ ] Estudar D: dono de cada recurso por app, limite de memória e de tempo de GPU por app, erro da GPU de um app sem efeito nos outros, reinício do processo com recuperação das janelas, e nenhuma imagem alcançável por outro app. Exige ADR. Nada é implementado antes disso.
- [ ] Integrar ao QGK: um orçamento por processo e, em D, um orçamento por app dentro dele.

**Regra para não criar trabalho a desfazer.** O núcleo não conhece ANGLE, Swift nem SurfaceFlinger. Ele recebe IOSurfaces e devolve imagens. Assim ele muda de processo sem mudar de código. Nenhuma etapa nova depende da ANGLE continuar existindo.

**Primeiro uso.** A [mistura de camadas](evidencias/213/README.md#camadas-misturadas-na-gpu-02337195-feature-zephyr-core) da AET-213, com a feature `zephyr-core`. Ela roda no processo do Core, e não no processo gráfico isolado previsto no objetivo, porque o SurfaceFlinger vive ali. Uma falha do Metal nesse processo afeta a sessão. Rever ao tirar o SurfaceFlinger do Core. Custo medido: 49 MB durante a animação, devolvidos no repouso.

**Reversão.** Compilar sem a feature `zephyr-core`, que é o padrão.

## Entregue em 26/12/2026

`src/platforms/macos/metal/`, atrás da feature `zephyr-core`, desligada por padrão. Desenha retângulos de cor e textura sobre uma textura ou IOSurface, em ordem, com recorte, alfa e limite de memória. A build do Aether não muda. As regras de `subsystems/zephyr` entram com o primeiro uso, no compositor da [AET-213](213-zephyr-compositor.md).

Reproduzir: `cargo test --lib --features keystore,zephyr-core platforms::macos::metal -- --test-threads=1` e `tests/differential/host/layers_bench.sh 8 300`.
