# AET-241 · Encerramento, privacidade e origens de entradas sobre 74d13878

Fase 3 em 29/12/2026. Mac ARM64, macOS 27, rustc 1.100.1 e Python 3.11.6. Recibos locais com prefixo run-20261229-. Nenhuma capacidade configurável nova. Sem mudança de interface pública.

- [AET-251](tdd_procfs_locks.md). A leitura de estatísticas de uma thread e o encerramento podiam aguardar um ao outro. A retirada com trabalho de memória agora respeita SPACE antes de THREADS. A falha de herança solta o registro antes de desfazer o pin. Cinco pilotos com barreiras, contagem de aquisições e fila sintética. O caminho sem pilha nem endereço de limpeza dispensa SPACE. O encerramento da última thread com endereço informado pode adquirir SPACE mesmo sem escrita. Confirmar custo e progresso com o worker real na fase 4.
- [AET-249](tdd_media_end.md). Três pilotos mantêm a fila encerrada vazia, sem reter montagem tardia ou afetar outra sessão. O recorte assume end terminal. O Android 15 r1 pode devolver uma fila gravada após close na leitura do código. A divergência é intencional para manter a liberação local e ainda requer diferencial.
- [AET-245](tdd_settings_output.md). Três pilotos distinguem respostas Binder de texto permitido no hospedeiro. Resposta ao chamador preservada, menos uma linha por recusa de escrita em auditoria. Cinco controles de tabela repetidos após o ajuste.
- [AET-253 e AET-242](tdd_consumer_links.md). Sete testes do vínculo e um do relatório manual. Entre 258 operações encontradas, 102 usam arquivos congelados. O verificador do índice passou em 054901.m0c3wAx2, a repetição de CI6 em 054847.b0M18hiz. Somente os vínculos congelados são requisito automático. A conferência de conteúdo legado passou em 055041.aY33nT5R, sem rodar o legado.
- [AET-252](tdd_copy_audit.md). Dos 17 candidatos de unificação, 11 delegam o mecanismo e seis precisam de trabalho. A mudança de chave em E34 mostra por que uma queda na contagem bruta não prova resolução.

## Cobertura e reprodução

Recibo 054902.X6uvvC66, 1.256 seletores únicos e 1.145 métodos Python em 285 módulos. Inscrição de 19 controles, sem execução de bateria. Inventário limpo 054903.vNOw6Nex e validação 054925.ux6tAcDk, 38 métodos reancorados em quatro arquivos com seis alterações de comportamento. Em src, 6.825 revisões, 1.257 alteradas, 76.261 chamadas e 4.637 grupos com 12.826 ocorrências. Em conjunto com interfaces, 7.766 revisões e 1.462 alteradas. Usar o analisador `--calls` e review.py em árvore limpa. Os onze métodos exclusivos da variante local continuam separados.

Compilação da cópia limpa 054955.rm28vFIL, `cargo check --offline --locked -j1 --lib --tests --features keystore,counter-audit,telemetry,rust-window,alloc-profile` com CARGO_INCREMENTAL=0. Sucesso com avisos. Correspondência das duas cópias de src em 055043.7Md0yfM1. Preservação dos 52 trechos locais de 18 arquivos em 055043.MG37nhPi. Não há medição de latência integrada, comparação visual ou demonstração de equivalência Android neste resultado.

## Ferramentas

Verificação após 74d13878 em 054304.bZbbNoW7, 4.904 fontes elegíveis presentes, sem pendência. O escopo de Settings foi consultado novamente após uma escrita concorrente invalidar a assinatura da primeira consulta. O processamento via ctx_execute consolidou contagens dos inventários e isolou os métodos exclusivos da árvore local. A conferência direta cobriu linhas de edição, estado das duas versões e causas dos erros. RTK global registrou 4.423 comandos e 45,5% de economia estimada. O MCP da sessão registrou 608 chamadas, zero bytes poupados. A contagem de fontes indexadas não mede a participação das leituras.
