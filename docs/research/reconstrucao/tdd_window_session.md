# AET-250 · Geometria e trabalho por relayout

[Plano antes da edição](revisao_window_session.md). Os controles locais usam trechos extraídos de relayout e os algoritmos de geometria e escala, com dublês para display, camadas, configuração e ligação. Rust 2024 em temporário privado, sem Binder real ou convidado. Um seletor por vez com `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.window_session.WindowSession.test_overlay'`, substituindo o método.

| Caso | Método | Oráculo |
| --- | --- | --- |
| WS1 | test_overlay | Sem limites de layout, recusar início externo sem formar fim inválido. Preservar extremos inclusivos e clamp com limites ativos. |
| WS2 | test_gravity | Eixos antes, depois, centro, preenchimento, margem não finita, extremos, faixa livre e atividade inteira. Recusar soma ou subtração impossível, manter clamp quando representável. |
| WS3 | test_surface | Sem exportação, nenhuma alocação ou consulta de Binder e sequência. Com exportação, identidade, título, formato e preenchimento inalterados. |
| WS4 | test_menu | Em oito janelas, uma consulta ao titular e uma classificação de popup. Manter token do menu, pai simples, ausência de layout e erros. |
| WS5 | test_dialog | Uma classificação de inércia para aplicação inerte, janela central ou painel, mesmas dimensões, posição e overlay. |

## Evidência local de 29/12/2026

macOS 27.0, Python 3.11.6, rustc 1.100.1 em temporário privado. Identificadores relativos a `~/.local/share/aether-context-tools/logs/run-20261229-`. Uma prova por comando. Falha no Red com código 1, Green e Refactor com 0 em todas as linhas.

| Caso | Red | Green | Refactor | Resultado |
| --- | --- | --- | --- | --- |
| WS1 | 011120.oU3hcwYU | 011156.Pgarlavk | 011212.yO8gh1ar | Overflow na soma da borda do overlay substituído por recusa. Ajuste dos extremos com limites ativos preservado. |
| WS2 | 011122.55cshEVm | 011157.QjC5Xij8 | 011213.RuQPWkOn | Overflow na adição do centro substituído por recusa. Centro com margem extrema e subtração à direita também recusados. |
| WS3 | 011123.iQODnOgS | 011157.SoRVGhCa | 011213.midzR99y | Sem exportar, de uma alocação e duas consultas de camada para zero e zero. |
| WS4 | 011139.pqBv6ePy | 011158.kr2UZSBN | 011214.Y3lVZNUI | Com titular na sétima posição, de 14 avaliações de popup e duas consultas de titular para uma e uma. |
| WS5 | 011123.3xCAvHnN | 011158.hBQM4Jtc | 011214.eIBeZsCo | Na janela inerte a classificação caiu de três chamadas para uma. |

Antes do Red válido de WS4, 011123.Y2twNs1m e 011132.rj5RE5FK falharam ao compilar o piloto. O primeiro dublê usava o mesmo nome de Layout do alocador e o segundo não reproduzia a lista de processos consultada no trecho de relayout. Corrigidos antes da produção, sem alterar o oráculo.

O Refactor concentrou a aplicação de gravidade anterior, posterior, central e de preenchimento em predicados derivados dos bits especificados. Os caminhos com clamp ainda aceitam início diretamente representável, inclusive um deslocamento muito grande à esquerda. Recusas em overflow deixam de depender do perfil de compilação. A medição de WS3 e WS4 cobre os trechos selecionados, sem emissão ou recepção real de Parcel. A gravação de evidência preservou os dois panics sintéticos no Red, nenhum no Green ou no Refactor. Comparação com edec7810 confirmou paridade de switching.rs, tests.rs e declaração cfg(test) da fachada.

## WS-D1 · Comparação Android pendente

Na validação diferencial autorizada, usar o perfil verificado de WindowManager da [suíte](../../../tests/differential/README.md), aplicação própria, LTR, escala 1, pai 640 por 480, área útil sem insets, janela 32 por 20. Registrar primeiro a geometria de Gravity.apply e applyDisplay e depois os quadros observáveis de relayout com os mesmos parâmetros. Exercitar centro sem deslocamento, esquerda e direita com offsets -10000 e 10000, e overlay superior esquerdo com e sem FLAG_LAYOUT_NO_LIMITS. Comparar o quadro de cliente e a posição da superfície por eixo, distinguindo clip e clamp. Repetir separadamente centro com x máximo, direita com x mínimo e overlay sem limites com x máximo. Nesses extremos, registrar o resultado Android e a recusa local intencional quando a soma não cabe, sem exigir paridade de inteiro Java. Confirmar que uma requisição seguinte válida funciona, sem nova superfície publicada pelo pedido recusado. Guardar códigos, evidência de quadro e erros. Não executar nesta fase nem contar esta leitura de AOSP como prova.
