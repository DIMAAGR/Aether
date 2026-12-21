# AET-083 — Definir a política de autorização por modo de uso

**Estado** — Planejada.  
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

- [ ] Uma tabela de decisões (modo × origem × assinatura × operação) é coberta por testes, com casos de negação.
- [ ] Nenhuma configuração dos modos Developer ou Automation permite executar no modo Consumer um app não admitido.
- [ ] Um build de debug não é promovido a container de uso final sem reinstalação.
- [ ] Cada negação traz um diagnóstico com o motivo e a configuração necessária.

## Estratégia de testes

Testes unitários da tabela. Integração com fixtures assinadas por chaves diferentes.

## Riscos

Política complexa demais. Mitigação: começar pelos casos das fixtures e pelos critérios do [QGK §18](../docs/architecture/qgk.md#18-critérios-para-introduzir-abstrações).

## Limitações

Política não é isolamento.

## Referências

[Aplicativos e modos de uso](../docs/architecture/aplicativos.md)
