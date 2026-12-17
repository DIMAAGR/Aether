# AET-164 — Contrato administrativo de sessões

**Planejada** · Interfaces administrativas · Relacionada à [AET-148](148-sessao-rust.md) e à [AET-046](046-logs-reset-e-estados.md)

## Necessidade

As interfaces reconhecem sessões pelo diário e conferem PID e hora de início. Não há forma autorizada de pedir o encerramento de uma sessão aberta por outro processo. Sinalizar PIDs pela interface duplicaria a autoridade do supervisor.

## Critérios de aceite

- Publicação de sessão com identidade, geração, estado, pacote e dono, atualizada pelo supervisor.
- Pedido de encerramento autenticado e vinculado à geração, atendido pelo caminho normal de retirada.
- Recusa de geração antiga, usuário diferente e pedido repetido sem efeito parcial.
- Fim anormal distinguível de encerramento pedido.
