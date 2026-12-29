# AET-241 · Domínio Binder, Package e observação sobre d2043649

29/12/2026, macOS 27.0 arm64, rustc 1.100.1, Python 3.11.6. Prefixo dos recibos locais run-20261229-. 20 novos seletores, 1.010 entradas distintas no cadastro por ID e por alvo, método e features. Não é contagem de aprovação em lote.

## Operações

* [Domínio Binder](tdd_binder_migration.md). Três impls separados, seis folhas transportadas, dois sufixos preservados. A comparação de catálogos compilados 034124.CNT1xNOC confirmou as 40 identidades e dois ignorados do subgrafo e a igualdade global de 1.521 nomes e 22 ignorados. Além dos pilotos na nota, R165-WIRE4 passou em 034148.kMItndY6. Um seletor de montagem dinâmica também usou rustc avulso durante a segunda compilação do catálogo, sem outro Cargo em paralelo. Nenhum teste histórico executado.
* [Ícone e Parcel](tdd_icon_parcel.md). A aplicação, os campos de permissão, as primitivas e as respostas conservam sua política de origem. Ao transportar as decisões, a comparação de nomes e tokens foi complementada pelo tipo dono de write e write_to. Mudança de caminho relativo ou visibilidade não implica alteração no número de operações. [Demais dependências de Package](parcelas_package_d204.md).
* [Coleta e atualização do Studio](tdd_studio_collect.md). Troca de página invalida também a entrega de anúncios e caminhos observados. O planejamento de feeds não é refeito a cada despertar e a troca de histórico dispensa uma alocação descartada. A seleção continua por identidade e caminho. [Fila da CLI](proxima_cli_d204.md).
* [Admin E28](tdd_limited_file.md). Uma abertura protegida comum, teto de 32 MiB no descritor e verificação de versão por consumidor. O leitor compartilhado informa completude sem uma segunda soma por linha de evidência. Recusa de fragmento e prova de retirada após a fronteira exercitadas no Admin. Sem clique de GUI nem aquisição real de Gate nessa prova. Nenhuma nova capacidade configurável.

## Compilação e inventário

Após a correção da importação em Admin, conferidas 45 seleções focais com consumidores e outras 23 após a simplificação do contador. Studio GPUI 034650.Xn6DiQvw, Admin --lib --tests 034654.P6sbbiEy, CLI com keystore,telemetry,rust-window,alloc-profile 034657.Id0Nazzt, sem defaults 034707.T4DqjkAB e biblioteca --lib --tests 034713.2DkYfa97 passaram. Mesmos comandos offline e seriais da [conferência anterior](metodos_3d393b00.md), no Admin usar interfaces/admin/Cargo.toml e o mesmo target privado do Studio. Permanecem avisos no projeto. Sem bateria de marco.

| Escopo | Chamadas | Revisão | Mantidos | Alterados | Pontos |
|---|---|---|---:|---:|---:|
| src no índice | 034653.GsItF70u | 034829.VBE7JTU1 | 5.605 | 1.200 | 76.210 |
| Admin | 034639.JTv3A2qL | 034828.XaZvjZ9S | 293 | 120 | 4.373 |
| Studio | 034639.SxZxDUxm | 034828.JLbka3a2 | 314 | 68 | 15.165 |
| Settings inalterado | anterior | anterior | 129 | 17 | ver anterior |

7.746 decisões, 1.405 alteradas. Em src ativo as onze entradas das [variantes locais](indices/variantes_locais.tsv) continuam separadas em 034640.YC1IXcXQ e 034828.FHEAfBTb. Argumentos de macro em 034645.amReHM3o. Conferência dos hashes do legado em 034651.d8u5V5PG. A verificação de migração 034640.5SLHpWq9 sai com 1. Há 37 de 130 redistribuições com destinos presentes, 16 parciais e 77 ausentes. Faltam 16 de 33 endereços adicionais. Sem caminho sem classificação. A diferença de localização não mede desempenho.
