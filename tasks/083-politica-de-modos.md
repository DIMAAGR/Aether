# AET-083 — Definir a política de autorização por modo de uso

**Estado** — Concluída em 22/12/2026. A abertura de build de debug depende de um registro nativo, abaixo.  
**Dependências** — [AET-073](073-assinatura-apk.md).  
**Marco** — [M07 · Instalação e navegação local](../docs/roadmap/roadmap.md#provas-incrementais)

## Objetivo

Definir e implementar a decisão de autorização para instalar, executar e depurar nos modos Consumer, Developer e Automation, sem enfraquecer o modo Consumer.

## Contexto

Autorização de deployment, assinatura de pacotes, permissões Android e isolamento do host são conceitos distintos ([Aplicativos §8](../docs/architecture/aplicativos.md#8-segurança-e-autorização)). Os modos Developer e Automation não desligam verificações ([ADR 010](../docs/decisions/decisoes.md#adr-010--modos-de-uso-sobre-um-único-runtime)).

## Escopo

- **Consumer:** assinatura verificada, execução de terceiros bloqueada até a [AET-062](062-admissao-apks-terceiros.md) e confirmação do usuário.
- **Developer:** chaves de ferramentas autorizadas por ambiente, no modelo de autorização do ADB a confirmar na [AET-084](084-inventario-adb-flutter.md). Builds de debug só em ambiente de desenvolvimento.
- **Automation:** autorização declarada em configuração, sem interação, restrita a ambientes descartáveis ou nomeados.
- A decisão é um valor explícito consumido por `core/app`, não um serviço global.

## Fora de escopo

Isolamento do host (AET-037 a AET-040) e o transporte ADB.

## Critérios de aceitação

- [x] Uma tabela de decisões (modo × origem × assinatura × operação) é coberta por testes, com casos de negação.
- [x] Nenhuma configuração dos modos Developer ou Automation permite executar no modo Consumer um app não admitido.
- [x] Um build de debug não é promovido a container de uso final sem reinstalação.
- [x] Cada negação traz um diagnóstico com o motivo e a configuração necessária.

## Estratégia de testes

Testes unitários da tabela. Integração com fixtures assinadas por chaves diferentes.

## Riscos

Política complexa demais. Mitigação: começar pelos casos das fixtures e pelos critérios do [QGK §18](../docs/architecture/qgk.md#18-critérios-para-introduzir-abstrações).

## Limitações

Política não é isolamento.

## Referências

[Aplicativos e modos de uso](../docs/architecture/aplicativos.md)

## Entrega · 22/12/2026

**Decisões**

- **Valor explícito.** [policy.rs](../src/core/app/policy.rs) recebe modo, origem, assinatura, build de debug, operação, lugar e declaração, e devolve permissão ou motivo com a correção. Não guarda estado nem inicia nada.
- **Modo.** App instalado é Consumer. `--env` e `--ephemeral` são Developer. `--automation` é explícito. Developer e Automation nunca usam o container.
- **APK primeiro.** Assinatura e admissão são avaliadas antes do modo. Nenhuma declaração muda essas respostas.
- **Terceiros.** O ADR 094 já permite abrir, pela identidade da sessão, um APK que passa no perfil estático. A política trata como não admitido o que fica fora desse perfil.
- **Só v1.** Pode ser guardado, como antes, e não executa.
- **Declaração.** `~/Library/Application Support/Aether/policy.json`, com permissão 600. Campo desconhecido invalida o arquivo inteiro.
- **Consulta.** `aether policy <install|run|debug> [opções] <apk>` mostra a resposta sem executar nem gravar. A chave de ferramenta já é avaliada. Quem a autentica é a AET-084.

```json
{"schema": "1.0",
 "automation": {"disposable": true, "environments": ["ci"], "signers": ["<SHA-256 do certificado>"]},
 "tools": {"dev": ["<SHA-256 da chave>"]}}
```

**Provas.** Tabela unitária com as 1296 combinações, 124 permitidas, contra uma regra escrita à parte. Campanha da [AET-082](082-ambientes-de-execucao.md), lote 20261222-083218-b23ee51d42: 23 consultas com APKs de dois signatários, de debug, só v1 e adulterado, automação sem declaração, com arquivo aberto a outros, outro signatário e outro ambiente, e instalação de build de debug recusada.

**Pendente.** O caso `debug-run` falha. O r1 chama `Activity.getDlWarning` apenas em build de debug, e falta `register_android_app_Activity` em `runtime.cpp`. O arquivo e o digest fixado estão em alteração na AET-172, que recebeu o pedido. A instalação do build de debug no ambiente funciona.
