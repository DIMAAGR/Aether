# AET-067 — Comparar recursos e ambiente com o System Probe

**Estado** — Planejada.

**Dependências** — [AET-012](012-bionic-e-linker.md), [AET-015](015-contratos-linux-memoria.md), [AET-016](016-sincronizacao-e-identidade.md) e [AET-017](017-sinais-e-contexto.md).

## Entrega

Fixtures próprias para exercitar arquivos, descritores, temporizadores e propriedades do ambiente que ainda não foram cobertos pelas provas de memória, threads e sinais.

## Critérios de conclusão

- [ ] Selecionar operações necessárias ao recorte e comparar retorno, `errno`, efeitos de arquivos e propriedades observadas com a referência.
- [ ] Verificar posse e fechamento de descritores, duração ou ordem de eventos de temporização quando forem relevantes, e uso concorrente nas operações escolhidas.
- [ ] Verificar acesso permitido dentro da área da fixture e negação de caminho fora dela no perfil testado. Reportar operações indisponíveis explicitamente.

[Marcos do Aether Probe](../docs/roadmap/roadmap.md#provas-incrementais)
