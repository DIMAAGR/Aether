# AET-241 · Pilotos focais de volume

Plano prévio sobre 9d74936e. Casos novos em `tests/reconstrucao/linux_volume.py`. Compilar somente o corpo de produção selecionado com interfaces inertes, um caso por vez. Sem montar volume ou tocar instalação. Sem alterar provas preexistentes. [Revisão](revisao_linux_volume.md).

- R241-LV1 policy_hits. Volume::require aloca o nome para cada acerto. Separar os mapas das duas classes observadas, FILE e DIRECTORY. Nenhuma alocação para mapa vazio e nenhum nó intermediário. Cada mapa tem custo de cabeçalho e pode alocar um primeiro nó próprio a frio. Classe futura consulta a política diretamente. Provar independência entre volumes, classe, rótulo, máscaras negadas sobre hit, restrição APK antes da consulta, vetor zero, erro não memorizado e reconsulta em classe distinta. Medir chamadas e alocações, sem extrapolar tempo.
- R241-LV2 plain_path. Caminho absoluto canônico ou raiz deve permanecer emprestado. Preservar redução por componentes para barras, ponto, pai acima da raiz e cwd indisponível. Medir alocação em bytes não UTF-8, validar controles sem interpretar os bytes como texto.
- R241-LV3 descendant_range. Duas varreduras por ausência podem ser limitadas pela ordenação das chaves. Procurar o primeiro candidato de cada árvore a partir do prefixo terminado em barra e conferir a fronteira exata, sem aceitar apenas semelhança lexical. Verificar descendentes em alias, nomes adjacentes e preço por entradas percorridas. A recusa antecipada de remoção em /metadata depende também da ausência da própria raiz e de volume de dados.
- R241-LV4 export_metadata. No mesmo handle dispensar apenas o segundo pedido de tipo para inserir, manter a autorização read_only_regular, o domínio e a versão completa antes e depois do digest. Verificar recusa, tipo, dono, modo, colisão, registro do mesmo objeto e chamadas em arquivo regular ou diretório. Não reutilizar metadados entre operações.
- R241-LV6 duplicate_names. A tabela sob FILES deve adquirir o nome guest de Inet exclusivamente na publicação. A cópia provisória do Arc não conta. Conferir faltas de vaga e de origem, limites, prioridade de recusa, flags, substituição inclusive por alias do mesmo socket, fechamento do último e ausência de alteração em outro recurso. A liberação do substituído continua fora da guarda.

A reversão é local a cada decisão. Divergência em recusa, propriedade, invalidação de identidade, máscaras ou efeitos ordenados impede aceitar o respectivo corte. Prova de contagem não mede throughput. Sem nova configuração ou exposição em Settings.

## Execução focal

Árvore 9d74936e → edec7810 sem mudança intermediária nos cinco arquivos verificados antes de Red. macOS 27.0 arm64, Python 3.11.6 e rustc 1.100.1 edição 2024 da campanha. Cada nome abaixo substitui NOME em uma única execução.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest tests.reconstrucao.linux_volume.LinuxVolume.test_NOME
```

IDs dos registros locais sob `run-20261229-`. Cada Red terminou em 1 por divergência do oráculo. Cada Green e Refactor terminou em 0 com exatamente um caso OK.

| Caso | NOME | Red | Green | Refactor |
|---|---|---|---|---|
| LV1 | policy_hits | 010828.vb57JJvK | 010906.OgOwG0Gc | 010929.3FR0Hm7M |
| LV2 | plain_path | 010831.Db9C1Oav | 010908.Y5qHipcS | 010931.jvqHWbvR |
| LV3 | descendant_range | 010831.WA54zMAW | 010909.UQq6YvQc | 010932.Hgy2z2t4 |
| LV4 | export_metadata | 010832.UfSAKZWx | 010910.F0VZ0D3Z | 010933.Tn5wAMRU |
| LV6 | duplicate_names | 010833.gFqgrInv | 010910.mXLAOeaL | 010934.srr9WnyP |

- LV1 usa require e declaração do cache reais com política de contagem, trace desligado. Vinte decisões quentes alternando leitura autorizada e escrita negada passaram de 20 para 0 alocações. Consulta de classe futura repetida duas vezes, ambas delegadas. LV2 usa plain e absolute reais com cwd sintético. Passou de 9 a 0 alocações no conjunto de três absolutos, incluindo raiz e byte não UTF-8. O contador System mede o binário do piloto.
- LV3 usa unowned_entry, by_path, has_path e guarda de ausência extraída de private_remove. Os iteradores instrumentados contaram 4104 candidatos antes e no máximo 4 depois sobre duas ausências com 2048 aliases e quatro vizinhos. Mede itens retornados pelo iterador, sem contar comparações internas da árvore, e não executa a remoção. A consulta nova aloca o prefixo terminado em barra uma vez quando há chaves. O caso vazio evita também essa alocação.
- LV4 mede chamadas de metadata com tipos inertes, incluindo a leitura de tipo de read_only_regular no dublê. Resultado arquivo/diretório (3,2) → (2,1). A política para AppSearch permanece negativa sem domínio. Alias, colisão, escrita, tipo inválido e bits especiais continuam recusados. Na colisão exata de export agora há materialização da chave para Entry, custo em caminho de erro.
- LV6 preserva duplicate, dup_record e dup_over reais. Um dublê de Socket conta nomes e última saída. Duas recusas por mínimo inválido deixavam o contador em 3 para 1 descritor. Agora fica 1. Também verificados EMFILE, EBADF, EINVAL, substituição entre aliases e por socket Unix, contagem do recurso alheio e término único. A retirada real de FILES e o shutdown host pertencem à integração. Não foram exercitados por este dublê.

Refactor explicitou por que o cache é local, qual metadado é reaproveitado, quando há nome e qual é o limite inferior da busca. A cauda posterior ao primeiro marcador de módulo de testes em cada arquivo permaneceu idêntica à base. Prefixos SHA-256 de volume, protected, unowned, private_directory e exports respectivamente `a8cbfdab4284`, `b8d8c6682cb8`, `66dba029db77`, `976eac4e3f4b`, `21b8ce94bf1c`. Nenhum Cargo, teste anterior, benchmark ou diferencial executado. Não foi alterada taxa de permissão ou ABI. No lote verificar com fixture própria que uma recusa de duplicação seguida do último fechamento acorda o leitor, com e sem um alias válido, sem tráfego externo. Conferir na referência o erro e a tabela de números. Acordar leitor no fechamento segue a política de interrupção deste runtime, não é inferência de comportamento universal do kernel.

## Plano do LV5

Em private_directory.rs:377–525, private_open e seu único chamado open_private_file resolvem o mesmo filho duas vezes e consultam repetidamente o registro de exportação imutável durante a abertura. R241-LV5 private_file deve contar resoluções e consultas por abertura de existente. Usar a concessão real por allowed e dublês de inode e integridade. Manter None sem concessão, modo/umask, rótulo, limite de 1024, vedação de escrita selada, verificação de leitura, O_EXCL, falha de tipo/modo/link/identidade antes de truncar e ordem CREATE/OPEN e OPEN/MODIFY. Só reutilizar o registro Android sob &mut self. Nunca substituir a consulta do inode host pelo registro projetado.

R241-LV5 `test_private_file`, mesma receita. Red `run-20261229-011142.tD9FyskQ` saiu 1 ao contar duas decisões de private_child e sete buscas no cadastro do mesmo filho para abrir um selado. Green `run-20261229-011153.1qo7UTXn` e Refactor `run-20261229-011209.wDtbJ15r` saíram 0 com um caso OK cada e uma decisão e uma busca. O instrumento envolve as chaves de get, contains_key e indexação e o argumento de private_child. Não conta buscas do pai, custo do host ou da verificação de conteúdo. No Refactor a projeção do pai usada para umask e capacidade passou a ser lida apenas ao criar. O piloto exercita os dois usos com uma árvore sintética e uma abertura host simulada. Repetida a verificação de caudas dos cinco arquivos sem divergência.
