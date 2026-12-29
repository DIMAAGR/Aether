# AET-247 · Admissão e composição da sessão instalada

Plano prévio em [Fila de 08e473cb](package_fila_08e4.md). Em 2da69784 as cinco origens continuam idênticas. Cortes P0, P1a/b, P2 e P3 condicionados ao mesmo alcance de visibilidade e preservação de todos os testes nas fachadas. Não modificar container.rs, arquivos do mantenedor, lockfiles, chamadas do host, política, origens de dados ou critérios de aceitação. Reversão por origem, filhos e respectivas montagens de campanha.

Antes de cada corte os novos testes estruturais verificam o dono de cada grupo, paridade dos métodos a partir de fn e bytes dos blocos congelados, inclusive auxiliares anteriores ou intercalados. Os testes de comportamento adicionais usam dados sintéticos, dublês inertes e rustc isolado por seletor. Verificar sequência dos splits, efeitos parciais na movimentação, recibo privado em lote, distinção entre falha de réplicas e recuperação autorizada e a resposta de Show sem abrir outra sessão. Não executar provas reais de instalação, M03 ou GUI. Checks integrados pela coordenação.

## Execução focal

macOS 27.0, rustc 1.100.1 (20ddd0171), edição 2024. Um seletor por processo, prioridade nice 15, diretório privado nos pilotos Rust, verificação de espaço acima de 2 GiB e memória livre acima de 25% antes de cada processo. Comando a partir da raiz, com NOME substituído pelo método da tabela e evidence-run da instalação local em PATH.

```sh
evidence-run /bin/sh -c 'umask "$1";shift;exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest "tests.reconstrucao.package_admission.PackageAdmission.$NOME"
```

Recibos sob o prefixo local run-20261229-. Red saiu 1 pela origem ainda monolítica ou pelo destino ausente. Green e a repetição após reorganizar imports e declarações saíram 0. Os cinco controles pares complementam os estruturais ímpares. A evidência de comportamento depende dos novos destinos, portanto o Red demonstra a ausência da separação, sem atribuir um defeito funcional ao comportamento anterior.

|R247|Método|Red|Green|Refactor|
|---|---|---|---|---|
|APX1|test_catalog|042355.DtCxh8l0|042450.hpg1Oyv0|043008.5bfuMgZT|
|APX2|test_digest|042355.seL82nXE|042450.r6s13IDZ|043008.vKo2fvlp|
|APX3|test_data|042356.TVzlR39G|042545.Ol25UHYu|043011.Qjyc1di0|
|APX4|test_migration|042356.Nktfas2U|042545.deinWXGT|043011.gR7KFzSc|
|APX5|test_daemon|042356.iDhovRhE|042547.QjDF5xE6|043011.wrtwGSIO|
|APX6|test_receipt|042356.JCndt0JZ|042752.9DFKjcxB|043012.362KHZmX|
|APX7|test_cache|042356.dR2Hxb4e|042832.zsA1Wujp|043012.xic2IbCW|
|APX8|test_backup|042356.z0O566lP|042832.uMWPCTsr|043013.TGHOfole|
|APX9|test_visual|042356.09yMqgk3|042929.4BSZtXSE|043013.SMUg1PWw|
|APX10|test_show|042356.sKNl1zbG|042929.3cK8bNKb|043013.DHjgsKqu|

## Separação e limites

Os destinos e a revisão por chamada estão em [package_fila_08e4](package_fila_08e4.md). As cinco fachadas e os dezoito filhos mantêm 193 corpos identificados por METHOD (37, 35, 23, 42, 56). A comparação começa em fn, portanto exclui atributos, declarações, comentários anteriores e visibilidade. Os blocos de testes e auxiliares intercalados têm resumos separados, preservando o texto nos novos mod.rs. Cada reexportação externa mantém o alcance do ancestral anterior. Os pilotos com métodos extraídos validam operações selecionadas, sem certificar sozinhos a resolução Rust da árvore.

- P0. admission mantém as três entradas de catálogo nos mesmos arquivos e a identidade de sessão na fachada. registry interpreta linhas e digest conserva a ordem dos splits. APX2 inspeciona com um dublê os bytes encaminhados ao cálculo, incluindo sequência invertida e ausência de splits. Nenhuma entrada de catálogo foi regravada.
- P1. AppData mantém o predicado require comum na fachada, paths fornece validações e cálculos, creation detém criação e remoção por diretório e migration executa troca e manutenção. APX4 compara a ausência de efeito quando a marca já coincide, a recusa antes de remover o destino e a falha de transferência após removê-lo. Esta última deixa efeito parcial preexistente. Em installd o recibo e a seleção do pedido permanecem compartilhados. contexts prepara o ambiente, endpoint serve o canal e protocol autoriza e interpreta a transação. APX6 entrega dois itens em ordem, o segundo selecionado falha e consome o endpoint sem gravar confirmação, medido por UnixStream privado.
- P2. package_cache preserva handles e tipos em mod.rs. product liga a decisão às entradas retidas, code prepara os APKs, records publica e verifica réplicas e recovery decide a recuperação. APX8 aceita dados válidos e condiciona o uso de backup ao conjunto e à permissão corretos. A publicação conserva as verificações em ambos os lados dos efeitos.
- P3. visual mantém Room, sua abertura, tipos comuns, módulos anteriores e testes. selection faz a leitura delimitada, reservation retém a reserva, launch decide a entrada e a política, control trata Show e Close, provision compõe código e produto e recovery monta o runtime. O método end_background permanece junto de wait_closed em control, compartilhado com launch e container sem nova autoridade. APX10 mede zero chamadas a launch_in depois de Show confirmado. O piloto não mede corrida de dois processos, falha de transporte nem execução real do worker. container.rs e package_installer.rs locais permaneceram intocados.

## Dependências repetidas

Somente as montagens de campanha mudaram de caminho, delimitação ou visibilidade no programa isolado. As verificações anteriores permaneceram. Em APX6 a primeira montagem 042547.PyiQjXgm retirou visibilidade dos dois validadores usados no chamador sintético e causou E0603, repetido em 042548.UbJtXDK4, 042548.j9U0nxph, 042548.UxwMkTXc e 042548.dIJispme. A correção restringiu a normalização ao módulo simulado e preservou o acesso do pai. Sem ajuste de produto para o piloto.

|Controles por ordem de execução|Recibos com saída 0|
|---|---|
|MAN1–2, L3–4, ADM1–3|042452.WtDISkic, 042453.suzDwAbq, 042454.JLBHuyf8, 042454.QWQdzWse, 042454.c4OuOlbE, 042455.Pc0ojCD0, 042455.WOFig5Ir|
|ILD2 antes do ajuste da montagem|042547.xgaXkhGp|
|ILD2, 4, 5, 6, 8 após ajuste|042752.m7XgdTma, 042753.vwttKUrg, 042753.3tRBUKkr, 042754.XDBiQkvh, 042755.VtP4YknN|
|P1–2, PC1–3, SR2–3|042834.HmlLE8Ni, 042834.02etSiF8, 042834.sqbAWozR, 042835.MSYbiScf, 042835.0Y22Qe0x, 042835.Vunsw7NT, 042836.O1qK7jOd|
|CAT, STAT, VOL6, RET1–2, VI1–2, NEXT5|042932.pcACSL9I, 042932.mW0jFlt4, 042933.trvBKDwV, 042933.QIxM8YRv, 042934.SiLOA5mZ, 042935.xOY9q6TO, 042935.OxIQbvQz, 042936.FkBiCI10|

Sem execução de suíte, diferencial, GUI ou Cargo nesta janela. Não se prevê mudança de comportamento Android ou configuração em Settings. Controle de integração e sincronização com a coordenação. Foram usados ctx_resume, busca por origem no rótulo da árvore, ctx_execute para comparar cortes, referências e erros, daily/RTK para revisão e estado. Sem nova indexação por este recorte ou estimativa de economia global.
