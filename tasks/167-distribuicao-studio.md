# AET-167 — Distribuir o Aether Studio.app

**Planejada** · Interfaces administrativas · Depende de AET-161 · Relacionada à [AET-079](079-launcher-macos.md)

## Necessidade

O bundle local usa assinatura ad hoc e opera sobre um checkout. Uma entrega pública exige identidade, notarização e a CLI empacotada.

## Critérios de aceite

- Developer ID, Hardened Runtime, notarização e verificação em um Mac sem o checkout.
- CLI e runtime localizados no pacote, com a mesma versão.
- Avisos de licença de todas as dependências incluídas no bundle.
- Atualização e remoção sem tocar em ambientes instalados.
