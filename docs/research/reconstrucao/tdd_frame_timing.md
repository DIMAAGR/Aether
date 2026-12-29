# AET-241 · Proveniência e limites da cronologia

Plano antes do Red em f6f38697, após a [revisão dos consumidores](revisao_frames.md). Preservar a assinatura de timeline::stages e os testes existentes. A duração do recibo é relativa ao recebimento. Consumidores deixam de obter a etapa sintética First frame, inclusive o painel que já usa Último marco nessa ausência. O total representa o maior fim de etapa publicada. A medição dedicada da CLI continua inalterada.

- R241-FT1 test_receipt_is_not_startup extrai o módulo e substitui só os tipos de entrada. Mesmo resultado de marcos com e sem duração, incluindo não finitos, regressão e valores negativos.
- R241-FT2 test_bounded_axis executa o cálculo da escala sem construir a grade. Limite de sete marcas com geometria finita, preservando passos usuais inclusive em séries curtas.
- R241-FT3 test_consumer_scope verifica dependências por ramo e a origem do total exportado. Apenas Graphics solicita frames em resource. Nenhuma leitura ou tempo sintético em Startup e Compare. Comparar etapas comuns e explicitar intervalo no quadro inicial.

Pilotos em tests/reconstrucao/frame_timing.py, sem compilar GPUI, usar dados privados ou executar a suíte legada. Reverter o recorte dos dois módulos em conjunto se houver dependência de consumidor externo no marco sintético.

## Execução

macOS 27 arm64, Python 3.11.6 e rustc 1.100.1. Em cada rodada foi executado um método por comando. Dados sintéticos em diretório temporário privado. O último método verifica a estrutura da página, sem sessão de interface gráfica.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.frame_timing.FrameTiming.test_receipt_is_not_startup'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.frame_timing.FrameTiming.test_bounded_axis'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.frame_timing.FrameTiming.test_consumer_scope'
```

Logs locais com prefixo `run-20261228-`. Conferidos stderr e código de saída, um caso por execução.

| Caso | Red · saída 1 | Causa | Green · saída 0 | Refactor · saída 0 |
| --- | --- | --- | --- | --- |
| FT1 | 215439.TZe9ymWs | 20 ms após recebimento criavam etapa de 100 a 120 ms | 215510.tDBFNZsz | 215534.g9yQiFWx |
| FT2 | 215443.79g1u2mQ | 210.000 ms resultavam em sete intervalos e oito marcas | 215515.CNBmJaBw | 215537.yAjRaKGI |
| FT3 | 215444.eV8fUIVC | Startup pedia frames_of | 215518.GeZy8u1M | 215538.Wlqrmpy7 |

## Decisões e limites

- Admin conserva find, chain, total e shares. stages requer início não negativo e fim finito igual ou posterior, o que também exclui início infinito e NaN. O argumento antigo continua aceito e não altera o resultado. Uma duração só poderá voltar a compor a cronologia quando houver um instante de recebimento na mesma base. Nenhum teste congelado foi editado ou executado.
- Studio::startup conserva o comparativo externo da série local-codec/startup-time-to-application identificado como fixture Activity Probe. Os contadores de series.rs:240–257 distinguem preparo até apresentação, preparo de janela e duração local. A cronologia e as exportações da sessão usam somente marcos da sessão. Há até seis intervalos da grade, com quatro se o maior passo habitual for insuficiente. Dividir por quatro evita transbordar o último produto em f64::MAX. O mínimo de 1 ms vale somente no desenho. No Refactor o teste estrutural passou a conferir o vínculo entre observed e total_ms e a chamada única no método, substituindo a verificação da expressão repetida. FT1 exercita o valor de 0,5 ms diretamente.
- Studio::compare conserva as etapas comuns, dados de trabalhadores e retenção, removendo a linha derivada do máximo de etapas. Studio::resource pede frames_of apenas em Graphics e diferencia primeiro e médio recebimento até exibição. Não houve mudança em Frames::read, no cache por sessão, nas contagens ou em frame_chart. Os riscos de privacidade, teto de bytes e atualização de gráficos seguem separados na revisão. Sem prova de renderização ou de custo medido em GPUI.
