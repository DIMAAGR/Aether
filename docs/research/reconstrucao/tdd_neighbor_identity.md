# AET-247 · Procedência do manifesto de um vizinho

Plano antes do Red. [Revisão de visibilidade](revisao_visibilidade_vizinhos.md). N designa `src/core/app/activity/visual/neighbors.rs` e C, `container.rs` na mesma pasta. A árvore avançará após a onda de observação do catálogo. Conferir hashes e métodos alterados antes de intervir. Separar totalmente do corpo de install_with_options do mantenedor.

## Hipótese e decisões

1. N Shared::owner_of lê indícios de um arquivo sem conferir hash. Identificar candidatos somente pelo nome de instalação que também consta do XML lido. Não reutilizar uma declaração preliminar no resultado autorizado. A busca por autoridade continua sujeita à validação final em provider. Se o booleano de resolução sair de State::listed, manter o contrato de `package::unverified_manifest_for_providers` para outros consumidores.
2. N Shared::app com runtime precisa de um só objeto para o digest, assinatura, manifesto, componentes e dados opcionais de certificado. O leitor de manifesto de `android/package/inspection/file.rs`:139–143 já inclui resolução de recursos. Ler o manifesto após conferir que há um único signatário. Conservar o fallback opcional de SigningInfo e rejeitar divergência do nome solicitado com o package do manifesto real. Na rota sem runtime, aplicar o mesmo confronto antes de publicar Known. Manter admissão de metadados sem launcher, preflight, número de signatários e restrição de ativação.
3. Abertura comprovada em C:1245–1255, 1361–1378 antes desta onda. with_receipt fixa diretório, lê versão do recibo e reconfere a entrada após o callback. apk_parent abre descendentes, stream_base confere tipo, UID, modo 0600, nlink e limite por open_private_object, calcula o digest no FD, confere versão e compara com o recibo. A versão aferida no início deve sobreviver até a leitura do manifesto. Propor terceiro elemento privado em stream_base com os metadados já obtidos. Um novo leitor privado inspect_stored_base executará o callback dentro de with_receipt e repetirá same_version no FD após consumo. Uma versão capturada só no chamador deixa lacuna entre hash e consumo. Não reabrir o nome do APK para obter o XML.
4. O cache do verificador pode responder sem ler o APK em `android/package/signature.rs`:286–311. Na falta de cache, try_clone e seek compartilham posição, sem garantia de offset final. O leitor ZIP deve operar pela entrada e o piloto usará leitura posicional. A rotina verify_snapshot_cached:443–504 confronta o retorno do verificador com o digest por parse_verified. Em `settings/signing.rs`:107–123 a consulta do certificado confere digest, lê o bloco e cruza assinatura. Não confundir falha opcional de apresentação de certificado com autorização de manifesto incorreto.
5. Manter API de stored_file_and_digest para declared_by e pilotos. check_stored e verify_admitted descartam o retorno de stream_base. Os extratores custo_container.py e admitted_read.py incluem stream_base e conferem o uso de open_private_object antes do hash e de same_version depois. Não introduzir dependência nova nesses métodos sem revisar as extrações. Não mover a leitura de XML para dentro do lock de known. Conservar acerto quente sem nova leitura. Não alterar Watch, changed_packages, semântica de ausência ou política de UID.

## Casos propostos

Prefixo `tests.reconstrucao.neighbor_identity.NeighborIdentity.`. Extrair métodos de produção de N e C e os validadores de objeto e versão de arquivos privados. Fixture em temporário privado. Usar dados sintéticos distintos para candidato e manifesto consumido. Contar leituras de recibo, hashes, verificações e parses. Fazer trocas determinísticas dentro das leituras. Testar nome divergente de instalação, troca atômica do recibo, modificação do arquivo e manifesto preliminar de outro pacote. Sem APK pessoal, verificador de produção ou lançamento de aplicação.

| ID | Seletor | Controle |
| --- | --- | --- |
| R247-NI1 | test_verified_manifest | Manifesto preliminar de versão anterior com e sem resolução. Um parse verificado, um hash e um acerto sem novas leituras. Assinatura recusada não permite publicação. |
| R247-NI2 | test_package_identity | Nome de pacote divergente, com runtime e só metadados. Rejeitar antes de popular known. Manter app válido só de metadados. |
| R247-NI3 | test_mutation | Injetar troca do recibo e alteração do APK durante consumo do manifesto, depois da conferência original. Invalidar e permitir consulta válida seguinte. |
| R247-NI4 | test_provider_hint | Entrada preliminar cujo XML declara outro nome não pode selecionar a instalação errada. Candidato de nome correto segue disponível. |

A prova focal cobre composição e procedência. Não mede a criptografia, leitura ZIP real, tratamento de SIGBUS em mapeamento truncado, troca integral do diretório ou publicação concorrente após invalidação. A fronteira fixa o diretório durante a operação. Não afirma que o nome do diretório ainda o designará depois. Reversão local ao leitor e ao cache de candidatos.

## Resultado e evidência

O Red usou os arquivos da onda incorporada em 493f1283 com o ajuste local do mantenedor intacto em C. SHA-256 de N 4392795b62a7b5342ef59d7474ed2d438d6392e34283d1abc65df7a61ca92ec6 e C 1c035c2b69590645f65b48da5f0d868056bc962b44180b1f293ef05dd3c08483 antes da edição. O primeiro caso revelou que o resultado continha o manifesto preliminar. O controle de origem em NI1 cobre ambos os valores do antigo booleano de resolução. A API de extração permanece conforme o piloto selecao.py, com compilação isolada em temporário. macOS 27.0 arm64, rustc 1.100.1 (20ddd0171), Python 3.11.6. Execuções individuais por etapa.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.neighbor_identity.NeighborIdentity.test_verified_manifest'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.neighbor_identity.NeighborIdentity.test_package_identity'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.neighbor_identity.NeighborIdentity.test_mutation'
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.neighbor_identity.NeighborIdentity.test_provider_hint'
```

Evidências locais de prefixo `run-20261228-`, exatamente um unittest por execução.

| ID | Red, saída 1 | Motivo | Green, saída 0 | Refactor, saída 0 |
| --- | --- | --- | --- | --- |
| NI1 | 211738.859xNoAu | hint chegou ao resultado verificado | 211818.grBCS93A | 211836.EDb2WLJB |
| NI2 | 211745.dpasxJQI | Faltou InvalidData para nome divergente | 211820.fFrR6Nv6 | 211838.hKXO2lf8 |
| NI3 | 211745.CmXJ9cjs | Faltou InvalidData após mutação | 211821.wNtEHi91 | 211839.nnyDYrE6 |
| NI4 | 211746.pQ0v3kEa | Candidato de outro nome selecionado | 211821.VI1rb0KY | 211839.s4dpyDTJ |

**Green.** N:83 removeu o estado de resolução de listed. N:860 owner_of limita a indicação ao XML que concorda com o nome da instalação. N:260 Shared::app usa um manifesto independente da triagem. C:1371 inspect_stored_base chama o leitor com a versão inicial ainda disponível e antes da conferência final em with_receipt. C:1385 stream_base devolve o metadado prévio, sem outro hash. C:1361 stored_file_and_digest conserva a assinatura e a saída de declared_by. Os extratores existentes foram conferidos por leitura, sem executar os casos antigos.

**Refactor.** A validação local de nome nas duas rotas passou para antes do trabalho opcional de apresentação da assinatura. Na rota sem runtime ela também antecede o filtro de incompatibilidades. Os controles positivos de NI1 contaram uma leitura instrumentada de recibo, um hash sintético, uma verificação e um parse definitivo em cada inicialização. Foram zero chamadas adicionais às quatro fronteiras no acerto de known. NI3 realizou mutação de tamanho no arquivo aberto e substituição por rename de recibo com conteúdo idêntico. A primeira tentativa em cada caso não registrou identidade e a próxima leitura estável funcionou.

Fontes finais de N e C no fim do piloto com SHA-256 e35cd98583b74fe2fba01d99955a0c0b9be343874ac629d3b4dd1583debc0ec7 e de70e1176f85e64777596161384a6aa0323c3f5062a69ef9adcc694ba7edf5d9. Os módulos de testes finais permanecem idênticos aos de 493f1283. A diferença anterior a stored_file_and_digest na comparação de C com esse commit é apenas a edição preexistente em 1019. Consultas por fonte no índice local, processamento de provas e integridade com ctx_execute e resumos por RTK/daily. Sem indexação paralela, Cargo do produto ou suíte legada. A remoção dos reexports que deixaram de ter consumidor em package e package/inspection foi indicada à coordenação do lote.

## R247-NI5 · Plano antes do Red

Na leitura seguinte ao corte de identidade, owner_of só usa o manifesto, descartando o segundo componente de unverified_manifest_for_providers. A busca por chamadas Rust em src confirmou um só consumidor da dica. Em manifest.rs:421–437 has_component_references usa o próximo resultado de component_references. Apesar de receber empréstimos mutáveis, os iteradores em 356–383 e o filtro values apenas percorrem e filtram atributos, sem alteração de valores. Remover essa chamada na triagem sem referências de provedor preserva o manifesto. A consulta integral por unverified_manifest precisa manter needs_resources, inclusive para serviço e metadados. O contrato de resolução do provedor permanece restrito a referências de authorities ou enabled. Não alterar manifest.rs.

O seletor `tests.reconstrucao.neighbor_identity.NeighborIdentity.test_provider_scan` exercita o código atual de inspection/file.rs para ambos os leitores e extrai os predicados e iteradores de manifest.rs com contadores de entrada. Fixtures sintéticas selecionadas pelo tamanho de um arquivo privado cobrem atributo simples, serviço, metadado de aplicação, autoridade referenciada, enabled referenciado e falha na tabela. Para a dica exigir uma consulta específica, zero globais e acesso à tabela apenas se necessário. Para o controle integral, o dublê de needs_resources delega ao predicado global real e a tabela atende também serviço e metadado. O piloto não interpreta XML binário nem tabela de recursos real. Aceita a forma antes e depois do corte para impedir que a assinatura por si só provoque Red. Se aprovado, ajustar o dublê dos pilotos NI1–4 à nova forma sem mudar as asserções.

## R247-NI5 · Evidência da retirada da varredura geral

Na mesma árvore 493f1283 com NI1–4 e no mesmo ambiente, o comando individual abaixo foi executado em cada etapa.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 12 python3 -B -m unittest -v tests.reconstrucao.neighbor_identity.NeighborIdentity.test_provider_scan'
```

- Red `run-20261228-212252.yLIZ1Otc`, saída 1. Com autoridade literal houve uma consulta específica, uma geral e zero acessos à tabela. O alvo era uma, zero e zero.
- Green `run-20261228-212306.WAh6DoBO`, saída 0. inspection/file.rs deixou de calcular e retornar o booleano, owner_of passou a receber o manifesto direto. Continuou a exigir nome compatível. A dica resolveu as duas referências específicas e propagou a falha de tabela. O controle integral também processou as referências de serviço e de metadado.
- Refactor `run-20261228-212324.rbBTkq2d`, saída 0. Privada a função resolve_manifest_components de inspection/file.rs:123. Retiradas as reexportações de inspection/mod.rs e package/mod.rs. A montagem da prova conserva o mesmo critério comportamental nas duas assinaturas. Sem mudança em manifest.rs. NI1 e NI4 agora usam um dublê com o formato direto e distinguem os dois conteúdos preliminares. Nenhuma asserção anterior removida.
- Repetição individual dos comandos NI1–4 acima, prefixo `run-20261228-`, na ordem `212331.NfSx90BJ`, `212333.HyppoYvR`, `212334.DygS5HFS`, `212337.W8gpbG3O`. Uma prova por execução, quatro saídas zero. Verificação por ctx_execute sobre stderr e status, consultas por fonte e resumos RTK. Sem bateria ou build de produto.

Prefixos SHA-256 ao concluir o recorte de N cc5511ea97c0cd, package/mod.rs 161663476c45d6, inspection/mod.rs 36d52ec3799d93 e inspection/file.rs b94bf949e45c2d. O ganho demonstrado é uma chamada evitada por dica sem referência de provedor, com custo anterior proporcional aos atributos percorridos até a primeira referência relevante ou ao total quando ausente. Não se infere tempo de sessão desta contagem.
