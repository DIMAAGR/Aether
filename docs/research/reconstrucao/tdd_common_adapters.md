# AET-252 · Adaptadores comuns de respostas, sondas e controle

## Plano anterior ao corte

Base `74d13878`, quatro pendências de [comparação](tdd_copy_audit.md). Os pilotos `tests.reconstrucao.common_adapters.CommonAdapters` usam `selecao.pilot` em diretório privado, extraem os mesmos corpos antes e depois e contam em cópia as entradas no mecanismo único. Red esperado por ausência do vínculo (ou por nova alocação na exceção), sem presumir falha funcional dos caminhos históricos. O contador de alocações frescas exclui crescimento por realloc. Nenhum convidado, descritor de usuário, Binder ou dispositivo real.

* R252-COPY4 `test_policy_status`. `linux/mod.rs` e `linux/descriptors/protected.rs` exigem políticas diferentes de `binder/domain/connection.rs`. Conservar autoridade local e principal remoto em `context_transport/endpoint.rs`. Em `client.rs` manter requisições distintas de require_manager_policy e require_verity_policy. Compartilhar apenas o callback do exchange sob a trava já existente. Exercitar todos os status u8, uma troca de um byte, 0 aceito, 2 negado, demais Other e erro de transporte anterior ao callback. A distinção importa para exchange_with_file que encerra o canal em entrega ambígua. Não incluir watch_display, receive ou compute_access.
* R252-COPY2 `test_service_reply`. Após reply_flags e session_client em `authority/transport.rs::answer_with_file`, somente LOCALE e UI_MODE fora de PING e INTERFACE chamam answer_locales ou answer_ui_mode. Conservar a validação no serviço, incluindo pacote, usuário e escrita de preferências em language.rs e finish tardio em ui_mode.rs. Um enquadrador síncrono no transporte, com escritor emprestado exatamente uma vez e etiqueta literal de cada serviço. Exigir bytes de sucesso e exceção após escrita parcial, Unicode, alinhamento, zero final, offsets vazios e log exato. Writer em binder/wire.rs contém somente bytes. Reutilizar sua capacidade após descartar o comprimento, sem prometer apagar fisicamente memória.
* R252-COPY5 `test_probe_invocation`. Além de probe e measure_original_prefix, bootstrap_worker em `core/app/worker/mod.rs` monta a mesma Invocation temporária. Centralizar a composição, preservar assinaturas unsafe, sequência dos argumentos emprestados, ambiente, quatro páginas, cwd e perfis Tls, Original e LinuxWorker com os dois estados de trace. O destino de teste é um substituto de admission::probe_impl. Verificar propagação de falha de resolução sem transferir execução, exatamente uma chamada e ausência de cópia dos argumentos. A admissão efetiva continua distinguindo adaptação TLS, identidade e intérprete. Excluir launch_worker_with_trace por seus argv, cwd e 64 páginas próprios.
* R252-COPY6 `test_control_byte`. `activity/bootstrap.rs` usa app_worker::wait_for_activity antes do linker. `visual/neighbors/connection.rs::greet` espera ATTENDED antes de transmitir o nome e WELCOME depois dos descritores. Manter a posse nos chamadores, sem compartilhar protocolo ou ampliar acesso. Helper privado no ancestral activity, entrada genérica Read. Medir uma leitura unitária por confirmação sem consumir sufixo, erro de byte inválido, EOF, interrupção com repetição por read_exact e falha de transporte. Nenhuma nova espera ou política de retry.

Reverter separadamente os corpos de cada grupo com seu auxiliar se houver divergência. Manter os oráculos de serviço, admissão e protocolo já existentes. A contagem de entradas e alocações não equivale a uma medição de latência.

## Execução e diagnóstico

Em macOS 27.0, Python 3.11.6 e rustc 1.100.1, executar da raiz, um método por vez, com `~/.local/share/aether-context-tools/bin/evidence-run nice -n 15 python3 -B -m unittest tests.reconstrucao.common_adapters.CommonAdapters.MÉTODO`. Recibos de 29/12/2026 sob `~/.local/share/aether-context-tools/logs/run-20261229-` com os sufixos a seguir. Red individual retornou 1 em cada linha e Green e Refactor individuais retornaram 0.

| ID | Método | Red | Green | Refactor |
|---|---|---|---|---|
| R252-COPY4 | test_policy_status | 055314.vLWfZ9vc | 055401.fX3VBRkS | 055420.Ul4UUqXj |
| R252-COPY2 | test_service_reply | 055318.bb1rvVPq | 055404.0ArKxyqZ | 055425.92IA3x1c |
| R252-COPY5 | test_probe_invocation | 055319.bZ9rSmkk | 055406.5oLcXRFt | 055426.ETS7pa4K |
| R252-COPY6 | test_control_byte | 055320.58bwhZS6 | 055407.K2KYpsuk | 055427.BKBJoJep |

* COPY4 passou de 0 para 512 delegações a `client.rs:6 policy_status`. Os chamadores em 47 e 108 enviaram respectivamente 3 e 23. Das 1.024 trocas simuladas, 512 falharam com TimedOut antes da tradução. Nenhuma alocação fresca no trecho. A leitura sob lock, encerramento em erro e a autoridade do servidor permaneceram no código existente. O piloto não exercita a trava ou um servidor.
* COPY2 reduziu de 14 para 12 as alocações frescas em seis respostas, incluindo o motivo sintético em String e com destino do log pré-alocado. Cada método em `language.rs:31` e `ui_mode.rs:36` percorreu `transport.rs:3 service_reply` três vezes. A resposta parcial de 12 bytes reaproveitou a alocação pequena. A de 65.536 bytes perdeu a alocação antes de escrever a exceção. A capacidade final das exceções no piloto ficou até 64 bytes, também no Red. O limite de 16 restringe a capacidade anterior reutilizável para comportar status e resultado escalar, sem limitar o motivo serializado. Uma exceção longa ainda cresce de acordo com a mensagem. A prova usa i32 e string de Writer reais, serviço e construtor de Parcel inertes. Mede bytes e offsets entregues, sem simular transferência de arquivos.
* COPY5 passou de 0 para 8 entradas em `worker/mod.rs:23 probe_entry`, oito resoluções, quatro sucessos sem alocações frescas e quatro erros propagados com saída intacta. Chamadores em 56, 71 e 87 conservam contratos unsafe e arrays locais por chamada. O aviso de private_interfaces no Red era da visibilidade do dublê Strategy, ajustada sem mudar o oráculo. Sem medição de alocação no ramo de erro com erro encaixotado.
* COPY6 passou de 0 para 10 entradas em `activity/mod.rs:30 expect_control_byte`, privativo aos descendentes de activity. `app_worker.rs:58` e `visual/neighbors/connection.rs:126` mantiveram os dez resultados, 12 chamadas de leitura unitária contando duas interrupções, zero alocações frescas.

Refactor explicitou o teto de capacidade e o motivo para conservar as recusas completas, o consumo unitário e a separação do perfil LinuxWorker. Os quatro pilotos repetidos tiveram os mesmos resultados. As medições cobrem operações lógicas locais e não comprovam inlining, ganho temporal, ABI integrada, despacho real ou execução dos chamadores externos. Nenhuma mudança em congelados ou nos índices históricos. O controle integrado de compilação fica com a coordenação.

## AET-242 · Desenho antes da implementação

`tools/architecture/duplicates.py` deve ler apenas a imagem preparada pelo Git, reunir os quatro arquivos históricos com digest fixado, recalcular os agrupamentos desses corpos e, sob pedido, comparar contra o índice com as dez gramáticas exatas. Sem atualizar o histórico. Separar modo histórico (stdlib) e leitura de fontes com dependências públicas externas. Falhar explicitamente se faltar gramática ou a calibração de fontes idênticas divergir. Propor linhagem conservadora por símbolo no caminho original e nos descendentes de um módulo redistribuído, sem escolher por proximidade de linha. Distinguir relatório de correspondências de validação funcional, que continua responsabilidade dos donos. Preservar todos os grupos novos e as supressões estruturais.

Os seletores `tests.reconstrucao.copy_audit.CopyAudit` em Python exercitam os três controles anteriores. Red inicial por ausência da ferramenta, depois executar cada seletor isolado. A conferência no índice depende da versão dos blobs preparada pelo coordenador.

## AET-242 · Ferramenta e reprodução

O script versionável em [duplicates.py](../../../tools/architecture/duplicates.py) substitui a dependência do programa privado usado na primeira medição. Não escreve TSV, checkout ou índice. Captura o mapa de IDs de objetos de `consumers.Staged`, inclusive para os quatro TSV fixados por SHA-256. `--history` exige a mesma cardinalidade e o mesmo multiconjunto de membros em cada chave reconstruída, preservando os IDs de grupos, donos, decisões e oráculos. Saída JSON em stdout. `--compare` também confere os corpos dos arquivos com conteúdo histórico idêntico nos dois sentidos, incluindo nomes, intervalos, erros, contagem de folhas e as duas assinaturas. O índice Git é a unidade de comparação. Executar após preparar os arquivos pretendidos, sem presumir que modificações de checkout ou arquivos novos ainda não adicionados estejam na leitura.

Comandos independentes a partir da raiz, em Python 3.11.6 no macOS 27.0. A ferramenta não instala pacotes. Para as duas últimas chamadas indicar em `PARSERS` o diretório externo com as distribuições públicas e seus metadados, ou usar diretamente um ambiente que as contenha. Um arquivo externo de script não é necessário.

```sh
RUN="$HOME/.local/share/aether-context-tools/bin/evidence-run"
"$RUN" nice -n 15 python3 -B tools/architecture/duplicates.py --history
"$RUN" nice -n 15 python3 -B -m unittest tests.reconstrucao.copy_audit.CopyAudit.test_normalization
"$RUN" nice -n 15 python3 -B -m unittest tests.reconstrucao.copy_audit.CopyAudit.test_membership
"$RUN" nice -n 15 python3 -B -m unittest tests.reconstrucao.copy_audit.CopyAudit.test_drift
"$RUN" env PYTHONPATH="$PARSERS" nice -n 15 python3 -B tools/architecture/duplicates.py --parser-check
"$RUN" env PYTHONPATH="$PARSERS" nice -n 15 python3 -B tools/architecture/duplicates.py --compare
```

Versões exatas de `tree-sitter==0.27.0` e de cada distribuição `tree-sitter-<gramática>` conforme `GRAMMARS` em duplicates.py. Rust 0.24.2, Python 0.25.0, Bash 0.25.1, Java 0.23.5, C 0.24.2, cpp 0.23.4, Swift 0.7.6, objc 3.0.2, JavaScript 0.25.0 e Dart 0.1.0. Os três pilotos usam só stdlib e código versionado. O controle de integração `--parser-check` carrega os dez parsers, compara um par Rust com identificadores e números diferentes e exige marca de erro num corpo malformado. Na comparação, dependência ausente ou divergente, assinatura ambígua observável ou falta de paridade tornam a execução inválida. A saída bem-sucedida indica integridade da leitura, sem aprovar migração ou autorizar fechamento por queda de contagem.

### Resultados de 29/12/2026

Recibos locais `run-20261229-` seguidos dos IDs abaixo. Red por import ausente (código 1), Green e Refactor por seletor único (código 0).

| Caso | Red | Green | Refactor |
|---|---|---|---|
| COPY1 test_normalization | 055918.smQI6RAH | 060049.QPeHzQfh | 060148.5EpR366E |
| COPY2 test_membership | 055859.sH3W9WXy | 060036.4mtRdg0r | 060149.0VNwqaNV |
| COPY3 test_drift | 055900.D5XoRaL1 | 060050.EKaIZy2q | 060149.W2RXlBX8 |

O primeiro desenho COPY1 exigia parser externo (Red 055859.5x19PMqX), convertido em tokens de fixture para cadastro padrão. Na primeira montagem, 060035.FYijLr89 e 060037.xAMRHh3o detectaram 46 folhas onde se esperava 45. Retirado o literal extra da fixture, mantido o limite 44/45. Em 060036.ogFGwqql uma simulação de mudança de tamanho preservava impossível hash textual idêntico. Corrigida a entrada sintética para que o hash mude junto, preservando a recusa de colisões. A primeira calibração real 060050.DFU0DjDh detectou no símbolo longo de `tests/differential/m03.rs:67–102` a truncagem de nome do antigo gerador. A base publicada já registra o nome completo. Corrigida a leitura, sem remover a comparação de nomes. Green integrado 060102.wqwj1z1T. Refactor reaproveitou agrupamento histórico e criou índice por nome durante o próprio agrupamento, evitando percorrer todos os corpos por consumidor.

* Histórico 060150.I4UuClb9 reconstituiu os 62 grupos e 15.198 corpos, incluindo 53 com erro. Parser externo 060150.GfV98Xf7 passou. Controle negativo sem pacotes 060151.XMeZ4Yev encerrou com 1 e indicou falta de tree-sitter 0.27.0.
* Comparação 060151.HhoUOX09, amostra `1aa013d7cb3ee23b31c47206afd6f572fd87957897242b1e731c99a507df96ca`, na consolidação de `33b766c6`. São 2.313 arquivos e 17.738 corpos, 55 excluídos. Paridade bidirecional exata de 7.381 corpos em 1.232 arquivos intactos. Agora 19 grupos T com 43 posições e 32 E com 72, mais 18 supressões estruturais. Das 62 chaves antigas, 44 permanecem agrupadas, uma tem corpo único e 17 ficaram ausentes. Sete E novos, quatro em controles Python e três Rust nos pares name, alloc/alloc_zeroed e list descritos acima. A inspeção desses novos contratos continua separada.
* Nenhum dos 17 candidatos manteve um grupo pela antiga chave. A única ocorrência E57 em `core/app/activity/mod.rs:30 expect_control_byte` é o destino da leitura de confirmação, coerente com [os pilotos dos quatro adaptadores](tdd_common_adapters.md). Onze grupos apresentam todos os símbolos correspondentes abaixo de 45 folhas, inclusive E34 e E46 que mudaram desde a primeira leitura. Seis permanecem sem resolução unívoca por nome e caminho. T10 e T20 envolvem reexportação ou aliases, T17 tem fmt homônimo, E29 e E55 dependem de macro, E58 tem múltiplos launch. Manter a conferência por chamada indicada anteriormente.

`signature` relata o corpo por conteúdo independentemente do endereço. `lineage` busca o símbolo no mesmo caminho ou em filhos do módulo de mesmo nome. `possible-successor` exige convergência de todos os candidatos únicos e `partial` indica divergência entre eles. Homônimos, símbolos movidos para fora desse recorte e erros de análise podem exigir inspeção manual. A assinatura publicada só preserva 96 bits. A comparação atual rejeita divergências de hash completo com prefixo coincidente entre corpos observados, mas não pode provar igualdade byte a byte de um corpo histórico já ausente. A ferramenta não expande macros nem resolve identidades semânticas ou custos de execução.
