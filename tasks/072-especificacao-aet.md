# AET-072 — Especificar o container AET v1

[Build 99 · pasta, launcher e separação da execução](evidencias/062/cli-isolada-e-launcher.md) · [ADR 093](../docs/decisions/decisoes.md#adr-093--instalação-local-em-pasta-e-launcher-no-macos). Implementação parcial.

**Estado** — Concluída em 23/12/2026, com a M00 e a [matriz de encerramento](149-confinamento-hospedado.md#matriz-de-encerramento-do-m07--23122026).
**Dependências** — [AET-020](020-inventario-apk.md).  
**Marco** — [M07 · Instalação e navegação local](../docs/roadmap/roadmap.md#provas-incrementais)

## Objetivo

Publicar a especificação v1 do container `.aet` e um leitor que valide um container sem executar nada.

## Contexto

O [ADR 009](../docs/decisions/decisoes.md#adr-009--container-de-aplicativo-aet-e-integração-com-o-host) aprova o container, e o layout é proposta ([Aplicativos §4](../docs/architecture/aplicativos.md#4-container-aet)). Instalação, execução, exportação e launchers dependem de um formato com versão e regras de validação estáveis.

## Escopo

- Especificação com:
  - schema maior.menor;
  - áreas obrigatórias e opcionais e a classe de mutabilidade de cada uma;
  - campos do `manifest.json`;
  - gerações de `package/`;
  - regras de caminho e de integridade.
- Leitor e validador em `subsystems/environment`, criado por esta tarefa.
- `aether inspect App.aet`, com resultado verificado, incompatível ou indeterminado.
- Política de versão: um schema maior desconhecido é recusado, e um menor mais novo é lido com os campos conhecidos.

## Fora de escopo

Criar containers, verificar assinatura APK ([AET-073](073-assinatura-apk.md)), integração com o host e migração ([AET-081](081-migracao-aet.md)).

## Critérios de aceitação

- [x] A especificação descreve cada área, campo e regra, com exemplo válido e o motivo de cada restrição.
- [x] Um container de fixture válido é aceito, e o relatório mostra pacote, versão, geração ativa, ABIs e hashes conferidos.
- [x] Mutações são recusadas antes de qualquer leitura de conteúdo, com diagnóstico da regra violada:
  - schema maior desconhecido;
  - manifest ausente, malformado ou acima do limite;
  - caminho com `..`, absoluto ou link simbólico para fora do container;
  - APK ausente ou com hash divergente;
  - pacote do manifest diferente do APK.
- [x] A validação roda sobre um diretório comum, sem Finder nem APIs do macOS.

## Estratégia de testes

Gerar containers de fixture por script a partir dos APKs de teste. Testes de integração da CLI com mutações, como na [AET-020](020-inventario-apk.md). Testes unitários das regras de caminho.

## Riscos

Congelar o formato cedo demais. Mitigação: versionamento e a [AET-081](081-migracao-aet.md). Containers hostis precisam dos mesmos limites aplicados aos APKs.

## Limitações

A validação de integridade detecta corrupção, mas não protege contra quem pode reescrever o manifest (questão QA4).

## Referências

[Aplicativos e modos de uso](../docs/architecture/aplicativos.md) · [QGK no Aether](../docs/architecture/qgk.md) · [Baseline do M00](../docs/engineering/baseline-m00.md)

## Entrega · 22/12/2026

- [Especificação](../docs/architecture/container-aet.md). Schema 1.1 com instância, geração, versão, signatários, ABIs e data. A 1.0 das instalações existentes continua válida, sem migração.
- Leitor em `src/subsystems/environment`, somente com o sistema de arquivos. A sessão usa a mesma leitura do manifest sobre descritores próprios, então há um único dono do formato.
- JSON estrito em `src/shared/codecs/json.rs`. Nenhuma dependência nova.
- `cargo test --release --features keystore --test container`, 6 casos, com uma mutação por regra. Os casos de manifest e caminho usam um APK que não pode ser lido, então a regra citada foi decidida antes do conteúdo.
- Testes unitários do manifest e do caminho em `environment` e do codec em `json`.

A inspeção não confere a assinatura. O relatório chama os signatários de declarados.
