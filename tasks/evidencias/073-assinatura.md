# AET-073 · Assinatura no checkout de desenvolvimento

No Mac Apple Silicon, SDK Build Tools 36.1.0 e JDK 25, `aether inspect --signature caminho.apk` roda o [ApkVerifier do AOSP](https://android.googlesource.com/platform/tools/apksig/+/refs/heads/main/src/main/java/com/android/apksig/ApkVerifier.java) para API 35. A saída identifica o esquema efetivo, SHA-256 dos bytes do arquivo, SHA-256 de cada certificado signatário e ordem da linhagem verificada quando presente. O hash não concede execução, depuração, instalação ou confiança no conteúdo. A política de autorização segue nas AET-062 e AET-083.

A ferramenta de desenvolvimento usa o JAR do SDK Android local fixado pelo SHA-256 `71e18adf733f5e112d1f062dbe6b0c2eb439a4d7c773d083c42a703c66f56df1`. O SDK permanece instalado pelo desenvolvedor, sem redistribuição. A biblioteca apksig é mantida pelo AOSP sob Apache 2.0. O processo Java lê exclusivamente os bytes do arquivo recebido em stdin, sem classpath do APK. A CLI abre um arquivo regular sem seguir link final, limita a 256 MiB e passa o descritor ao processo. A biblioteca verifica os blocos, a assinatura e os digests sobre o mesmo vetor usado no hash. O caminho normal de inspect continua independente de Java. O diagnóstico exige checkout e toolchain confiáveis. A distribuição e a execução confinada do verificador no produto permanecem pendentes. O verificador de referência e o adaptador usam a mesma biblioteca, portanto a comparação testa integração e política, sem independência criptográfica.

## Evidência

`python3 tests/differential/signature_campaign.py` · 16/12/2026 · execução 013221.H8CiV3Xs, lote 276a8865fc. A comparação usa `apksigner verify --min-sdk-version 35 --max-sdk-version 35 --verbose --print-certs`. O lote registrou 37/37. As chaves EC descartáveis foram geradas no diretório temporário do teste, sem depender de chaves pessoais.

| Caso | apksigner | Aether | Verificação |
|---|---:|---:|---|
| v2, v3 | 0 | 0 | SHA-256 do APK, certificado e esquema |
| v3 rotacionado | 0 | 0 | certificado atual e linhagem original → atual |
| v1 válido, alvo 28 | 0 | 3 | recusa explícita de v1 sem publicar signatário |
| v1 do Probe | 1 | 3 | mínimo de assinatura para o alvo não alcançado |
| Sem assinatura | 1 | 3 | APK original preservado |
| Um byte alterado, tamanho alterado, truncamento e certificado alterado | 1 | 3 | recusados sem pânico |
| 27 arquivos do [corpus](118/inventory.json) | 0 | 0 | identidades coincidentes, 7 v2 e 20 v3 |

O APK de controle permaneceu com SHA-256 `f919a1b7e6ec7fbe6dbcf73ba92749a355613a14263fae2433eac27bf14b6154`. A mutação do certificado invalidou a assinatura antes de provar a recusa de DER inválido com bloco corretamente assinado. Ainda falta essa negativa específica. A matriz não autoriza promoção de signatários nem atualização com linhagem.

Regressão 013627.ngs0Vsr1, lote 3d667315b2, 23/23 incluindo Clippy, sandbox e M00. A suíte padrão mantém inspect sem a opção de SDK.

A repetição 014614.xDSU9QIE, lote 3bfe11d44f, aprovou 38/38 com `target/release/aether test signatures`. O aapt2 criou um APK adicional sem código, mínimo 24 e alvo 28. O SDK aceitou exclusivamente v1 e confirmou o certificado da primeira chave temporária. O Aether recusou pelo perfil de assinatura. A negativa anterior do Probe de alvo recente continua obrigatória.

## Blocos malformados com assinatura correta · 22/12/2026

`python3 tests/differential/signature_campaign.py`, execução 044628, lote 6ae2fb34de, 24/24 (21 fixtures de assinatura e recusa, preparação, controle `resigned` e o Notes 13). O [gerador](../../tests/differential/signing_block.py) remonta o bloco v2 e assina de novo com a mesma chave. O controle `resigned` é aceito pelos dois lados, então cada recusa vem da parte malformada.

| Caso | Motivo relatado |
|---|---|
| DER com bytes inválidos, com tamanho falso, cortado ou vazio | `V2_SIG_MALFORMED_CERTIFICATE` |
| Lista de certificados vazia | `V2_SIG_NO_CERTIFICATES` |
| Nenhum signatário | `V2_SIG_NO_SIGNERS` |
| Tamanho do signatário maior que o bloco | `V2_SIG_MALFORMED_SIGNER` |
| Tamanho negativo | `IllegalArgumentException` tratada, APK inválido |
| Bloco cortado dentro do signatário | `V2_SIG_MALFORMED_SIGNERS` |
| Tamanhos do início e do fim divergentes, par maior que o bloco | `JAR_SIG_NO_MANIFEST`, o bloco v2 não é reconhecido |

Em todos, `apksigner` saiu com 1 e o Aether com 3, com diagnóstico, sem pânico e sem publicar signatário. O corpus completo de APKs não estava neste checkout.
