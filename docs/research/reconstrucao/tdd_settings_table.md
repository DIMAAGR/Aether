# AET-249 • Tabelas de Settings do QuickCore

Unidade privada de custo e equivalência sobre 58a3a4a5. [Fluxos e contratos](revisao_settings_table.md). Em cada linha o comando é `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest tests.reconstrucao.settings_table.SettingsTable.test_NOME`. Um processo por vez, diretório privado efêmero, Rust 2024. O teste usa os métodos originais do recorte, os TSV r1, o codec Binder e contadores no binário descartável. Para o backing há uma matriz de atômicos e um File aberto somente para leitura do próprio piloto, sem memória ou arquivo de usuário. Sem boot, diferenciais nem testes congelados.

| ID | NOME | Instrumento e contrato |
|---|---|---|
| R249-STB1 | slots | Falha sem backing, retry, 1.024 chaves, recusa de excesso, leitura de geração 7 já publicada, mesma Arc e destruição final. Até dois acessos a slot por chave nova e um para repetição. |
| R249-STB2 | lookup | GET pela decodificação do pedido. Caller desconhecido, chave oculta e identidade ausente sem aquisição. Uma consulta ao valor por GET rastreado inclusive Secure, índice coletivo para nomes não declarados e região separada por tabela. |
| R249-STB3 | reply | Contar crescimentos até chamar bundle::write. Zero com uma ou quatro entradas. Bytes, offsets, região e posse do FD, inclusive UTF-16 com substituto isolado. |
| R249-STB4 | kept | GET privado custa só a resposta. Nova entrada na cota cheia deve ser recusada sem alocações. Verificar proteção de chaves, separação, 4.096 unidades, 64 nomes totais, substituição, exclusão e ausência de tracker. |
| R249-STB5 | projection | Até 40 alocações no bind vazio, orçamento para 18 nomes de saída, 16 nomes intermediários e buffers. Checar precedência de override inclusive vazio, erro por decimal inválido, vetor ordenado e preguiça de catálogo e geração. |

Os controles de custo medem chamadas e operações do alocador deste piloto, sem inferir tempo de boot. O piloto de geração não atesta proteção física de mapeamentos. Reversão possível por unidade privada sem migração de dados.

## Red

Pilotos em macOS, logs privados com prefixo `run-20261229-`, todos terminaram com saída 1 por asserção de custo após executar os controles funcionais.

| Caso | ID | Observado |
|---|---|---|
| STB1 | 003043.fOTj1czi | 527.873 acessos a slot |
| STB2 | 003045.2TWumylO | chamadas a Store::get iguais a 2, 2, 2 e 3 |
| STB3 | 003050.LKjN38VD | um crescimento com tracker |
| STB4 | 003051.NeCWQbm7 | uma alocação extra no GET e duas mais um crescimento na recusa |
| STB5 | 003052.531srwSx | 71 alocações e 64 crescimentos |

## Green e Refactor

Mesma montagem e seletores, macOS 27.0, rustc 1.100.1. Todos com saída 0.

| Caso | Green | Refactor | Observação final |
|---|---|---|---|
| STB1 | 003431.OMPMW2jt | 003513.J9ZpYFjy | 2.049 acessos, publicação Release e leitura Acquire mantidas |
| STB2 | 003433.RXYbfFIl | 003515.imtXVmGs | 1, 1, 1, 1 buscas |
| STB3 | 003436.oLToagLP | 003517.PvkHgadr | nenhum crescimento antes da escrita |
| STB4 | 003438.k0vgpgDt | 003518.nxeGN1fx | GET sem extra, PUT recusado (0, 0) |
| STB5 | 003440.c0qYxy7o | 003520.gkTAw9o6 | Green 36 e 28, final 36 alocações e 26 crescimentos |

Generations::track_with usa a cardinalidade do registro denso. Nenhuma mudança em Array, criação ou falha. SettingsAuthority::call encaminha o pedido autorizado a value_reply, que toma uma única referência da linha para escolher e publicar o índice e serializar a resposta. A seleção de Store deixa de ser método para permitir empréstimos disjuntos. A refatoração evita consultar linha não coberta, preserva a precedência da recusa por identidade e mantém a leitura do catálogo de chaves sob demanda. reply dimensiona as entradas antes dos pushes.

kept_reply usa duas árvores com nomes emprestáveis e Kept::len comum. Custo de espaço adicional de uma raiz de mapa na estrutura do proprietário, sem alocação de nós até a inserção. No limite, get_mut decide a atualização antes da conversão. Abaixo dele a inserção ou substituição usa um único insert. A cópia é limitada a uma unidade além do limite para recusar excesso sem materializar o restante. As permissões do cliente e o caminho de exceção de PUT continuam anteriores à publicação externa de qualquer resposta de sucesso.

Store::device_flag recebe um String local reutilizado entre buscas da projeção. A refatoração reserva a maior forma antes de preencher. velocity_tracker_strategy mantém armazenamento por chamada e SettingsAuthority::core_settings dimensiona a saída para as 18 flags sempre publicadas. Nenhuma mudança nos valores ou na ordem.

Conferência contra 58a3a4a5 por bytes preservou table.rs, tests.rs e as seções a partir do primeiro cfg(test) de nível de arquivo em mod.rs, core_settings.rs e generation.rs. Prefixos SHA-256 respectivos f68391b495ba, c2639b680a82, 00cef566df18, 8184c42a6e30 e dfef329fdcf8. diff --check sem erro. RTK no resumo Git, Context Mode na busca de dependências e comparação de artefatos, leitura direta de trechos para edição e de evidências curtas. Sem execução de testes antigos, Cargo ou dispositivo. Sincronização e validação integradas permanecem com o coordenador.
