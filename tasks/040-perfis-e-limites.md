# AET-040 — Validar limites de recursos e revogação de sessão

**Estado** — Concluída em 22/12/2026.  
**Dependências** — [AET-039](039-identidade-e-isolamento-ipc.md).

[Retirada com canal de entrada saturado](evidencias/118/README.md#revogação-durante-saturação-da-entrada) · Controle isolado do supervisor aprovado. Falta repetir com dois APKs gráficos e comprovar a retirada independente.

## Entrega

Testar os limites de recursos sustentados pelo perfil de distribuição e sua revogação.

## Critérios de conclusão

- [x] Demonstrar limite ou diagnóstico explícito para o recorte testado, além da limpeza após timeout e crash.
- [x] Registrar as capacidades comprovadas e os critérios ainda pendentes antes de admitir APKs de terceiros.

[Referência de escopo](../docs/engineering/validacao.md)

## Resultado (22/12/2026)

- **Memória.** Teto aplicado pelo kernel no início do processo do app, com diagnóstico próprio na CLI. O [app hostil da AET-062](062-admissao-apks-terceiros.md#m07--22122026--app-hostil-contra-o-mac) ocupa o dobro do teto e só ele é encerrado.
- **Limpeza.** Após queda e após travamento com prazo esgotado não sobram processos nem dados temporários (caso `disposable`, lote `20261222-092922-c4cdf44bd1`).
- **Retirada independente.** Com dois apps gráficos abertos, encerrar um mantém o outro (caso `together`, mesmo lote).
- **Pendente e declarado.** Sem teto de CPU, disco ou quantidade de threads além do que o macOS impõe. Memória medida só em sessões curtas.
