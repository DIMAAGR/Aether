# AET-163 — Contrato administrativo de instalações

**Planejada** · Interfaces administrativas · Relacionada às [AET-074](074-instalacao-aet.md) e [AET-046](046-logs-reset-e-estados.md)

## Necessidade

O Studio e a TUI descobrem instalações pela forma dos diretórios `installed-<pacote>`. A CLI não lista, desinstala nem redefine. Apagar o diretório por fora contorna a trava do volume e a custódia das chaves.

## Critérios de aceite

- `aether` lista instalações em JSON versionado, com pacote, versão, assinatura, estado, tamanho e última abertura.
- Desinstalar e redefinir pelo dono do volume, com sessão ativa recusada, chaves revogadas e retomada após interrupção.
- Pré-visualização do que será perdido, para a confirmação da interface.
- Testes de concorrência, interrupção e pacote inexistente.

As interfaces trocam a descoberta por diretório e habilitam Uninstall, Reset e Delete quando o contrato existir.
