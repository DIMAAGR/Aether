# M06 · Auditoria e matriz de validação

**Concluído em 16/12/2026.** 5/5 tarefas e 25/25 critérios. [Gráficos](#aprovação-gráfica--16122026) · [Regressões](#regressões-de-encerramento) · [Resultados por caso](m06-f5779874ca.json)

A [ADR 075](../../../docs/decisions/decisoes.md) separa descoberta, implementação, execução, correção e encerramento. O M05 headless é pré-requisito. Mantemos as provas anteriores de [clique físico](../033-counter-host.md), [primeiro quadro](primeiro-quadro.md), [painel](painel.md) e [resize](resize.md). A nova coleta distingue evento AppKit sintetizado, gesto físico anterior e controle isolado. Nenhuma aprovação é herdada para código alterado.

## Dependências e cobertura

Os identificadores abaixo omitem o prefixo v6-. A definição executável está em [m06_suite.py](../../../tests/differential/m06_suite.py).

| Tarefa e contrato | Implementação e lacuna tratada | Resultado exigido e prova |
|---|---|---|
| 039 · admissão e posse | Core admission, PrivateDisplay e context_transport. Agora testa dois canais VSync reais de uma mesma autoridade | store-*, grant, policy, shared, out. Conferir APK fixado e identidade privada, recusar token de outro domínio e de geração revogada. Retirar um canal preservando o outro. Reabrir exige concessão nova |
| 036 · formato, acesso, sincronização | scene, SurfaceFlinger, presentation e frame_reader. Retirada definitiva do produtor morto, registro de PID, geração, stride e fence de aquisição CPU | native, producer, buffer, ownership, metal. Recusar sessão ou camada alheia, descriptor inválido e recibo adulterado. Reter crédito até a última referência. Distinguir NO_FENCE do término da GPU |
| 032 · apresentação | WindowAuthority e AppKit. DisplayReceipt reúne conclusão Metal e apresentação de drawable em qualquer ordem. Aquisição única por geração | hello, public, metal, out. Frame e camada autorizados, apresentação positiva, controle de descarte, repetição e erro, revogação e última liberação. Validar também a CLI pública sem o apresentador de teste |
| 033 · entrada e foco | WindowFocus e AndroidContent, PresentationArea. Guarda de janela, mudança de escala, barras e cancelamento durante resize | focus, counter, keyboard, input, panel. Alvo sem foco ou obsoleto recusado, coordenadas 1× e 2× isoladas, escala real registrada, contador Java, símbolos, seleção e painel sem roubo de foco |
| 033 · geometria e fim | LayoutProbe avança por recibo e foco. Supervisor controla finish e coleta dos filhos | layout, early, out. Arrasto até quadrado, gesto interrompido por mudança de formato, paisagem e retorno a retrato, rolagem até linha 24. Fechar antes da apresentação e confirmar pausa, parada e destruição no fim normal |
| 039 e 033 · concorrência | visual_cohort coordena dois volumes independentes. A perda de Layout agora também é injetável no laboratório | same, distinct, loss, loss-distinct. Conferir origem da entrada e buffers, contador independente, continuidade após fechamento e perda, recursos e filhos recolhidos. A prova de dois canais no mesmo ambiente não demonstra dois APKs num SystemServer comum |
| 069 · diferencial | visual_content, visual_regions, compare_regions e visual_ownership correlacionam APK, XML, PNG de referência e drawable do host | pixels-* e sessões correspondentes. Conferir conteúdo, sequência, dimensões, clipping, cor e diferenças por região. Registrar deltas RGB, exigir contraste escuro entre 65% e 135% da área de referência e desvios de limites até 12 px como detector de cortes, além dos oráculos semânticos. Ver [referência](../069-referencia.tsv) |
| 034 e 035 · aceleração condicional | Os quatro APKs usam Canvas de software. O shader Metal apresenta o buffer. Preload do framework não prova uso de GLES ou Vulkan pelo APK | Sem alegação de EGL, extensões ou WSI. Reabrir a dependência se a superfície exigir contexto acelerado. Casos condicionais permanecem em aberto |
| 119 · recorte | WMS upstream conserva integração com ATMS, AMS e display. Autoridade Rust valida janela, superfície e foco | producer, focus, panel e pares. Substituição estrutural e trabalho de 125/130 permanecem posteriores |

## Operação

Usar `aether test m06 --list` para descoberta e `aether test m06` para a bateria específica. Dashboard V2, aba Tests, acompanha o mesmo diário. Casos locais independentes podem concorrer. Sessões com foco são seriais, exceto os pares deliberados. O resultado Rust alimenta vários contratos. Comparação e métricas reutilizam os mesmos quadros e amostras. Verificar os resultados individuais em results.jsonl, logs por caso, summary.json, regions.jsonl e métricas de primeira apresentação observada, CPU, memória e wakeups. O tempo observado inclui instrumentação.

Esperar todas as independentes. Corrigir por causa e usar `aether test m06 --only v6-layout` ou múltiplos --only para produtores afetados e dependentes. Após aprovação específica repetir o conjunto integral, então `aether test local host custody` para preservar M05 e `aether test baseline` para M00. Uma dependência ausente bloqueia o veredito.

## Histórico de 16/12/2026

Mac M3, macOS 27.0, Android 15 API 35, [hashes](../../../tests/fixtures/visual-probes/signed.lock). Os IDs de lotes abaixo identificam pastas locais em target/differential. Os códigos e saídas brutas do invólucro ficam em ~/.local/share/aether-context-tools/logs.

- m05-suite-8dbb74f636, run-20261216-094947.AJzt6RQz, saída 1. 23/43 aprovados, dez falhas, dez dependentes bloqueados. Nove falhas por contabilidade incompleta. O loop Binder pode sair entre a revogação e idle. Drop agora revoga a autoridade, desconecta a prévia e drena as filas restantes sem callback remoto. CLI pública 9597a793c7a46873e126b402be5c51c5, 17 filhos coletados, oito apresentações.
- No controle loss-distinct, a thread PackageManager falhou em CharsetUtils.toModifiedUtf8Bytes ao gravar permissões. Havia packages-backup.xml no volume Layout. A checagem de cópia agora cobre intervalos anônimos do mesmo convidado divididos em segmentos contíguos. As proteções de todas as páginas, terminador e ausência de alias continuam obrigatórios. Reprodução local de fragmentação, lacuna, Binder e página protegida no teste encoded_string_copy_validates_both_guest_ranges_before_writing. O erro JNI original não distingue qual guarda falhou. Não atribuir causalidade experimental à fragmentação sem essa evidência.
- Medidas individuais do primeiro lote até observar o recibo pelo laboratório, resolução nominal de 100 ms após aparecer preview.stdout. Hello 33,080 s com build de 13,57 s, Counter 17,036 s, Input 19,197 s, teclado 18,875 s e Layout 19,020 s. Valores individuais de sessões reprovadas. Não equivalem à abertura normal nem a uma distribuição de latências.
- m05-suite-944ae8c32b, run-20261216-100246.pe4Ec9SA, saída 1. 25/30 aprovações. Mesmo volume de Layout recuperado, sem editar o armazenamento. Seis sessões individuais e perda de Layout passaram. VSync teve EOF sob carga e foi movido para o mecanismo de processo isolado, mantendo endpoints e asserções. O par igual mostrou 1 e 2 em vez de 2 e 3. O par distinto perdeu a apresentação e o controle de perda do segundo Counter extrapolou o intervalo para retomada. Agora a primeira janela anuncia a captura intermediária, a segunda é executada e coletada, o coordenador sinaliza a primeira no diretório da sessão e AppKit exige foco real antes do clique restante. O limite de 150 s é apenas de segurança. Sem reenvio de clique.
- A máscara de texto da lista confundia o indicador de gesto do Android e o polegar da barra de rolagem com caracteres. Limites horizontais direitos medidos de 681 e 1037 no início. Separar 6 dp finais na lateral e 24 dp na base exclusivamente na medida dos glifos. Preservar deltas RGB da grade completa, tolerâncias e OCR até Row 24. Reanálise dos PNGs originais por region_check, run-20261216-102229.xM9SRWKO, saída 0.

## Regressões e correções por causa

- 6bd99c49ec passou 33/43. Falhas de VSync, recibo Metal, repouso do Android e duração do observador. O emissor VSync mantém o dono até confirmação e recusa confirmação inválida. A prova local passou em 112542.ASgcUnLT. DisplayReceipt exige conclusão da GPU e apresentação do drawable. A tela do convidado permanece ativa apenas com consumidor visível. O limite de laboratório não altera o bloqueio do Mac.
- e47e116f34 e 932e3c82ed revelaram divergências de flags do WMS, foco e falha de serviço sob carga. Preservada somente a flag de tela ligada durante a apresentação. fdf33a0eca recuperou a entrada. O cursor afetava a leitura do Vision. Verificação adicional em memória com os originais preservados, repetida sem abrir Android em 113259.V73RjvES.
- e3ce46d0e7 passou 40/43, com interrupção de Layout por perda de foco. 95d28abf8c passou 7/7 na seleção. 8817e41007 passou 41/43, com uma falha e um bloqueio por indisponibilidade gráfica. Em 6694899121 os pares não completaram a entrada anterior à perda. A automação pede a janela ativa uma vez antes de retomar um clique ainda não enviado ou o resize anterior ao gesto. Mantida a recusa em segundo plano, sem repetir gesto cancelado. 27e2848c35 passou 6/7 incluindo perda de Layout. e96884334c passou 5/5 somente no ramo de perda do segundo Counter.

## Bateria 7fbc0a2d29

Mac M3, macOS 27.0, Rust e Swift locais. Execução 121217.IT2I6QSF. Os dados abaixo são amostras instrumentadas de uma execução por cenário, com os volumes e os hashes verificados. A primeira observação do apresentador inclui a preparação do laboratório. CPU e wakeups são amostras dos workers disponíveis. A memória corresponde ao maior worker observado. A abertura fria de produção e a latência de clique requerem medições próprias na AET-043.

| Caso | Primeira observação (s) | CPU (ms) | Maior worker (MiB) | Wakeups | Apresentações | Iniciados / recolhidos |
|---|---:|---:|---:|---:|---:|---:|
| hello | 12.28 | 8725.56 | 150.72 | 185 | 1 | 44 / 44 |
| counter | 12.995 | 9817.21 | 149.24 | 151 | 95 | 44 / 44 |
| input | 14.097 | 10045.27 | 154.86 | 322 | 30 | 44 / 44 |
| keyboard | 13.028 | 9896.55 | 203.93 | 376 | 33 | 44 / 44 |
| layout | 12.136 | 10145.66 | 236.88 | 259 | 67 | 44 / 44 |

A bateria 7fbc0a2d29 passou 42/43. A perda de foco ao retornar ao retrato interrompeu Layout antes da rolagem. A automação passou a sinalizar a reserva do foco numa faixa amarela do AppKit, separada do drawable e ausente no caminho público. Pode retomar uma preparação antes do primeiro evento. Não reenvia gestos cancelados. No recorte 9a45c93418, os 28 eventos chegaram, mas a leitura final parou na linha 21. Mantidos os mesmos APKs e a referência Android. Aumentado o deslocamento de cada um dos dois arrastos para 64% da altura, com verificação adicional da coordenada final. O lote seletivo 7046a4bf5e aprovou 5/5 incluindo as linhas 12 a 24, a retirada de Layout e a retomada do Counter.

O lote 1d7db73fab revelou um [prazo de attach excedido](../../132-caminho-run.md#prazo-de-attach-sob-carga--16122026) em v6-public. O veredito da tentativa permanece reprovado. O painel acompanha os diários por criação, sem mudar a ordem de execução. A seleção por falha mantém o grafo de dependências.

Em 1d7db73fab, 41/43. A segunda perda de foco de Layout ocorreu no passo 12 de um gesto já iniciado. O cancelamento foi respeitado e o caso ficou reprovado. Com foco disponível, f6fd4a67d8 executou somente os dois ramos afetados e os pré-requisitos, 6/6 em 115,93 s. A abertura pública passou em 15,96 s incluindo a espera de demonstração e a retirada. Não houve alteração dos prazos de attach nem do contrato de segurança. O controle comum desses casos vale para uma sessão gráfica do macOS disponível e sem intervenção concorrente durante a sequência automatizada.

## Aprovação gráfica · 16/12/2026

**43/43 no lote f5779874ca**, 491,54 s, saída 0. Execução 123853.CLb9tRWV. O [extrato verificável](m06-f5779874ca.json) preserva resultado e duração por caso, gerações, recibos, retirada, amostras e diferenças por região além da rotação local. Os testes Rust passaram em 341 casos. O controle interrupt_locksettings_import exige três descritores e foi ignorado pelo libtest comum. Sua validação hospedada pertence à custódia M05.

| APK ou controle | Primeiro quadro observado (s) | Recibos | Iniciados / recolhidos | CPU amostrada (ms) | Maior worker (MiB) | Wakeups amostrados |
|---|---:|---:|---:|---:|---:|---:|
| hello | 14.147 | 1 | 44 / 44 | 10810.86 | 199.72 | 22 |
| counter | 12.415 | 95 | 44 / 44 | 9976.02 | 170.63 | 23 |
| input | 15.367 | 30 | 44 / 44 | 12845.07 | 133.02 | 51 |
| keyboard | 11.762 | 37 | 44 / 44 | 10244.57 | 187.97 | 6 |
| layout | 12.617 | 65 | 44 / 44 | 10452.07 | 245.79 | 2 |

O caminho instalado pela CLI abriu Counter e confirmou apresentação real. Os quatro cenários em pares verificaram identidade, sobreposição, entrada, retirada e continuidade do primeiro consumidor. A perda provocada no segundo processo exige o código de saída 5, eventos de retirada e PID correto. Um erro 5 na abertura comum é falha. No teste de perda de Layout, a retomada aguarda pelo menos 66 s desde a primeira apresentação de Counter, incluindo a duração do segundo app.

**Limites do aceite.** O perfil usa Android Canvas por CPU, RGBX compartilhado e apresentação Metal. EGL/GLES e Vulkan continuam condicionais. A escala observada no host e os controles de geometria em 1× e 2× são provas distintas. A comparação por região mantém as diferenças de pixels, verifica limites e contraste e usa OCR para o estado da interface. A referência Android existente permanece fixada. Os gestos automatizados são eventos AppKit endereçados à janela e complementam a prova física anterior. Os pares de APKs usam ambientes independentes. O teste VSync de dois canais no mesmo display demonstra compartilhamento somente dessa capacidade. WMS upstream continua na composição e a transferência integral continua na AET-119.

## Regressões de encerramento

- M05 · 705e6f7ed7, 125357.jNLkk8OR, 32/32 em 291,22 s. Inclui IVold, negativa de reset, reativação, sandbox, custódia com interrupção, retomada e repetição simultânea do APK. [Correção e controle seletivo 8/8](../030-lote.md#recuperação-de-instalação-durante-a-validação-gráfica--16122026).
- M00 · b9f9b51759, 125849.d6bYv75e, saída 0 em tests/verify.sh. Fixtures, hashes, formatação, Clippy, contratos locais, 30 casos da receita e controles de artefatos aprovados. Execução headless no Mac, sem nova coleta no Android de referência.

Continuam fora deste aceite a carga extrema durante attach registrada na AET-132, a substituição integral do WMS, vários APKs em um único SystemServer, a otimização de latência e os testes com outros aplicativos. Nenhum resultado de admissão de terceiros é inferido desta bateria.

A baseline M00 foi repetida após a busca exata da aba Tasks, lote c6e3658b1d, execução 130115.AqvKCR8g, saída 0.
