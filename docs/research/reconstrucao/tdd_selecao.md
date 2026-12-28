# AET-247 · E38 e E39 · Seleção e inspeção

Abertura c09f370e e continuidade durante b9d3aa9d. Em 28/12/2026, macOS 27 arm64, Python 3.11.6 e rustc 1.100.1. O original local de container.rs foi preservado antes da edição sob evidência 165839.GBA5WN2z. O patch separado para a coordenação contém apenas as regiões originais 155 e 1221. Preserva o ajuste local em install_with_options na linha 1012 e exclui a publicação e a limpeza trabalhadas em paralelo.

## Garantias e custo

- `core/app/activity/visual/container.rs` usa located para validar e abrir a instalação uma vez. versioned_receipt recebe bytes e metadados do mesmo objeto privado, exige o pacote solicitado e devolve o manifesto com sua versão. A fachada receipt conserva o resultado anterior para os demais chamadores. stored_checked recebe por FnOnce a estratégia do consumidor. O caminho de vizinhos mantém o mapa somente leitura e a verificação de versão da base. O caminho de stored mantém a cópia. Cada um compara o SHA-256 da base com o do recibo uma vez.
- Antes da entrega, o seletor reabre o nome do recibo sob o descritor da instalação e compara dispositivo, inode, tamanho, links, modo, proprietário, ctime e mtime com precisão de nanossegundos. Custo adicional de uma abertura e consulta de metadados, sem segunda leitura de conteúdo. Nenhum cache por caminho ou entre tentativas. Não há garantia de exclusão de mudanças posteriores à reconferência. A resposta continua sem autoridade de execução. Assinatura, UID, autorização, abertura do conjunto de splits e validação de cada um ficam nas respectivas fronteiras. Não se atribui ao seletor da base a validação do conjunto.
- `subsystems/android/package/inspection/file.rs` reúne cinco leituras parciais em peek_manifest. A chamada escolhe parse ou parse_platform e preserva o limite do manifesto. Resolução de recursos continua condicional. Uma prévia bem-sucedida não valida o arquivo. Em inventory.rs a extração completa usa read_manifest sobre o ZIP validado, descontando do mesmo orçamento de recursos e código. native.rs mantém extração e faixas ELF. mod.rs reexporta a API e contém o orçamento. contents.rs inclui todos os quatro fontes na chave de regras, invalidando o veredicto anterior sem alterar a política de assinatura.
- Não há nova preferência de CLI ou Settings. Uma incompatibilidade requer reverter o seletor e a leitura versionada em conjunto, ou a divisão de inspection junto com as inclusões da chave. Nenhuma dessas reversões deve reescrever pacotes ou tocar a área de publicação.

## Provas focais

Substituir NOME por um único método da tabela. Logs com prefixo `run-20261228-`.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec python3 -B -m unittest -v tests.reconstrucao.selecao.Selection.NOME'
```

| Método | Red · saída 1 | Green · saída 0 | Refactor · saída 0 |
|---|---|---|---|
| test_receipt_replaced_during_hash | 165941.cXfvrmXV | 165958.bdBSgp3T | 170013.bmVIsmnx |
| test_manifest_reader_and_cache | 165943.Zr7JO4q7 e 170109.7OHVDE4m | 170119.4RfhcaJ1 | 170152.T2pnrozw |
| test_preview_is_not_archive_validation | 170041.n7IDpG28 | 170110.P8JYwP8z | 170152.XtADnxzI |

O piloto Python compila trechos Rust reais com rustc em diretórios descartáveis. Cada passagem selecionou um método novo. O tempo de unittest ficou entre 0,001 e 2 s com compilação quando aplicável. Não representa custo do runtime.

1. O piloto de identidade usa os dois seletores, receipt, located e same_version reais com transporte e hash instrumentados. A substituição atômica por outro inode com os mesmos cinco bytes durante o cálculo era aceita. Agora retorna InvalidData nos dois caminhos. Foram verificadas uma localização, uma leitura de recibo e uma chamada da estratégia de digest por tentativa, zero hashes para nome de recibo divergente e sucesso sem troca. O piloto não calcula SHA-256, não mede volume de APK e não exerce mmap real.
2. A inspeção estrutural encontrou cinco chamadas de peek. Após extração, uma passagem intermediária detectou que o primeiro include_bytes de RULES ainda apontava para o arquivo monolítico. A correção preservou a semente do digest e incluiu todos os novos arquivos.
3. O piloto usa o diretório ZIP real, CRC e entradas armazenadas sintéticas. O manifesto de sete bytes é lido com limite sete e recusado com seis. Outro nome duplicado no mesmo ZIP é recusado pela validação integral. A falha inicial ocorreu na exigência estrutural de isolamento. O piloto não analisa AXML, DEFLATE, APK assinado nem instalação real.

RTK resumiu Git e o índice orientou a investigação de usos. ctx_execute conferiu limites, produtores e consumidores. As provas usaram evidence-run sem filtragem. A compilação do produto, validação integrada de splits, concorrência real, bytes medidos e regressão seguem com a coordenação do lote.

## R247-CAT · Migração do catálogo

Em visual::resolve_locked_with_preverified a resolução com None relia as duas identidades e launcher-v1 quando o catálogo ainda não existia. As duas chamadas já tinham os bytes emprestados. Entry::resolve_with_digest recebe a fatia e só inspeciona o conteúdo no ramo de ausência. Preservados o digest separado do APK de runtime, a verificação de versão depois da leitura, o owner do volume e a recusa de registro inconsistente. Um APK pré-selecionado não autentica automaticamente o arquivo de runtime.

Executar python3 -B tests/reconstrucao/catalogo.py Catalog.test_missing_catalog_keeps_one_resolution pelo coletor. O piloto compila o trecho de chamada com rustc --edition 2024 e substitui o resolvedor por contador. Red 170154.3YOnvHJG, duas chamadas. Green 170215.f0M7WmfU e Refactor 170216.WXe9eGRf, uma. A assinatura da fixture acompanha a retirada da opção sem mudar a expectativa. Sem prova de tempo ou execução de APK.

A compilação 170311.OhI41fdQ detectou que a extração de inventory.rs introduziu dois nomes de imports no inicializador e repetiu o campo manifest. Removidos os campos indevidos e uma reexportação privada não usada. A biblioteca compilou novamente em 170348.BIhUrlw7, quando o controle independente P245-DIRECT chegou ao Red previsto, e o controle passou em 170431.T7DC2KMO. As provas isoladas de seleção não substituem a compilação.
