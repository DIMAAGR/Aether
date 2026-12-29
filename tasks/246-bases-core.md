# AET-246 · Contratos, configuração e recursos do Core

Em andamento desde 28/12/2026 na [AET-241](241-reconstrucao-core.md). Integra o [plano aprovado para implementação](../docs/research/reconstrucao/plano.md). Responsável técnico — Core, domínio e fundação. Dependências — AET-243, AET-244.

## Fronteira e execução

activity.rs decide web_asset, window_asset, counter_asset e script_asset. Limites e fallback se espalham pelos adaptadores. [Análise do recorte](../docs/research/reconstrucao/plano_core.md) e [migração por origem e consumidor](../docs/research/reconstrucao/indices/migracao.tsv). Consultar também os [destinos sem origem anterior](../docs/research/reconstrucao/indices/novos.tsv).

Unificar E29 e E55 com carregamento por chave. Extrair validação de configuração sem I/O e erros tipados com causa local. Manter constantes por contrato.

## Contraprova e recuperação

R246 · Duas primeiras leituras simultâneas, recurso ausente e outro válido, preferência truncada, versão futura e valor no limite.

Um cache geral confundiria versões. Desligar o novo leitor, recompor adaptadores e descartar só estado efêmero próprio.

## Critérios de aceite

- Uma inicialização por chave e geração estável. Falha não contamina outra chave. Preservar precedência, saída, erro e possibilidade de recuperação sem lock global de leitura.
- Antes de implementar, registrar o Red de cada comportamento. Usar só o caso novo exato em Red, Green e Refactor e verificação rápida de compilação. Registrar fixture, ambiente, revisão, esperado, observado, custo e logs em cada passagem.
- Aplicar a [matriz de validação](../docs/research/reconstrucao/matriz.md) e documentar bloqueios, repetições, reversão, impacto na CLI e Settings e diferença frente à abertura. Atualizar a tarefa, o quadro e o diário. Não alterar expectativas legadas.

## Evidência

Fase 3 autorizada em 28/12/2026. Validação integral e aceite pendentes.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_recursos.md). Sessão e apresentador escolhem o mesmo recurso sem antecipar a janela para Counter e Script. Cada uso ainda verifica o arquivo. A configuração e a validação por interfaces seguem pendentes.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_configuracao.md). Display compartilha a decodificação de três preferências. A política separa a leitura privada da decisão. Permanecem as verificações por interface e os testes de regressão autorizados apenas no fechamento.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_json_reader.md). JSON1–4, CFG1–5, ELF1–2 e RES1–4 passaram. Preservados escopos e duplicatas recusadas. Onze seleções avulsas vinculadas ao inventário, incluindo os dois perfis de recursos.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_system_split.md). Separados os cinco destinos previstos, sem modificar o bloco legado.
