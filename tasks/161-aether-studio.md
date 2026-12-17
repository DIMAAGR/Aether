# AET-161 — Criar o Aether Studio.app

**Em andamento** · Interfaces administrativas · Depende de AET-160 · [ADR 091](../docs/decisions/decisoes.md#adr-091--aether-studio-em-rust-com-gpui) · [Arquitetura](../docs/architecture/interfaces.md)

## Critérios de aceite

- Quinze páginas do design implementadas sobre dados do checkout, sem valores fictícios nem botão inoperante sem motivo visível.
- User Mode e Developer Mode. Navegação por mouse, teclado, paleta e histórico. Tema claro, escuro e automático. Janela redimensionável.
- Instalar, abrir e testar somente pela CLI. Terceiros recusados pela AET-062.
- Fechar o Studio não encerra a sessão aberta por ele.
- Consumo em repouso medido por página.
- Capturas reais comparadas com o design.

## Desvios do design

| Design | Studio | Motivo |
| --- | --- | --- |
| "Demonstration data" no topo | "live", "local data", "reading" ou "paused" com a hora da leitura | Não há dado demonstrativo. |
| Colunas Inclusive e Exclusive em Benchmarks | Best e Spread | Os diários não separam tempo inclusivo de exclusivo por série. |
| Coluna Env em Applications | Ambiente no painel lateral | Cada aplicativo instalado tem um único ambiente próprio. |
| Resident e Uptime em Environments | Size e Used | Ambiente parado não tem processo. Os valores vivos ficam em Runtime. |
| Publish to site | Copy report | Não existe destino público. |
| Retained no QGK Inspector | Estado derivado dos eventos | Nenhum provedor publica retenção hoje. |
| Espaçamento de letras nos rótulos | Padrão da fonte | GPUI 0.3 não expõe esse ajuste. |
| Posição da busca varia por página | Fixa no centro | Evita que o campo salte ao navegar. |
| Seções do Settings | Acrescenta About | Versão, fontes e licenças. |
