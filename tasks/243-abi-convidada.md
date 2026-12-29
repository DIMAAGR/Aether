# AET-243 · ABI convidada e cópia de memória

Em andamento desde 28/12/2026 na [AET-241](241-reconstrucao-core.md). Integra o [plano aprovado para implementação](../docs/research/reconstrucao/plano.md). Responsável técnico — Linux, execução e consumidores Android. Dependências — AET-242.

## Fronteira e execução

Doze referências voltam de Android para Linux. ashmem::read e network_config::load repetem validação e leitura. Revisar memory, sockets, errno e ELF. [Análise do recorte](../docs/research/reconstrucao/linux.md) e [migração por origem e consumidor](../docs/research/reconstrucao/indices/migracao.tsv). Consultar também os [destinos sem origem anterior](../docs/research/reconstrucao/indices/novos.tsv).

Extrair a folha guest_abi e substituir os cinco consumidores. Manter fachada Linux, cópia validada sob SPACE e política de acesso direto separada da via mediada.

## Contraprova e recuperação

R243 · Expor o ciclo pelo netd e tentar ler duas páginas com a segunda Pending. Repetir com ambas legíveis, IPv6 com escopo e endereço truncado.

Colocar ABI em shared mistura semânticas. Reverter a troca de consumidores com os reexports e a cópia, mantendo protegidas as regiões.

## Critérios de aceite

- Zero aresta Android para Linux resolvida, zero byte publicado em erro integral, mesmo EFAULT e leitura parcial onde contratada. Sem alocação adicional por syscall nem mudança em W^X.
- Antes de implementar, registrar o Red de cada comportamento. Usar só o caso novo exato em Red, Green e Refactor e verificação rápida de compilação. Registrar fixture, ambiente, revisão, esperado, observado, custo e logs em cada passagem.
- Aplicar a [matriz de validação](../docs/research/reconstrucao/matriz.md) e documentar bloqueios, repetições, reversão, impacto na CLI e Settings e diferença frente à abertura. Atualizar a tarefa, o quadro e o diário. Não alterar expectativas legadas.

## Evidência

Fase 3 autorizada em 28/12/2026. Validação integral e aceite pendentes.

28/12/2026 · [Fronteiras e custos de Binder e LMKD](../docs/research/reconstrucao/tdd_paginas.md), [T20](../docs/research/reconstrucao/tdd_memoria.md) e [netd](../docs/research/reconstrucao/tdd_rede.md). As doze referências de produção estudadas saíram dos cinco consumidores. Restam separação ELF, cortes de sockets e memória, presença por perfil e validações em lote. Sem fechamento.

28/12/2026 · [ELF e cache](../docs/research/reconstrucao/tdd_elf.md), [sockets](../docs/research/reconstrucao/tdd_sockets.md) e [memória](../docs/research/reconstrucao/tdd_protecao.md) com cinco controles individuais. O caminho de proteção agora interrompe a operação antes de tocar em código após recusa. Sem opção nova em CLI ou Settings. A validação por perfil, W^X e o lote permanecem pendentes.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_iovec.md). IOV1–3, LCX5 e LI1–4 passaram em isolamento. Mantida a ordem de validação por rota. Falta a prova integrada.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_binder_buffers.md). Binder, LMKD e netd separados. R243-ABI e R243-NET passaram após a correção do acesso ao codificador.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_guest_writes.md). GWR1–5 verdes. Escritas de controle no convidado usam uma só operação, com a mesma recusa por página.
