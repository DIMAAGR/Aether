# AET-241 · Leitura tar e distribuição GApps

Investigação sobre 40648878, plano antes do Red. A CLI `interfaces/cli/gapps.rs::inspect` abre o ZIP uma vez e visita todos os componentes. `Distribution::copy` é API de extração por destino, sem uso pelo inventário da CLI. A prova usa somente registros próprios em memória. Nenhum instalador, APK, configuração de Settings ou capacidade de execução nova.

## Decisões por operação

- `shared/codecs/tar.rs`. Manter `malformed`, `refused`, `escapes`, `truncated` e sua tradução em erro observável. `new` inicializa o orçamento local. `next_entry` consome registros de metadados e dados na ordem do arquivo, inclusive a contabilização no limite. `entry` já possui o nome mas o duplica mesmo em arquivos sem barra final. Transferir a alocação após validar e remover somente uma barra final. Manter `shared/codecs/entry_path.rs::unsafe_reason` também usado pelo ZIP, inclusive precedência das causas e recusa de componentes vazios.
- `header_name` cria até três strings antes de `entry`. `cut` isola o prefixo até NUL, `text` pode emprestar uma fatia UTF-8, `header_name` dimensionar o destino uma vez para ustar, `next_entry` entregar o vetor GNU já lido após truncar no NUL. `Pax::parse` deve copiar somente o valor selecionado, sem reter até 64 KiB de metadados por nome. `number` e `parse` conferem dígitos para rejeitar sinal e mantêm erros de estouro. Não alterar interpretação de registros ignorados ou limites numéricos.
- `content`, `metadata`, `skip`, `header`, `read`, `fill` e `check_sum` distinguem conteúdo, preenchimento, cabeçalho e fim real. Preservar a drenagem até EOF e validação do compressor envolvente. Evitar preparar 8 KiB de descarte quando não há nada a descartar, inclusive para diretórios. Não remover os dois blocos finais ou confundir um EOF prematuro com sucesso.
- `subsystems/android/package/gapps/mod.rs`. `GappsError::new`, `within`, `fmt` e `from` preservam classe e contexto. `Distribution::open` consulta o mesmo descritor duas vezes antes da leitura da tabela central. Obter uma única amostra inicial e dela extrair `Stamp::of`. `unchanged` precisa de uma amostra nova ao concluir a leitura. Manter o limite independente de `ZipFile::open`, validação de controles, identificação de APK e `unproven`. `properties`, `components` e `outside` emprestam dados.
- `walk` liga ZIP, limites lzip, tar, pasta exata, controle de tamanho e retorno ao mesmo arquivo. `inspect` faz o merge por componente, `inventory` mede bytes totais com saturação, faz merge global e informa progresso. `sha256` precisa dos bytes completos da distribuição. Não compartilhar leitura parcial. `copy` já conhece o conflito na segunda ocorrência mas copia o segundo conteúdo antes de recusá-lo. Recusar no nome sem tocar o segundo payload. O destino da primeira ocorrência continua descartável em qualquer erro, inclusive falhas posteriores. Um segundo destino que falharia deixa de ocultar o conflito.

## Plano de prova

R241-TAR1–4. Contar alocações nos cabeçalhos normais e ustar, GNU e pax. Medir preparação do descarte sem bytes, verificar avanço com leitura parcial, soma inválida, links, truncamento e caminho inseguro. No adaptador, contar observações de metadata antes do ZIP e medir leituras e escritas se houver duplicata. Instrumentação apenas em pilotos. Reverter a operação se houver alteração na ordem das entradas, permissões, limites ou aceitação de dados malformados. Não inferir custo efetivo do preenchimento de pilha em release.
## Provas focais

28/12/2026, macOS 27 arm64, rustc 1.100.1, Python 3.11.6. `python3 -B -m unittest tests.reconstrucao.tar_reader.CLASSE.test_NOME`, um processo com evidence-run por linha, prefixo `run-20261228-`. Red saiu com 1, demais com zero.

| Classe e nome | Red | Green | Refactor | Observação |
|---|---|---|---|---|
| TarReaderTests names | 230854.j8hkX2xd | 230922.u5dXDUKY | 230943.3vvyKJq1 | Alocações normais, ustar, GNU e pax de 2,4,3,3 para 1,1,1,2. Mantidas recusas de links, caminho, diretório com barra dupla e esparso. |
| TarReaderTests skip | 230857.rpytp86C | 230924.Kd9FuI5q | 230945.vfzlLIHb | Preparações do descarte de 5 para 2 com diretório, arquivo lido em parte, arquivo ignorado e EOF repetido. Recusa de truncamento e checksum inválido. |
| DistributionTests copy | 230858.1VAktVlM | 230925.V95w4iOG | 230946.iok6LjoA | Em dois nomes iguais com o mesmo conteúdo o destino recebia 10 bytes, agora recebe 5. Também recusado conteúdo distinto. O resultado continua Conflict e o chamador deve descartar a saída. |
| DistributionTests stamp | 230858.kekzCaTp | 230925.qtrkyraX | 230947.74IUxyS3 | Consultas iniciais de metadados de 2 para 1, diretório rejeitado. |

O tar usa a implementação real e os limites originais. O adaptador usa a operação pública de cópia com visitante controlado e mede apenas a parte anterior à abertura do ZIP com arquivo temporário. Não mede latência, integridade de distribuição real nem redução de leituras do compressor. Os dois blocos finais, orçamento de registros e nova observação da versão continuam necessários.
