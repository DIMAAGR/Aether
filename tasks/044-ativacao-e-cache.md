# AET-044 — Avaliar ativação sob demanda e cache

[Medições de referência](evidencias/043/README.md) · Sem retenção nova nesta frente. Medir reuso, memória residual e invalidação antes de manter um recurso preparado.

**Dependências** — AET-039, AET-043 gráfica e capacidades isoladas e validadas na AET-125.

**[Consolidação dos marcos](../docs/research/consolidacao-pos-m06.md)** — Uma preparação antecipada pode apenas deslocar o custo. Comparar frio, antecipação seletiva, retenção limitada e dormência por capacidade. Implementar política apenas com vantagem líquida.

**Aceite e reversão** — Medir taxa de uso, preparação perdida, bytes × tempo, wakeups e latência de retomada. Exercitar pressão, mudança de pacote, autorização expirada e último consumidor. Exigir limites e invalidação. Desativar retenção e descartar caches do candidato na reversão. Aplicar os controles comuns de segurança, lote e evidência do plano.

**Prioridade vigente pelo [ADR 069](../docs/decisions/decisoes.md#adr-069--fechamento-funcional-e-segunda-campanha).** Preservar a baseline e corrigir regressões agora. Executar a segunda campanha da [AET-130](130-consolidacao-qgk.md) após M06 e antes de M07.


**Estado** — Condicional.  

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
