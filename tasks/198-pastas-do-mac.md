# AET-198 — Pastas do Mac dentro do armazenamento dos apps

**Marco:** M09 · **Estado:** Planejada · **Depende de:** AET-182, AET-188

## Pedido

Do mantenedor, em 23/12/2026: espelhar as pastas do Mac. O app acha que está no armazenamento do Android, e as pastas são as do Mac.

## Comportamento atual

O armazenamento é uma pasta do Aether ([ADR 097](../docs/decisions/decisoes.md#adr-097--armazenamento-compartilhado-em-pasta-do-aether)). As pastas do Mac ficaram de fora porque um app com acesso a todos os arquivos leria documentos pessoais.

## Proposta, sem decisão

Cada pasta tem um interruptor no Aether Settings e um comando equivalente na CLI, desligados de início.

| No app | No Mac |
| --- | --- |
| `Download` | Downloads |
| `Documents` | Documentos |
| `Pictures` | Imagens |
| `Movies` | Filmes |
| `Music` | Música |

É um redirecionamento, sem cópia. `Volume` já aceita mais de uma raiz por prefixo, e a extensão de sandbox do [ADR 102](../docs/decisions/decisoes.md#adr-102--acesso-a-todos-os-arquivos-com-o-app-aberto) abre uma pasta por vez no processo do app. Só chega a quem tem o acesso a todos os arquivos.

| Alternativa | Motivo |
| --- | --- |
| Link simbólico na pasta do Aether | O volume recusa links de propósito: um link sairia da pasta permitida |
| Copiar e sincronizar | Dobra o espaço e cria conflitos |
| Expor a pasta pessoal inteira | Alcança chaves, configurações e dados de outros programas |

## Riscos

- Apagar no app apaga no Mac, sem passar pelo Lixo.
- O macOS pede autorização própria para Downloads, Documentos e Mesa. Falta medir em nome de qual programa ele pergunta.
- Links simbólicos, pacotes `.app`, arquivos só no iCloud e nomes que mudam só entre maiúsculas e minúsculas.
- Pastas grandes: listagem, avisos de mudança e provedor de mídia.

## Critérios de conclusão

- [ ] ADR com a decisão, o consentimento por pasta e a volta atrás.
- [ ] Interruptor por pasta no Aether Settings e o mesmo na CLI, com o aviso de que apagar vale para o Mac.
- [ ] Criar, abrir, renomear, mover entre pastas e apagar pelo File Manager, conferido no Finder.
- [ ] App sem o acesso, pasta desligada e link para fora continuam negados no convidado e no sandbox.
- [ ] Autorização do macOS negada vira pasta sem acesso, sem erro fatal.
- [ ] O que já estava na pasta do Aether continua acessível ao ligar e desligar.
- [ ] Storage Probe sem novas diferenças para o Android.
- [ ] Baseline da M00 preservada.
