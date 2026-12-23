# AET-073 — Verificar a assinatura de um APK e extrair a identidade do signatário

**Estado** — Concluída em 23/12/2026, com a M00 e a [matriz de encerramento](149-confinamento-hospedado.md#matriz-de-encerramento-do-m07--23122026). [Lote de assinatura com SDK fixado](evidencias/073-assinatura.md).
**Dependências** — [AET-020](020-inventario-apk.md).  
**Marco** — [M07 · Instalação e navegação local](../docs/roadmap/roadmap.md#provas-incrementais)

## Objetivo

Verificar os esquemas de assinatura APK v2 e v3 e expor o SHA-256 do certificado signatário e a linhagem de rotação.

## Contexto

A identidade de um app Android é o pacote mais o signatário. A instalação, a atualização, a política de modos e a admissão de terceiros dependem dela.

Fato com fonte: o bloco de assinatura fica imediatamente antes do diretório central do ZIP. A v2 existe desde o Android 7.0, e a v3 desde o Android 9 acrescenta a prova de rotação ([APK Signature Scheme v2](https://source.android.com/docs/security/features/apksigning/v2), [v3](https://source.android.com/docs/security/features/apksigning/v3)). O `apksigner` do build-tools 36.1.0 está disponível como referência e recusa o APK de teste atual, que não é assinado.

## Escopo

- Localizar e validar o APK Signing Block com limites.
- Conferir os digests das seções do ZIP e as assinaturas v2 e v3.
- Extrair certificados e linhagem v3.
- Relatar APK não assinado e APK só v1, com a política da questão QA5.
- Escolher dependências criptográficas com critério registrado: manutenção, auditoria e licença.
- Expor o resultado em `aether inspect`.

## Fora de escopo

v4 e instalação incremental, v1 completa (JAR) além do diagnóstico e decisões de confiança ([AET-083](083-politica-de-modos.md)).

## Critérios de aceitação

- [x] Fixtures assinadas com chaves de teste: v2, v3, v3 com linhagem rotacionada, e v2 com um byte alterado depois da assinatura.
- [x] O resultado de cada fixture coincide com `apksigner verify --print-certs`, inclusive na recusa da adulterada e do `probe.apk` sem assinatura.
- [x] Bloco truncado, tamanhos inconsistentes e certificados malformados são recusados com diagnóstico, sem pânico.
- [x] O APK de teste do M00 continua com o mesmo hash. As fixtures assinadas são artefatos novos.

## Estratégia de testes

Testes diferenciais contra o `apksigner`, com versão registrada. Mutações do bloco de assinatura. Fuzzing do leitor, quando houver infraestrutura.

## Riscos

Criptografia e ASN.1 sobre entrada hostil. Chaves de teste no repositório precisam ser marcadas como exclusivas de fixture.

## Limitações

Assinatura válida não implica código seguro ([Aplicativos §8](../docs/architecture/aplicativos.md#8-segurança-e-autorização)).

## Referências

[Aplicativos e modos de uso](../docs/architecture/aplicativos.md) · [AET-020](020-inventario-apk.md) · [AET-062](062-admissao-apks-terceiros.md)
