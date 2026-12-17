# AET-165 — Contrato de inspeção de gates

**Planejada** · Interfaces administrativas · Relacionada à [AET-125](125-qgk-servicos-sob-demanda.md) · Exige coordenação com a campanha Pós-M06

## Necessidade

O QGK Inspector deriva os estados dos eventos da sessão. Contagem de consumidores, política de retenção e motivo de permanência só existem dentro do Core. Gates que não publicam etapas aparecem como não observados.

## Critérios de aceite

- Publicação por gate com estado, consumidores, política, recurso, geração e motivo da retenção, sem custo quando ninguém observa.
- Pedido de Trim decidido pelo dono do gate, recusado com consumidor ativo.
- Nenhuma leitura concede posse.
- Medir o caminho com e sem observador.
