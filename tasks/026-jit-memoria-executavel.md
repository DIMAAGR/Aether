# AET-026 — Provar publicação de código com JIT e W^X

**Estado** — Condicional.  
**Dependências** — [AET-023](023-dex-interpretado.md).

## Entrega

Investigar JIT separadamente do primeiro DEX interpretado, na configuração efetiva do runner.

## Critérios de conclusão

- [ ] Demonstrar geração, publicação, chamada em outra thread e invalidação com as proteções do macOS.
- [ ] Registrar assinatura e entitlements e documentar um padrão que não seja representável, se houver.

## Insumos da AET-092 e da AET-093

Sob Hardened Runtime, `MAP_JIT` com `allow-jit` publicou, chamou em outra thread e invalidou código de uma fixture própria, também com App Sandbox. A região aparece `rwx`, recusa `mprotect` e alias, e aplica W^X por thread. A visão dupla do cache JIT do ART não tem equivalente observado. A visão única exigiria mediar as transições RX ↔ RWX como janela de escrita da thread. Essa mediação é a hipótese a provar aqui, junto com a coerência que o ART obtém com `membarrier`. [AET-092](092-publicacao-codigo-hardened-runtime.md) · [Publicação de código no macOS](../docs/research/codigo-executavel-macos.md#impacto-no-aether)

A [AET-093](093-publicacao-jit-experimental.md) integrou `MAP_JIT` ao backend de memória atrás do recurso `jit-publication`, com publicação por `mach_vm_remap` com cópia (uma origem `MAP_JIT` não admite compartilhamento) e escrita por callback autorizado. A representação de memória já distingue a proteção crua do kernel (`rwx`), o mecanismo e a proteção efetiva por thread (`r-x`), reutilizável aqui. Fica como aviso para esta tarefa: a validação de segurança do W^X por thread contra código não confiável ficou inconclusiva, então a mediação do cache JIT do ART precisa provar também a contenção, não só a funcionalidade.

A [AET-103](103-publicacao-codigo-arm64.md) acrescentou uma comparação de publicação com uma fixture própria, mas não ativou o JIT do ART, não implementou aliases compartilhados e não satisfaz os critérios desta tarefa.

[Referência de escopo](../docs/research/art.md#ordem-das-provas)
