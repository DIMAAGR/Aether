# AET-220 — Zephyr Graphics Lab: um app para testar todo o caminho gráfico

**Estado:** Em andamento · **Depende de:** [AET-219](219-zephyr-benchmarks.md).
**Trilha:** Zephyr · **Pedido do mantenedor:** 26/12/2026 · **Método:** [engenharia gráfica](../docs/engineering/metodo-grafico.md) · **Estudo:** [do pedido de desenho até a tela](../docs/research/caminho-grafico.md)

## Objetivo

Um único APK Android que roda os mesmos cenários em aparelho físico, no Android de referência e no Aether, comandado pelo terminal. Ele não substitui os testes internos. Mostra como as camadas se comportam juntas.

## O que existe na primeira versão

- **Desenho:** `canvas` (Views e HWUI), `gles` e `glesbatch` (`SurfaceView`, um desenho por chamada ou agrupados), `texture` (GLES dentro de `TextureView`). `vulkan` responde "não suportado".
- **Cenas comuns aos quatro:** `clear`, `lines`, `rects`, `circles`, `alpha`, `gradient`, `images`, `transform`, `damage` (só um quadrado pequeno se move) e `still` (desenha uma vez e reprova quadro que ninguém pediu).
- **`glesunder`:** o mesmo desenho de `gles`, com um painel translúcido por cima. Obriga o sistema a misturar duas camadas. O `PixelCopy` lê só a camada, então a mistura é conferida na tela.
- **Só no Canvas:** `text` e `clip`.
- **Erradas de propósito:** `badcolor` e `badflip`. O executor reprova a rodada se o app aceitar uma delas.
- **Identificação:** `desenho.cena.carga`, com `:quadros` no fim quando não forem 60. Carga de 1 a 100.000.
- **Conferência:** cada cena declara cores esperadas em pontos exatos. O app compara com o que o sistema guardou (`PixelCopy`). Em GLES, compara também antes da troca de quadro, o que separa erro do app de erro do sistema. Sem captura, o caso fica "não verificado" e nunca aprovado.
- **Medidas:** tempo do app, da troca e entre quadros, com p50, p95, p99 e máximo. No Canvas, também as etapas do HWUI.
- **Processo:** todos os casos no mesmo processo. `--cold` cria um contexto GLES novo por caso.
- **Limite de tempo:** 20 s por caso. O caso lento desenha menos quadros e registra `cut`.

```sh
tests/fixtures/graphics-lab/build.sh PASTA
python3 tests/differential/graphics_lab.py saida.jsonl --serial SERIAL --apk PASTA/graphics-lab.apk
python3 tests/differential/graphics_lab.py --report aparelho.jsonl aether.jsonl
```

`--suite scale` aumenta a carga de 1 até 10.000 elementos. `--cases` recebe uma lista. Sem comando, o app abre com botões por categoria.

## Critérios

- [x] APK único, build reproduzível e conferida por [sha256.lock](../tests/fixtures/graphics-lab/sha256.lock).
- [x] Comando pelo terminal, resultado em JSON, IDs estáveis e controles negativos.
- [x] Suíte curta aprovada no Android de referência, a quente e a frio.
- [x] Carga crescente, de 1 a 10.000 elementos, no Android de referência.
- [x] Rodar no Aether, nos dois motores: [62 certos e 1 não suportado](evidencias/213/README.md#camadas-misturadas-na-gpu-02337195-feature-zephyr-core). O app lê os casos de `request.txt` na própria pasta.
- [ ] Rodar no Galaxy S21 Ultra.
- [ ] Ligar cada quadro do laboratório ao mesmo quadro no Zephyr, por número de execução e de quadro.
- [ ] Vulkan, 3D, shaders pesados, partículas, sombras, rolagem e vídeo.
- [ ] Redimensionamento, densidade e orientação durante a execução.
- [ ] Estabilidade contínua e pressão de recursos, com memória e energia.
- [ ] Referências visuais completas, além dos pontos.
- [ ] Entrar na suíte diferencial e no painel do Aether.

## Resultado de 26/12/2026

Android de referência no emulador, Android 15, páginas de 16 KiB, 1080×2400, sem janela. **Os tempos não medem o Aether nem um aparelho:** o emulador traduz os gráficos e havia outros programas abertos.

| Rodada | Casos | Resultado | Evidência |
| --- | ---: | --- | --- |
| Curta, quente | 51 | 50 aprovados e 1 não suportado (Vulkan) | [dados](evidencias/220/referencia-smoke.jsonl) · `run-20261226-093408.5Bca2Nq1` |
| Curta, a frio | 51 | 50 aprovados e 1 não suportado (Vulkan) | [dados](evidencias/220/referencia-cold.jsonl) · `run-20261226-095052.oRaozUf7` |
| Carga crescente | 132 | 132 aprovados, 13 deles cortados em 20 s | [dados](evidencias/220/referencia-scale.jsonl) · `run-20261226-093530.TNWygypa` |

Nas rodadas curtas, 8 dos 50 são as cenas erradas de propósito, todas recusadas.

Três problemas do próprio laboratório apareceram antes e foram corrigidos:

- O Canvas filtrava a imagem ao ampliar, e a cor vizinha vazava 4 níveis.
- A superfície GLES era destruída antes da captura, e 20 casos ficavam sem verificação.
- Um caso de 10.000 desenhos separados levava mais de dois minutos no emulador e parecia travado. Daí o limite de 20 s.

## Primeira execução no Aether, em 26/12/2026

O laboratório agora roda no Aether pelo mesmo executor. O pacote passou a ser `org.example.graphicslab`, porque `dev.aether.` é reservado e a instalação o recusa. A regra não mudou.

```sh
python3 tests/differential/graphics_lab.py SAIDA.jsonl --aether BINARIO --home PERFIL_DE_TESTE --engine zephyr --suite smoke
```

O binário precisa de `counter-audit`. O executor recusa o perfil pessoal.

| Bateria curta, 51 casos | Legacy | Zephyr |
| --- | ---: | ---: |
| Antes da correção | 32 certos, 18 errados | 32 certos, 18 errados |
| Depois | 50 certos | 50 certos |

O caso que falta é Vulkan, não suportado nos dois.

**Causa.** Vértices que estão na memória do app eram postos sempre no mesmo buffer, no mesmo lugar. A ANGLE sobre Metal seguia com o conteúdo do primeiro desenho. Refazer o armazenamento do buffer não bastou. **Correção:** cada desenho tem seu lugar em um buffer em sequência, no provedor `angle_display.c`. O contrato novo está em `gles_stream.c`: 800 desenhos por quadro, com e sem índices, de tamanhos fixos, alternados e crescentes. Ele falha no provedor anterior.

| Alternativa | 1.000 desenhos por quadro | Resultado |
| --- | ---: | --- |
| Mesmo buffer (antes) | 0,7 ms | Desenho errado |
| `glBufferSubData` em sequência | 273 ms | Certo |
| 64 buffers em rodízio | 4,6 ms | Certo |
| **Escrita mapeada em sequência** | **0,9 ms** | **Certo** |

Medianas sem janela, em 1080×2400: 6 execuções para as linhas antes e escolhida, 3 para as outras duas. Pressão de memória não registrada nesta comparação.
