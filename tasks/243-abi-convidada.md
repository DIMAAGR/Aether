# AET-243 · ABI convidada e cópia de memória

Planejada em 28/12/2026 na [AET-241](241-reconstrucao-core.md). Integra o [plano aprovado para implementação](../docs/research/reconstrucao/plano.md). Responsável técnico — Linux, execução e consumidores Android. Dependências — AET-242.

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
