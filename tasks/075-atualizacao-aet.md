# AET-075 — Atualizar um app instalado de forma atômica

**Estado** — Planejada.  
**Dependências** — [AET-074](074-instalacao-aet.md).  
**Marco** — [M09 · Application Management](../docs/roadmap/roadmap.md#provas-incrementais)

## Objetivo

Criar `aether update`, que substitui o pacote por uma nova geração preservando `data/`, com troca atômica e recuperação.

## Contexto

O Android exige continuidade de identidade nas atualizações. A regra exata deve ser confirmada no código do PackageManagerService (hipótese): mesmo signatário ou signatário na linhagem v3, e sem rebaixar `versionCode` por padrão. A atualização frequente do modo Developer usa este mesmo caminho ([AET-086](086-deploy-incremental.md)).

## Escopo

- Novas gerações em `package/` e troca do manifest por renomeação atômica.
- Remoção da geração antiga depois da troca.
- Verificação de pacote, signatário e versão.
- Recusa durante uma sessão ativa, ou parada mediante confirmação.
- Regeneração dos derivados (`native/`, `metadata/`, launcher).

## Fora de escopo

Migração de schema ([AET-081](081-migracao-aet.md)) e deploy por ADB.

## Critérios de aceitação

- [ ] Da v1 para a v2 da fixture, `data/` fica byte a byte igual, e a v2 executa quando a [AET-076](076-execucao-instalada.md) existir.
- [ ] Signatário diferente e `versionCode` menor são recusados com diagnóstico.
- [ ] `SIGKILL` em cada etapa deixa o container válido na geração antiga ou na nova, nunca misturado.
- [ ] Uma tentativa de executar durante a atualização é bloqueada pela trava.
- [ ] Quando o Android de referência existir ([AET-004](004-referencia-android-16k.md)), as recusas coincidem com `adb install -r` para os mesmos pares de APK.

## Estratégia de testes

Pares de fixtures: mesma chave, chave diferente, linhagem rotacionada, versão menor. Injeção de falha por etapa.

## Riscos

Divergência sutil das regras do Android. Custo de cópia em APKs grandes.

## Limitações

A atualização parcial por split segue o recorte da fixture.

## Referências

[Aplicativos e modos de uso](../docs/architecture/aplicativos.md) · [AET-073](073-assinatura-apk.md)
