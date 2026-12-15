# AET-044 — Avaliar ativação sob demanda e cache

**Prioridade vigente pelo [ADR 069](../docs/decisions/decisoes.md#adr-069--fechamento-funcional-e-segunda-campanha).** Preservar a baseline e corrigir regressões agora. Executar a segunda campanha da [AET-130](130-consolidacao-qgk.md) após M06 e antes de M07.


**Estado** — Condicional.  
**Dependências** — [AET-039](039-identidade-e-isolamento-ipc.md), [AET-043](043-bench-sessao.md), [AET-125](125-qgk-servicos-sob-demanda.md).

**[Campanha hospedada de 15 dez.](evidencias/119-ab.md)** Avaliar reuso de artefatos e ativação de gráficos depois do M06. A janela mínima ainda requer alocador e home-angle. Medir liberação ao fechar a última janela separadamente da retirada supervisionada.

## Sequência de trabalho

Após o M06 e antes do M07, usar a linha de base da AET-043 e a posse definida na AET-125. Selecionar um custo comprovado por vez.

- [ ] Comparar controle, primeiro uso e reuso com a mesma carga. Exercitar cache frio, válido, obsoleto e corrompido, cancelamento e falha concorrente.
- [ ] Verificar dois consumidores, revogação após o último e isolamento entre ambientes. Quantificar memória e wakeups residuais, custo transferido ao primeiro uso e retorno ao controle.

## Entrega

Medir se um serviço ocioso ou artefato repetido justifica ativação tardia ou cache.

## Critérios de conclusão

- [ ] Comparar startup, memória retida e custo do primeiro uso em duas sessões.
- [ ] Avaliar sessões aquecidas reutilizáveis para o ciclo de desenvolvimento ([AET-082](082-ambientes-de-execucao.md), [AET-088](088-bench-ciclo-dev.md)), sem compartilhar dados entre ambientes.
- [ ] Validar invalidação, concorrência, limpeza e separação dos dados antes de decidir a adoção.

[Referência de escopo](../docs/engineering/validacao.md)
