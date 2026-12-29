# AET-247 · Registros da instalação e fronteiras de integração

Levantamento em 400d877a. Plano complementar a [parcelas_package_d204](parcelas_package_d204.md), [PKS](tdd_package_settings.md) e [integrações](revisao_android_libraries.md). Somente redistribuir implementações. Evitar reprocessamento dos registros, preservar alcance privado, feature keystore de settings, API e ordem de leitura. Sem intervenção na política, identidade, verificador, material de assinatura, dependências ou testes de referência.

## Mapa de responsabilidade e controles anteriores ao corte

- AND-705, settings.rs. framework_time lê a imagem. core_shell e installation/from_records limitam a projeção de identidade a um registro coerente. recorded e validate_code_path conservam rejeição de versão e caminho antes do consumo por entry. Em identity.rs manter essas operações e o vínculo de PackageRecords::read/from_rows ao documento imutável. listing.rs recebe list, package_list sob teste, system_se_info e system_row. A lista aplica as regras da imagem e o grupo de usuário. restrictions.rs abriga data_inodes, package_state/state, time, shell_installed e user_state. on_component_use permanece entrada do módulo, consumindo user_state e delegando a retirada dos dois campos ao dono ABX. Não estender o empréstimo dos registros para além da operação sobre o volume.
- AND-708, settings/initial.rs. image.rs agrupa ImageApk::parse, provided_java_library_names/name, image_entry, allocate, image_permissions e scan. A imagem é lida antes da composição do aplicativo. libraries.rs agrupa guest_abi, select_libraries e acesso aos componentes nativos da aplicação. Manter na fachada os adaptadores congelados app_abi, copied_libraries e seus dois testes. certificates.rs conserva certificate_metadata e check_external_certificate e liga Application::new/authenticated a with_signing. publication.rs recebe Product::files/updated, Scan::fresh_document/document e as projeções do pacote. Verificar a cardinalidade dos pares de inodes antes da publicação. A leitura do ABX emitido por files precisa continuar única e compartilhada por state e list. updated conserva domínio e consulta a instalação anterior. As implementações de stamp e compare_installation continuam acessíveis nos contextos anteriores.
- AND-709, settings/signing.rs. authentication.rs mantém info/check, admitted, authenticated, variantes com digest e caminhos de informações de pacote e plataforma. metadata.rs mantém take, word, prefix, field, metadata, single, for_device, one e proof_of_rotation no lado de leitura. keys.rs contém as operações install, package, signatures, certificate e finish de Tables. Os tipos de registro não ganham visibilidade fora da autoridade original. Preservar invólucro de compare_signing e testes na fachada.
- AND-712, signature.rs. signers.rs recebe conversões de status e representação de Scheme, installed e consultas same, has, allow, may_update, shares e serves. verifier.rs conserva who, diagnóstico, conversões de erro, drop, verifier, diagnose_file, verify_bytes, variantes com digest ou arquivo, caminhos de storage, verify_snapshot_cached, hex_digest e parse_verified. cache.rs contém ambas as versões de cache_dir, open_cache_dir, format_cache_entry, read_cached e write_cached. A invocação externa e o descarte continuam com o proprietário do verificador. A passagem para um filho exige ajustar exatamente um nível do caminho de VerifyApk.java. Não reinterpretar ou executar protocolo externo neste recorte.

## Matriz prevista

R247-REC1–6, classe tests.reconstrucao.package_records.PackageRecords, métodos test_settings, test_initial, test_signing, test_signature, test_restrictions e test_paths. Exigir localização única, assinaturas e corpos completos desde fn, preservação das caudas de testes e testes intercalados. A única normalização prevista dentro de corpo é o nível do include, validado separadamente. O controle de restrições usa pares sintéticos de inodes válidos, ausentes, conflitantes ou truncados e tempo inválido. REC6 resolve o caminho sem ler qualquer APK. Montagens de campanha afetadas em package_settings.py e metadata.py, controles PKS e STAT com expectativas inalteradas. Não inferir prova funcional de assinatura de uma conferência de estrutura. Reversão por conjunto de fachada, filhos e montagem. Cargo integrado a cargo da coordenação.

### Antes da implementação

Os seis nomes novos falharam no ponto previsto em 400d877a. REC1–4 encontraram as quatro origens ainda monolíticas. REC5–6 sinalizaram ausência dos donos específicos. Nenhuma falha de montagem ou de compilação contou como Red. A verificação de equipamento apontou 41% de memória disponível e 2,5 GiB livres antes da sequência, sem Cargo. Com S no formato tests.reconstrucao.package_records.PackageRecords.test_settings, cada ID usa separadamente o comando abaixo.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1";shift;exec "$@"' sh "$(umask)" nice -n 15 python3 -B -m unittest "$S"
```

|ID|Método|Red, recibo run-20261229- com saída 1|
|---|---|---|
|R247-REC1|test_settings|040006.gtb26vxK|
|R247-REC2|test_initial|040006.foXyUzYl|
|R247-REC3|test_signing|040006.ZlXY4sVt|
|R247-REC4|test_signature|040006.ctY03VBa|
|R247-REC5|test_restrictions|040006.1VADcEaR|
|R247-REC6|test_paths|040006.wtVkZktn|

A prova de REC2 também fixa separadamente os intervalos 153–169, 199–254, 419–426 e 837–979 de initial.rs. Esses quatro blocos ficam no módulo lógico original. Uma checagem que só comparasse o mod tests final não cobriria os dois testes intercalados. A montagem PKS usa os adaptadores da versão real e os corpos de ABI e publicação. STAT lê o próprio guarda da função verifier e para antes da leitura do JAR. Preservar PKS5 sobre domains sem alterações.

### Implementação e evidência

Corte em 08e473cb após confirmar ausência de diferença nas quatro origens e duas montagens em relação a 400d877a. Dezessete destinos nas quatro fachadas previstas. Os tipos compartilhados ficam nas fachadas para que os filhos operem sobre o mesmo estado. Os métodos entre irmãos ficaram limitados ao ancestral que já os consumia. As declarações de domínio, entry e version não mudaram de arquivo. A função inicial de restrictions continuou em initial/mod.rs, com a referência original ao dono dos nomes de pacote e chamada por publication.rs. A montagem de PKS passou a recuperar as quatro projeções a partir das suas origens reais e a combinar os seletores nativos com os adaptadores intercalados originais. STAT troca exclusivamente o caminho do arquivo.

Os focais de Green e Refactor tiveram saída 0. O Refactor ordenou as importações e reexportações dos quatro módulos. Em cada invocação separada a guarda operacional exigiu ausência de Cargo ativo, mais de 25% de memória livre e mais de 2 GiB disponíveis. macOS 27.0, rustc 1.100.1, edição 2024 e Python 3.11.6. Mesmo prefixo de recibo bruto do Red.

|Caso|Green|Refactor|
|---|---|---|
|R247-REC1|040340.yBKmJbZz|040441.FLgSQbtr|
|R247-REC2|040340.1YTYpZSz|040441.25v0Bh9K|
|R247-REC3|040340.W2hm4wA4|040441.UE7DXoFr|
|R247-REC4|040340.TEK1kv1T|040441.xQPtkvbk|
|R247-REC5|040340.JFdzpI6r|040441.Ye9Ldlyu|
|R247-REC6|040343.T3PytnOX|040442.lgpEeoeN|
|R247-PKS1|040343.fZRZYfpI|040443.6fL7jb3n|
|R247-PKS2|040343.2FTuzoIm|040443.AISttmOa|
|R247-PKS3|040344.xzC0fFHu|040443.wWzb9v9I|
|R247-PKS4|040345.Huo3nsS9|040444.U8v5chuS|
|R247-PKS6|040345.17dYwZMt|040445.FLu4QiJf|
|R247-STAT|040346.s4hEy1QU|040445.Amb3ilLa|

Nos quatro grupos os pilotos encontraram respectivamente 19, 33, 25 e 29 intervalos de função conforme os padrões da origem, comparando-os por impressão conjunta a partir de fn. A verificação das caudas originais também foi repetida por igualdade direta. O caminho de Java resolve o mesmo arquivo sem invocá-lo. Os prefixos das oito origens locais correspondem ao [levantamento](parcelas_package_d204.md). A distribuição não muda a ordem das verificações ou do acesso a arquivos. Nenhuma alegação de redução de latência por essa separação.

rustfmt --edition 2024 --config skip_children=true --check nos dezessete destinos saiu 1 em 040400.bSCKBnJm, 040419.FwpVhwUC e 040440.mrrUBWbt. Depois de ordenar os imports restam cinco sugestões no legado congelado, quatro em expressões preservadas e quatro que quebrariam as assinaturas de read, guest_abi, package e read_cached após ajuste de visibilidade. Mantive os bytes desde fn e os blocos congelados. As provas de extração não cobrem resolução integral de tipos e cfg de todos os filhos, que exige a compilação conjunta pela coordenação. Não houve Cargo, boot, execução de verificador, exercício de dados de assinatura nem regressão geral nesta unidade.

A investigação usou escopo exato da árvore com Context Mode, ctx_execute para inventário, comparação de corpos, caminhos e recibos e daily/RTK para estado e revisão. Evidência bruta preservada fora da árvore. Sincronização, quadro, seleção de casos e diário permanecem no lote coordenado.
