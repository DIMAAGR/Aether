# AET-048 — Instalar e iniciar a fixture por ADB

**Estado** — Condicional.  
**Dependências** — [AET-033](033-entrada-e-foco.md), [AET-047](047-descoberta-adb.md), [AET-082](082-ambientes-de-execucao.md), [AET-085](085-comandos-de-shell.md).  
**Marco** — [M10 · Developer Workflow](../docs/roadmap/roadmap.md#provas-incrementais)

## Entrega

Validar o caminho de instalação, início e parada da Activity de uma fixture própria.

## Critérios de conclusão

- [ ] O SDK instala e inicia o app e a CLI observa a mesma sessão e o resultado.
- [ ] Registrar comandos reconhecidos, erros e limpeza no encerramento.
- [ ] O `adb install` usa a mesma validação e o mesmo caminho de instalação da CLI ([AET-074](074-instalacao-aet.md), quando existir), num ambiente reutilizável ou descartável ([AET-082](082-ambientes-de-execucao.md)), sem caminho paralelo.

[Referência de escopo](../docs/research/ferramentas-android.md)
