# AET-080 — Exportar e importar um container AET

**Estado** — Planejada.  
**Dependências** — [AET-074](074-instalacao-aet.md).  
**Marco** — [M09 · Application Management](../docs/roadmap/roadmap.md#provas-incrementais)

## Objetivo

Criar `aether export` e `aether import`, tratando todo container importado como entrada não confiável.

## Contexto

Containers podem vir de outra máquina ou ter sido alterados por fora. Isso exige as mesmas defesas de caminho e descompressão aplicadas aos APKs ([AET-020](020-inventario-apk.md)).

## Escopo

- Exportação sem `runtime/` nem `native/`, com `data/` só com `--with-data`.
- Formato da exportação: diretório ou arquivo único (QA2).
- Importação com validação completa ([AET-072](072-especificacao-aet.md)), nova verificação de assinatura ([AET-073](073-assinatura-apk.md)), hashes recalculados e novo `instance_id`.
- Conflito com um pacote instalado: recusar ou aplicar as regras da [AET-075](075-atualizacao-aet.md).

## Fora de escopo

Sincronização entre máquinas e migração de schema.

## Critérios de aceitação

- [ ] Exportar e importar produz um container funcionalmente igual. O manifest só difere em `instance_id` e datas.
- [ ] Os dados só são exportados com a opção explícita.
- [ ] Arquivos maliciosos nada gravam fora da preparação e são recusados com diagnóstico: travessia de caminho, link simbólico, bomba de descompressão, hash divergente e APK adulterado.
- [ ] A importação não executa código do app.

## Estratégia de testes

Ida e volta com a fixture. Corpus de arquivos maliciosos montados no teste.

## Riscos

Vazamento de dados sensíveis na exportação.

## Limitações

Sem garantia de portabilidade entre perfis de runtime diferentes.

## Referências

[Aplicativos e modos de uso](../docs/architecture/aplicativos.md)
