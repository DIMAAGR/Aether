# AET-252 · E28 e histórico do Admin

## Antes do Red

Base d2043649. [Duplicação E28](duplicacoes.md), [revisão Focus](revisao_focus.md), [prova de versão](tdd_focus_version.md), [consumidores de quadros](tdd_frame_source.md). sessions.rs:341 e 1389 abrem com O_NOFOLLOW e O_NONBLOCK. As duas operações ocorrem em chamadas diferentes. São necessárias para validar o descritor aberto de cada arquivo. As entradas independentes em services.rs:394 e windows.rs:107 consultam o nome, depois usam File::open. A troca por link ou FIFO entre as operações continua possível. Presentation::read e lifecycle (287 e 396) abrem anexos diretamente. Centralizar a abertura de arquivo regular. O último componente é protegido, sem promessa de isolamento de todo o caminho. Manter a verificação adicional de diretório de session_dir e a versão antes e depois de cada leitura com cache.

O leitor em sessions.rs:289 usa take antes do BufReader, correto para limitar o I/O. read_until também pode entregar a fração final de uma linha cortada aos 32 MiB. O consumidor pode reconhecer um identificador mais curto. Um arquivo completo sem LF precisa continuar aceito. Usar o comprimento do descritor já obtido. Uma leitura com escopo limitado a uma versão não pode absorver crescimento e deve recusar encurtamento. No Focus, uma única passagem por stderr alimenta Services, Scene e, apenas quando solicitado, ReleaseLog. Uma contagem de bytes incompleta não pode confirmar retirada. Não consolidar os filtros, não alocar outra cópia do arquivo nem introduzir cache global. Manter os prefixos e o tratamento de erro próprios dos anexos de imagem e ciclo de vida, inclusive o limite inferior de 4 MiB desse último.

* R252-LIM1. Arquivo regular, link final, diretório e FIFO local sem escritor. Abertura privada com tempo limitado. Uma abertura por candidato, sem leitura de conteúdo na recusa.
* LIM2. Arquivo vazio, LF no teto, EOF sem LF no teto e arquivo com cauda cortada. Contar bytes do descritor, visitas e preservação de prefixos anteriores. Sentinela após o limite não pode compor um registro Binder.
* LIM3. Troca de nome, encurtamento e crescimento determinístico entre observação e leitura. Comparar o contrato de ação independente e o de cache. A projeção do Inspector não solicita um Gate.
* LIM4. Distribuição verificável. Isolar decode (137–283, eventos e amostras) e history (798–967, descoberta, atualização, cache e observação). Preservar identidade dos testes, sufixo integral, nomes públicos e ordem da decisão de privacidade antes de anexos. Adaptar apenas as montagens da campanha.

Consultar [Read::take](https://doc.rust-lang.org/std/io/trait.Read.html#method.take) e [open](https://pubs.opengroup.org/onlinepubs/9799919799/functions/open.html). Usar artefatos privados, rustc do host e testes focais. A reversão restaura a fachada e consumidores juntos. Nenhum ajuste novo do Settings.
## Segunda passagem

LIM1–4 passaram após a divisão. O contador de bytes no leitor de liberação passou a repetir o controle exato que o leitor de linhas precisa fazer de qualquer modo. LIM5 exige que a leitura devolva se o arquivo todo coube, inclusive para uma última linha completa seguida de cauda além do teto. LIM6 exercita os leitores públicos e a projeção de ofertas no mesmo arquivo. A confirmação deve falhar quando o teto coincide com o fim do selo e resta um byte invisível. O caso também trata o limite exato e um segundo consumidor filtrado. Manter o reconhecimento estrito do selo e a conferência posterior de versão.
## Decisão e resultados

macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1. Recibos locais run-20261229-. No primeiro ciclo, ausência de limited_file e da fachada em 034225.hK4thKSk, 034226.UYlbZrSK, 034226.CALXDdI1 e 034226.00RybDsX. Green de LIM1–4 em 034322.COXcacce, 034324.MAtTKqWN, 034325.IN626OgT e 034325.PoT0HvwN. O primeiro check GPUI acusou MetadataExt ausente em 034326.RGVupSaz. A fachada continua usando ctime, import restaurado em 034346.wQTigEwk. A sensibilidade de LIM5 apareceu em 034538.0TobTOS1, tipo de retorno sem informação de cobertura. O LIM6 de caracterização passou em 034539.rYEUtgVU.

A abertura comum retorna o descritor e seus metadados. O histórico compara a versão observada, a cauda usa o comprimento para contar linhas anteriores com o próprio buffer e os leitores de broker conferem estabilidade após o consumo. Para leitura isolada, ausência ou recusa de abertura continua opcional. A leitura de stream iniciada que falha ou muda invalida a agregação independente de Services ou Scene. Antes, esses leitores podiam mostrar dados incompletos. Focus conserva o erro para repetir depois. Não há transação entre os dois arquivos nas chamadas isoladas. A prova de retenção do arquivo durante troca não equivale a snapshot atômico do sistema de arquivos. Não se impõe a política de sessão dos relatórios privados ao leitor independente de histórico.

O leitor de linhas agora comunica completude com base no comprimento já necessário ao limite. Em cada linha da autoridade o modo de inspeção deixa de somar o comprimento pela segunda vez. Um selo completo no byte 33.554.432 pode confirmar a entrega. Um byte adicional faz a confirmação falhar, preserva os serviços anteriores e o quadro de composição. Um fragmento na fronteira não chega ao filtro. Nenhuma mudança na autorização, no produtor do journal ou na configuração do runtime. Sem cache por caminho.

O primeiro rustfmt --check em 034558.5pIe5oCf sinalizou diferenças em código de produção. Formatação seguida de conferência dos sufixos de teste e novo check em 034616.i6qRUoa7. Executar seletores individualmente pelo [cadastro](../../../tests/reconstrucao/cases.tsv) sob evidence-run. Cada recibo abaixo confirmou um caso do unittest e código zero. Inclui os consumidores de [coleta do Studio](tdd_studio_collect.md). Os pilotos com Cargo apontam a testes privados, sem executar a suíte histórica.

### Focais

* R252-LIM1 034407.BMH6J3yr · R252-LIM2 034408.pO9JS9Vx · R252-LIM3 034409.KAgzSW1v · R252-LIM4 034410.meNUaJbn
* R241-WIN1 034410.yDTebLZD · R241-WIN2 034410.RtFNkQPJ · R241-WIN3 034411.FR3u1aZ4 · R241-WIN4 034412.S1WwngSZ
* R165-TREE1 034412.SYJfeoRh · R165-TREE2 034413.QsTAk6uC · R165-REDACT1 034413.6SHm7haL · R165-REDACT2 034414.vY2ZdbUT
* R165-REDACT3 034414.0msRhMx5 · R165-REDACT4 034415.SKF8dQ4P · R165-REDACT5 034415.UtYjpHaz · R245-LVIEW1 034416.ObWvSAdU
* R245-LVIEW2 034417.hl44okhs · R245-LVIEW3 034418.MWZmjUuL · R241-PATH1 034418.fANU4cjC · R241-PATH2 034419.71BGqVcI
* R241-PATH3 034422.uFNiZu5l · R241-PATH4 034424.Ghh6x8Wx · R241-PATH5 034427.krM15mdf · R241-PATH6 034429.BqcLkQTQ
* R241-FOC1 034429.bjhvqITN · R241-FOC2 034434.2vDuTO8o · R241-FOC3 034435.Ya4S6SCq · R241-FOC4 034436.Tqq8nutr
* R241-FOC5 034437.lnCfeR1Z · R241-FS1 034439.3xHGJmS3 · R241-FS2 034439.9Zg7ho7W · R241-FS3 034440.tHBAxoJo
* R241-FS4 034440.x3043VKW · R165-OR1 034441.Gi6z7ZHB · R165-OR2 034442.2nEvUzmZ · R165-OR3 034443.7Z6YAmxE
* R165-OR4 034445.2iRX3nKo · R165-OR5 034446.VmSSOznQ · R165-OR6 034458.GDz3144J · R165-OR7 034502.agwGXiJA
* R165-END6 034504.63AmgycB · R165-BR1 034506.bJstnn9P · R165-BR2 034507.zFBo9X58 · R165-BR3 034507.0hbsXZgc
* R165-BR4 034508.iY3tia0L

### Após retirar o contador paralelo

* R252-LIM1 034625.ZCIqnK47 · R252-LIM2 034626.fX77Ug8k · R252-LIM3 034627.WgxpgbVu · R252-LIM4 034627.ez5FuE3L
* R252-LIM5 034627.Dq4cY3lJ · R252-LIM6 034628.2CAmg8pG · R241-WIN1 034633.HyPZIcZq · R241-WIN2 034634.kh9EhBJD
* R241-WIN3 034634.dokBIHUt · R241-WIN4 034634.gBeGzBv4 · R165-OR1 034635.3Dtbn6b7 · R165-OR2 034636.y8UTCnfq
* R165-OR3 034637.FV78eaqt · R165-OR4 034639.bB39qJCt · R165-OR5 034640.MiUIfLBn · R165-OR6 034642.1jpFVgY7
* R165-OR7 034643.SpKruHgK · R165-END6 034644.FqlOyAiE · R241-FOC2 034645.hmyp3cH8 · R241-FOC4 034647.RbgZQ2HO
* R241-FS2 034648.EIt2LIrm · R241-FS3 034649.JCEMBWFg · R241-FS4 034649.QPh8kLBW
