# AET-241 · Repetição focal de Interfaces e Platforms

Na revisão `43980391`, repetimos os controles abaixo após as transferências
de responsabilidade. Os casos Python de [cases.tsv](../../../tests/reconstrucao/cases.tsv)
foram executados em série com `python3 -B -m unittest -v` pelos nomes
registrados, sob `evidence-run`. O recibo `run-20261231-000449.XuHys4R4`
registra 12 aprovações em 7,697 s e saída zero. A montagem isolada de
`android_roots.py` emitiu dois avisos de variáveis sem uso, `logs` e `roots`.

O recibo nativo `sNQVxCbY` registra 3 aprovações e 1.601 casos filtrados.
Usamos abaixo dois desses resultados. Os identificadores dos primeiros
vermelhos e verdes remontam às provas em
[interfaces_continuo.md](interfaces_continuo.md).

| Método | Vermelho | Verde inicial | Repetição e limite da prova |
| --- | --- | --- | --- |
| Admin `bench::median` | `jqhkTbkJ` por visibilidade | `rdaz0gvn` | R241-AMED1 passa com amostras pares, ímpares e sem números finitos e mantém a recusa de base não positiva na comparação. |
| `fd_events::available` | `fPQpFAIc` sem primitiva | `SnPHCKJt` | R241-FION1 confirma a contagem e a propagação do erro do descritor kqueue. |
| `locale::parse_c_double` | `0tsmroNS` por import ausente | `KBfCYRbp` | O nativo `c_double_requires_full_input_and_preserves_special_values` em `sNQVxCbY` cobre NUL, prefixos, faixa e valores especiais. R241-PDOUBLE1 substitui o conversor e verifica a aceitação de NaN e a recusa de infinitos no Android. |
| `PacketStream::buffer` | `vFHlakk9` pela interface anterior | `tg3SNb2o` | R241-PBUF1 cobre ausência, erro de configuração sem publicar a mudança e liberação da trava. R241-PKT1 verifica os limites da política Linux com transporte substituído. |
| `private_files::is_private_directory` | `8end63PC` e `buJsB8y1` sem função | `caNWBjZo` e `0NCSCWnu` | R241-DIRUID1 controla o UID consultado e recusa proprietário divergente sem mudar o usuário do processo. |
| `private_files::open_directory_nofollow` | `o7N24Vyl` sem função e `wlbpTnSM` com definição antiga | `RmXwQDio` para rotas | R241-PATHOPEN2 confere a retirada de `package_cache::directory`, sete rotas em cinco arquivos, a ausência de `O_DIRECTORY` nesses chamadores e a leitura no destino. O nativo `directory_path_requires_directory_without_following_final_link` em `sNQVxCbY` verifica o comportamento do descritor, incluindo link final e arquivo regular. |
| `process::load_average` | `JtGfI2kB` sem leitor | `xDOP9mWr` | R241-HLOAD1 injeta erro, respostas parciais e trio completo. Somente a resposta integral publica a amostra. |
| `process_usage::read_v4` | `YBUSIDrK` sem leitor | `QrmgATLS` | R241-V4H1 verifica saída normal, SIGKILL, token expirado e erro 13 preservado antes de nova consulta em dublês de sistema. |
| `trust_store::system_roots_pem` | `UgbsMJYQ` sem módulo | `UfVeWW1W` | R241-HROOT1 compara com a leitura independente da fonte fixa. R241-ROOT1 injeta erro no leitor substituído e verifica a interrupção antes de abrir o destino. |

R241-PATHOPEN1 também passou. Ele confere as rotas de abertura somente
para leitura sem seguir o link final e com `O_NONBLOCK`. As duas provas
de rota são estruturais. A distinção entre caminho e abertura relativa a
descritor continua no código. Não atribuímos a `open_settings_for` a
prova de visibilidade de `open_settings`.
