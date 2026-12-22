# AET-163 — Contrato administrativo de instalações

**Concluída em 22/12/2026** · Interfaces administrativas · Relacionada às [AET-074](074-instalacao-aet.md) e [AET-046](046-logs-reset-e-estados.md)

## Necessidade

O Studio e a TUI descobrem instalações pela forma dos diretórios `installed-<pacote>`. A CLI não lista, desinstala nem redefine. Apagar o diretório por fora contorna a trava do volume e a custódia das chaves.

## Critérios de aceite

- [x] `aether` lista instalações em JSON versionado, com pacote, versão, assinatura, estado, tamanho e última abertura.
- [x] Desinstalar e redefinir pelo dono do volume, com sessão ativa recusada, chaves revogadas e retomada após interrupção.
- [x] Pré-visualização do que será perdido, para a confirmação da interface.
- [x] Testes de concorrência, interrupção e pacote inexistente.

As interfaces trocam a descoberta por diretório e habilitam Uninstall, Reset e Delete quando o contrato existir.

## Entrega · 22/12/2026

**Contrato 1.0**

- `aether list installed --json` escreve um objeto por linha: `schema`, `package`, `state` (`ready`, `unprepared`, `incomplete`), `open`, `version_code`, `version_name`, `sha256`, `signers`, `path`, `app` e `data` (`files` e `bytes`), `installed_at` e `opened_at` em segundos desde 1970. Valor desconhecido é `null`. Na versão 1 só se acrescentam campos.
- `aether reset --preview <pacote>` e `aether uninstall --preview <pacote>` escrevem `operation`, `open` e `loses` (`app` e `data`), sem alterar nada.
- `aether reset` e `aether uninstall` mostram a perda e perguntam. Sem terminal, exigem `--yes`. Com o app aberto, recusam com código 3.

**Correção de 22/12/2026.** `open` saía `false` para um app sem dados no container, que ainda usa o volume de antes do `.aet`. O Aether Settings lia o app aberto como fechado. A descrição agora olha o mesmo volume que a abertura usa. Conferido no Calculator pelo ícone: `false`, `true` e `false` antes, durante e depois.

**Decisões**

- `aether list apps --json` não muda. Ele lista o registro de admissão, inclusive o que não está instalado.
- O reset remove primeiro `runtime/`, que é refeito, e depois `data/` em um único passo. Uma interrupção deixa todos os dados ou nenhum. O resto escondido é apagado na operação seguinte.
- As chaves da instalação são arquivos do volume e saem com ele, conforme a leitura do código do armazém. Nada é guardado no Keychain.
- O tamanho é a soma dos arquivos. Com o app aberto, é uma estimativa. A data de abertura é um atributo da pasta do container.
- As instalações `installed-<pacote>` do laboratório ficam fora ([ADR 093](../docs/decisions/decisoes.md#adr-093--instalação-local-em-pasta-e-launcher-no-macos)).

**Provas.** Caso `reset` da campanha da [AET-082](082-ambientes-de-execucao.md), lote 20261222-091334-e5633e60e1. Conteúdo e estado do JSON, recusa com o app aberto, pré-visualização sem perda, dados zerados com o app preservado, dois resets simultâneos e pacote inexistente. Em 12 de 12 rodadas o SIGKILL deixou o reset pela metade, e o app abriu em seguida. Testes unitários interrompem cada etapa, nos dois formatos de container.

O [Aether Settings](182-configuracoes-android.md) usa estes comandos. O campo `launcher`, caminho do `.app` ou `null`, foi acrescentado para abrir o app. Falta ao Studio trocar a descoberta por diretório, no branch dele.
