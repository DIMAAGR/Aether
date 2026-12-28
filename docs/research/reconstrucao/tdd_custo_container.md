# AET-247 · custo e identidade do recibo no container

O inventário local de chamadas em `1ea33c51` orientou a inspeção. As linhas abaixo são da cópia de trabalho de [container.rs](../../../src/core/app/activity/visual/container.rs) antes deste recorte, SHA-256 `c2f56bc4d2a655176a163b73642aad4ad97e0d3f532fefb82e643aa86f6f81ff`, com a extração anterior de `checked_receipt`. Contagem estática de 12 pontos diretos de `metadata` ou `receipt` nos cinco métodos. A repetição de leitura no mesmo fluxo apareceu seguindo uma chamada indireta.

| Método | Chamadas diretas totais no inventário | Análise por caminho |
|---|---:|---|
| `managed` 114–137 | 14 | O UID de HOME é a referência. O laço examina separadamente Library, Application Support, Aether e a folha. Cinco consultas em sucesso. `package_cache::directory` 19–24 abre sem seguir links. O fallback O_SEARCH de `private_files::directory_at` 385–405 verifica acesso a metadados, enquanto o chamador confere UID e modo. Preservado. |
| `update_in_place` 466–558 | 49 | O recibo 477 é lido sob exclusão de diretório e volume. Conjunto idêntico passa por `check_stored` e retorna. Atualização confere linhagem e versão e publica outra geração em 553. A leitura 554 valida o publicado. Nem a seleção anterior à exclusão nem os bytes em memória substituem essa leitura. |
| `stored_file_and_digest` 1326–1352 | 33 | Um recibo, cópia do descritor da instalação e dois metadados do APK separados pelo hash. Compartilha agora o caminho versionado de E38 e toma emprestado o diretório. Continua devolvendo instalação, arquivo e digest. |
| `verify_admitted` 1356–1383 | 31 | `checked_directory` → `checked_receipt` 1301–1321 validava base e splits. A leitura 1358 podia selecionar outro conjunto e comparava só a base com a admissão. Agora valida um único conjunto, processa os splits e o APK e reconfere a versão do recibo. |
| `container_states` 1427–1469 | 36 | Os dois recibos em 1444 e 1458 pertencem a ramos exclusivos por entrada. Para .place, a tentativa de abrir a pasta gerida evita duplicá-la e `locate` pode observá-la se apareceu nesse intervalo. A listagem .aet propaga falhas além de ausência ou dados inválidos. A rota .place trata qualquer erro do recibo como incompleto. Essa assimetria preexistente ficou intacta. |

## Limite da mudança

`stored_checked` 1217–1227 aplica `located` com validação de nome e tamanho, usa `versioned_receipt` 163–171 e, após o trabalho, reabre o nome sob a mesma instalação. Esse último open com metadata tem custo adicional, inclusive na consulta de vizinhos (`neighbors.rs` 269 e 852). Detecta substituição até com bytes idênticos. Reutilizar só os metadados do arquivo aberto inicialmente perderia a troca de nome. O controle cobre o instante da rechecagem. Não bloqueia escritores futuros.

`validate_admitted` mantém a comparação do digest base e da sequência ordenada de nomes e digests dos splits, inclusive em `checked_receipt`. Na abertura de instalação existente (`visual.rs` 885–909), `verify_admitted` conserva `others` antes do hash. Os caminhos de reconstrução por `admitted_bytes` e de seleção de splits continuam independentes. Esta alteração não estende a garantia a esses leitores.

`stream_base` toma a instalação emprestada, mantém apenas o diretório descendente necessário e usa o mesmo leitor SHA-256 em blocos de 64 KiB. Ambas as observações do APK são necessárias. Antes, arquivo regular, modo 0600, link único e teto de tamanho. Depois, `private_files::same_version` 9–30 compara dispositivo, inode, tamanho, links, modo, UID, ctime e mtime com nanossegundos. O digest ainda deve coincidir. Sem cache entre operações, mudança de autoridade ou nova configuração.

## TDD focal

[Fixture](../../../tests/reconstrucao/custo_container.py) em macOS 27.0 arm64, Python 3.11.6, rustc 1.100.1. O piloto de `selecao` compila os corpos reais e `same_version` em Rust 2024 em diretório temporário. Arquivos, descritores, renomeação e modificação são reais. Localização, abertura relativa, parser, admissão, verificação dos splits e hash são instrumentados ou simplificados. A prova cobre fluxo e identidade, sem avaliar criptografia, proteções de abertura no host, sandbox ou duração de produção.

Cada execução usa o comando abaixo com um único método. IDs de evidência sob o prefixo local `run-20261228-`. Red retornou 1 no unittest e 101 no piloto. Green e a repetição após separar o nome final com `next_back` retornaram 0 com um caso cada.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal python3 -B -m unittest "tests.reconstrucao.custo_container.Cost.$metodo"
```

| ID e método | Red | Green | Refactor |
|---|---|---|---|
| R247-C1 `test_stream_identity` | 171320.WaL7H4yf | 171345.vQHkhIu5 | 171603.2DnY65CH |
| R247-C2 `test_one_admitted_receipt` | 171323.yCfNvIMv | 171350.HAfiYvcC | 171603.n5paznzH |
| R247-C3 `test_borrows_root_for_first_component` | 171413.FUxZuObm | 171533.5kTF74EJ | 171601.rbP1hAzX |

C1 aceitava a substituição do recibo durante o hash. Agora recusa essa troca e a alteração do APK, entrega o inode correto em sucesso e rejeita nome inválido antes da busca. C2 observou duas leituras de conteúdo do recibo. Agora há uma localização, uma leitura, uma passagem por splits e um hash. A prova também recusa troca do recibo, split divergente da admissão, split armazenado divergente e alteração da base.

C3 mediu dois descritores distintos da raiz no primeiro componente após compartilhar o antigo leitor de `stored_file_and_digest` em C1/C2. O original duplicava apenas no primeiro caminho e movia a instalação no segundo. O resultado final é zero nos dois juntos. O teste compara números dos descritores na abertura, sem rastrear syscalls. Esses resultados não permitem estimar economia líquida em milissegundos. A compilação do produto e a validação integrada ficam para a coordenação do lote.
