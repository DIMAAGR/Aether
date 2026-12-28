# Roteiros, gestos e critérios de aprovação visual

[97 arquivos](roteiros.tsv) da árvore inicial. Leitura dos 68 roteiros e 29 coletores, controles e inventários, cruzada com [o presenter local](fixture_visual.md) e [as medições anteriores](medicoes.md). Nenhum alvo iniciado. Os nomes abaixo partem de tasks/evidencias.

## O que os roteiros realmente verificam

| AET | Arquivos .script | Passos | Esperas explícitas em ms | Capturas | match | expect |
|---|---:|---:|---:|---:|---:|---:|
| 070 | 14 | 245 | 162800 | 53 | 0 | 0 |
| 118 | 6 | 37 | 8000 | 6 | 4 | 3 |
| 169 | 7 | 133 | 38000 | 27 | 34 | 0 |
| 172 | 30 | 564 | 344350 | 76 | 0 | 0 |
| 182 | 6 | 52 | 49000 | 13 | 0 | 0 |
| 183 | 2 | 29 | 9600 | 9 | 0 | 0 |
| 185 | 3 | 124 | 106498 | 19 | 0 | 0 |

Das 1.242 linhas, 58 são comentários. Há 1.184 passos em 20 verbos, 453 wait somando 718.248 ms de tempo solicitado, 203 capturas sem repetição de nome dentro do arquivo e 12 pares de região e digest. Só 12 roteiros contêm match ou expect, inclusive dois negativos. Os demais podem ter verificadores externos. Nenhuma sequência integral duplicada, nenhum fechamento intermediário, um close final por arquivo, sempre dentro de 256 passos. Há 14 drag, sete estacionários. A soma de esperas não mede o tempo do produto.

Em tests/fixtures/graphics-buffer/app_script.swift linhas 39–166, o limite léxico de quatro dígitos impede chegar a 10000 em wait. O maior observado é 9999. Resize altera a área para validar passos seguintes. Stretch preserva a anterior. Reaplicando as restrições geométricas móveis em 1080 × 2400, sobram o negativo de cinco algarismos e calculator-input.script, que inclui um toque em y=2504. Em 1200 × 2667 esse último cabe, mas seis roteiros com resize ou stretch deixam de satisfazer os limites. O perfil da janela integra a identificação do caso.

Linhas 483–537 e 660–676 distinguem a imagem disponível de um quadro novo. Uma captura simples pode reutilizar a imagem. O painel e match requerem quadro ainda não lido. O match compara todo o digest da região RGBA em sRGB, publica 16 caracteres e consome a novidade do quadro. O SHA do arquivo PNG pertence a outra representação. Expect aceita substring do resultado de visão e pode tentar novamente. Para avaliar uma ocorrência futura, guardar passo, camada, sequência, região e representação. Uma imagem salva sozinha não comprova o efeito do gesto.

## Incompatibilidade entre duas expectativas versionadas

Em 118/calculator-input-1080x2400.script linha 18, o passo 8 passou de `d547d649bdf0d2c2…` para `f49651ba4434bb65…`. A comparação com o pai de 0428a0b0 mostra que só esse passo mudou entre os comandos. O comentário associa a revisão ao renderizador da AET-194. Já 169/capture_g10.py linhas 34 e 46–52 exige uma ocorrência do prefixo antigo naquele passo. Um log normal de sucesso do roteiro atual não satisfaz check_script. O PREVIEW sintético de capture_g10_test.py linhas 10–12 repete a expectativa anterior. Ele permite testar seleção de sessão sem detectar essa divergência.

Preservar ambas as evidências. A observação não reprova os fluxos menu, visit, settings e about que usam aquele digest em outros passos. O negativo calculator-mismatch também o usa deliberadamente. Em 118/script_controls.sh tanto a espera por pixels quanto a de OCR devem falhar no passo 2, com saída não zero e marcador próprio. O controle malformado falha antes, ao ler 99999. Para a futura suíte independente, variar um único atributo por caso e separar a identidade do binário, a leitura dos pixels e a codificação do PNG.

Em 169/calculator_navigation.py os cinco casos cruzam recibos de camada, menu, geometria e igualdade de PNG no retorno ou redimensionamento. Os bytes sintéticos do teste não exercitam o presenter. Capture_activity usa return_image no retorno e desliga captura na via direta QuickCore para evitar interferência no estado salvo. Separar foto local de comparação com Android, duas partidas, identidade da origem, resposta de pausa e stop assíncrono. Calculator_history copia base, WAL e SHM separadamente e examina as duas últimas linhas. Uma escrita concorrente pode separar as gerações dessas cópias. A matriz 148 usa destinos mutáveis e a mensagem final não agrega falhas.

## Referência Android e isolamento

**Risco de perda de dados.** 070/app_campaign.py linhas 37–95 desinstala o pacote e apaga o conteúdo de quatro diretórios comuns de armazenamento antes da cópia. O wrapper ADB descarta o código de saída. Linhas 151–174 mudam a confirmação imersiva e terminam com reset do tamanho, que não recupera necessariamente a dimensão anterior. Nenhum desses comandos foi executado. Limitar prova futura a dispositivo descartável próprio identificado antes de qualquer mutação, com inventário anterior, verificação por operação, limpeza e recusa explícita de alvo pessoal.

A referência acrescenta 128 px a y e 191 nos cinco fullscreen-tap do Markor. No Aether esses cinco viram tap. O Android acrescenta três segundos e multiplica esperas por 1,3. A tradução de type toma a primeira palavra, suficiente nas cinco ocorrências de 070 em quatro arquivos. Nove dos 36 type do corpus têm múltiplas palavras. A tradução não pode ser generalizada sem revisão.

Dois gestos segmentados usam chamadas independentes de motionevent. O [contrato MotionEvent](https://developer.android.com/reference/android/view/MotionEvent#getDownTime()) associa downTime ao início do fluxo. O [InputShellCommand de Android 15 r1](https://github.com/aosp-mirror/platform_frameworks_base/blob/android-15.0.0_r1/services/core/java/com/android/server/input/InputShellCommand.java#L607-L616) usa o instante da invocação para os dois tempos. Verificar no receptor a continuidade do gesto antes de inferir equivalência de arraste.

Sheet recorta a referência, redimensiona o Aether e mede YAVG da diferença em cinza. Diferença ausente pode virar None. Passed exige saída local zero, conclusão, ausência de fatal local e de processo remanescente e referência viva. Instalação, fatal da referência e diferença não participam desse predicado. O filtro de fatal do Android procura o pacote no log completo. Correlacionar por PID, sessão e intervalo para evitar atribuições entre processos.

Os 14 pacotes do JSON e dos roteiros coincidem. Conferidos prefixos de SHA, SDK mínimo e alvo e número de permissões do Markdown. Treze origens pelo índice F-Droid e uma por signatário (com.bnyro.clock). São 28 entradas nativas. Todos indicam pages_16k, inclusive três sem biblioteca. Inventory.py avalia alinhamento dos segmentos PT_LOAD ARM64. A [documentação de páginas de 16 KiB](https://developer.android.com/guide/practices/page-sizes) distingue essa inspeção da verificação de alinhamento do ZIP para bibliotecas sem compressão. Nada aqui prova instalação ou execução.

## Causalidade e encerramento

- 172/app_flow.py isola o ambiente temporário. O Timer de permissão não tem confirmação nem espera de término. A tentativa por perda de foco antecede a análise de fatal e reutiliza o arquivo de identidade. Conferir os logs dos convidados, autoridade e CLI antes de aceitar a repetição. Input_ms pode atribuir o primeiro recibo com fila posterior ao gesto sem vincular camada.
- 183/touch_latency procura o primeiro quadro apresentado cuja recepção sucede o envio e cabe até o próximo DOWN. Um quadro gerado por animação também pode satisfazer essa ordem. O índice inteiro n × p / 100 limitado ao último elemento dá o máximo para p95 com 20 itens. Distinguir de vizinho superior e registrar o tamanho da amostra.
- 172/lid.swift escolhe janela nova pelo nome do dono e declara cobertura depois de orderFrontRegardless. Covered_close verifica oclusão real, com um par de sockets simulando a outra ponta e possível leitura parcial. Em tests/differential/window_campaign.py linhas 110–119, same_text tolera diferenças restritas a colunas com amplitude menor que 12 sem localizar o cursor.
- 182/open_installed.py depende da instalação pessoal e pode selecionar outra janela. Cli.sh desloca APK e permissões sem restauração assegurada por trap. Link e cohort_open precisam atribuir diretórios à execução correta. Em 183/sweepy_player a publicação final difere das partes temporárias e o vencedor é inferido por posição do título.
- 185/notice.py remove recursivamente o destino antes de criar o ambiente temporário. A thread daemon imprime sem sincronização e sua falha não determina a saída. Exigir propriedade do destino, confirmação e término observável.

Evidências locais de 28/12/2026, sob o prefixo run-20261228-. Recontagem 143659.aTDNCke7, geometria 143749.nDoumX4v, classificação 143849.rjqxW5k0 e comparação de revisões 143935.FkQD6fUD. Para reproduzir, selecionar os .script de base.tsv, descartar comentários e linhas vazias, numerar desde 1, acumular apenas wait, contar snapshots por nome e arquivo, agrupar match por retângulo e digest e comparar os comandos com a revisão anterior indicada acima. Preservar o Swift local da abertura.
