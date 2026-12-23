# AET-074 — Instalar, listar e remover um APK próprio em container AET

[Build 99 · pasta, launcher e separação da execução](evidencias/062/cli-isolada-e-launcher.md) · [ADR 093](../docs/decisions/decisoes.md#adr-093--instalação-local-em-pasta-e-launcher-no-macos). Implementação parcial.

**Estado** — Concluída em 23/12/2026, com a M00 e a [matriz de encerramento](149-confinamento-hospedado.md#matriz-de-encerramento-do-m07--23122026).
**Dependências** — [AET-072](072-especificacao-aet.md), [AET-073](073-assinatura-apk.md).  
**Marco** — [M07 · Instalação e navegação local](../docs/roadmap/roadmap.md#provas-incrementais)

## Objetivo

Criar `aether install`, `aether list` e `aether uninstall` sobre containers AET, com instalação transacional e recuperação.

## Contexto

O mesmo fluxo atende o instalador gráfico ([AET-077](077-tipos-e-instalador-macos.md)), a CLI e, depois, o `adb install` ([AET-048](048-instalacao-adb.md)). A instalação não executa código do app.

## Escopo

- **Confirmação na CLI:** identidade, versão, signatário, ABIs e compatibilidade conhecida. `--yes` serve para automação autorizada.
- **Transação:** preparação dentro da área do Aether, verificação e confirmação atômica.
- **Índice de instalados:** um índice do domínio, consultado por `list`.
- **Remoção:** apaga o container, o launcher, se houver, e a entrada do índice. Recusa enquanto houver sessão com a trava.
- **Local padrão dos containers:** decidir e registrar (questão QA1). Os testes usam uma raiz configurável.
- **APK de terceiro:** é instalado com a execução marcada como bloqueada até a [AET-062](062-admissao-apks-terceiros.md).

## Fora de escopo

Atualização ([AET-075](075-atualizacao-aet.md)), execução ([AET-076](076-execucao-instalada.md)), interface gráfica e splits além de um APK base, salvo se a fixture os exigir.

## Critérios de aceitação

- [x] Instalar, listar e remover a fixture assinada deixa o índice e o disco no estado esperado.
- [x] Interromper a instalação em cada etapa (injeção de falha e `SIGKILL`) não deixa container visível, e a próxima operação limpa a preparação.
- [x] Disco cheio ou falta de permissão terminam sem container parcial e com diagnóstico.
- [x] Instalar um pacote já instalado é recusado e indica a atualização. Remover com a trava ocupada é recusado.
- [x] Nenhum processo de app é iniciado durante a instalação.

## Estratégia de testes

Integração da CLI com raiz temporária. Um ponto de injeção de falha por etapa, disponível só em testes. Comparação do container com a especificação da [AET-072](072-especificacao-aet.md).

## Riscos

Atomicidade depende do sistema de arquivos. Concorrência entre dois instaladores.

## Limitações

Política de confiança mínima até a [AET-083](083-politica-de-modos.md).

## Referências

[Aplicativos e modos de uso](../docs/architecture/aplicativos.md)

## Build 103 · inventário parcial em 21/12/2026

Correção compatível da listagem. A ausência do manifesto numa pasta vizinha derrubava toda a consulta com ENOENT (130852.BVHd9ggE). O Core agora separa recibos ausentes ou inválidos por diretório e mantém erros de acesso explícitos. A CLI mostra a entrada incompleta na tabela e no JSON por linha. A consulta antiga de nomes continua restrita a recibos válidos. Inventário não autoriza execução nem lê todos os APKs.

A [prova dirigida](evidencias/076/pending.py) registrou primeiro a lista anterior à instalação temporária. O volume Android do Notes já existia no workspace (132133.OdPI4a00), independente do HOME temporário. Com o build 103, o registro permaneceu idêntico e único. A pasta vizinha sem manifesto e depois com JSON inválido apareceu como incompleta (132307.MmVm1MHn). A remoção transacional permanece pendente.

## Entrega · 22/12/2026

**Decisões**

- **Confirmação.** `aether install <apk>` mostra identidade, versão, signatário, ABIs e compatibilidade conhecida e pergunta. Sem terminal, recusa e pede `--yes`. O instalador gráfico já confirma pelo digest exibido. `uninstall` segue a mesma regra, porque apaga os dados.
- **Índice.** A pasta gerenciada é o índice. `list` lê os manifests, e nenhum segundo registro pode ficar desatualizado.
- **QA1.** Vale o local do ADR 093. Os testes trocam o HOME.
- **Repetição.** O mesmo APK reinstalado é conferido e o launcher é recriado, sem tocar no container. Outro APK do mesmo pacote é recusado e a mensagem indica a atualização.
- **Ordem da remoção.** Trava exclusiva na pasta, em `runtime` e no volume, launcher, renomeação para fora da lista e exclusão. Uma interrupção deixa o app íntegro ou nada visível.
- **Restos.** Quem trabalha em uma pasta temporária segura a trava dela. A próxima instalação ou remoção apaga só as que não têm dono.
- **Volume anterior.** Um `installed-<pacote>` antigo não é apagado (ADR 093). A remoção mostra onde ele está.

**Provas.** `python3 tests/differential/container_campaign.py`, lote 20261222-075818-88f6b73d1c, 11/11 em macOS ARM64 com a CLI release.

| Caso | Observado |
|---|---|
| Fixture admitida e APK externo | Instala, inspeciona, lista, repete e remove. Nada resta em disco |
| Sem resposta, `n` e `s` | Só `s` ou `--yes` alteram o disco |
| Outro APK do mesmo pacote | Recusado, container idêntico byte a byte |
| Disco cheio, em imagem APFS de 24 MB | Recusado com diagnóstico, sem resto. Funciona após liberar espaço |
| Pasta sem permissão | Recusado com diagnóstico |
| Trava na pasta, em `runtime` e no volume | Remoção recusada nos três |
| Dois instaladores | Um vence, um é recusado, container íntegro. Seis repetições |
| SIGKILL em 30 instantes | 16 com a pasta temporária, 14 já instalado e íntegro, 6 com launcher incompleto. A operação seguinte limpou todos |
| Processos | Instalador, `codesign`, `check-policy` e o `installd` do Aether. Nenhum processo do app |

Os testes unitários matam o processo em cada etapa nomeada da instalação e da remoção. Com o Counter aberto em sessão real, a remoção foi recusada, a sessão terminou com 0 e sem falha fatal, e a remoção seguinte funcionou (045915.wjyMc1nI).

Clippy sem avisos. Suíte unitária com 996 aprovados. Falhas intermitentes já conhecidas apareceram em 1 de 12 rodadas com os testes novos e em 1 de 12 sem eles, sempre em arquivos fora desta tarefa. `cli`, `inspect` e `container` aprovados. M00 não executada.
