# AET-165 — Contrato de inspeção de gates

**Planejada** · Interfaces administrativas · Relacionada à [AET-125](125-qgk-servicos-sob-demanda.md) · Exige coordenação com a campanha Pós-M06

## Necessidade

O QGK Inspector deriva os estados dos eventos da sessão. Contagem de consumidores, política de retenção e motivo de permanência só existem dentro do Core. Gates que não publicam etapas aparecem como não observados.

## Critérios de aceite

- Publicação por gate com estado, consumidores, política, recurso, geração e motivo da retenção, sem custo quando ninguém observa.
- Pedido de Trim decidido pelo dono do gate, recusado com consumidor ativo.
- Nenhuma leitura concede posse.
- Medir o caminho com e sem observador.

## Telemetria pedida ao Core · 20/12/2026

Lacunas encontradas ao ler as sessões dos três regimes. São pedidos ao dono do Core. Nenhum foi implementado nesta branch.

| Dado | Onde publicar | Uso |
| --- | --- | --- |
| Versão, build, pacote e resultado | `regime.json` ou primeira e última linha de `activation.jsonl` | Hoje o build de uma sessão é estimado pela data. O pacote sai do papel no broker, que só aparece depois do primeiro uso. |
| Início e fim dos demais processos no QuickCore | `worker.<nome>.started` e `reaped`, como no SystemServer | Atribuir consumo por componente depois do fim. |
| Amostra de recursos no fim do processo do aplicativo | `activity.reaped` com os campos já usados pelo SystemServer | CPU, memória e threads de sessões QuickCore encerradas. |
| Liberação de cada oferta Binder | `binder-release us= pid= name=` ao lado de `binder-offer` | Provar revogação. Hoje só há oferta, interesse e primeiro uso. |
| Uso acumulado por transação | Contagem ao encerrar, no formato da contagem do G5 | Tráfego Binder. Hoje só existe a primeira chamada de cada código. |

| Estado do ART por período: heap, coletas e compilação | Linha própria ao encerrar e a pedido | As interfaces já leem o que o ART escreve em `heap.cc`: coletor, coletas registradas, pausas e heap após a última. O ART só registra coletas lentas ou pedidas. |
| Camadas, posição e escala no QuickCore | Mesmo formato das linhas do SurfaceFlinger ou evento próprio | Árvore de janelas. Hoje a página Graphics diz que o regime não publica camadas. |
| Relógio nos eventos da janela | Campo de tempo monotônico em `preview.stdout` | Ordenar foco, fechamento e falha. Hoje só se conhece o último quadro antes de cada evento. |

Todos cabem no caminho já ativado por `-l`, sem custo quando ninguém pede evidência.
