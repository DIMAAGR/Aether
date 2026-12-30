# AET-248 · Supervisão, eventos e IPC de sessão

[Contrato de snapshots](../docs/research/reconstrucao/core_onda2.md#contrato-de-snapshots-do-qgk-e-revisão-paralela) · geração e recursos em core/contracts, políticas de aquisição e ordenação mantidas nos serviços. Cobertura de schemas 1 e 2 com produtores e leitores.

Plano integrado Core 44–46 e 65–68. Extrair para contracts a relação entre geração, consumidores, recursos, fechamento e estado dos dois snapshots QGK. Emissores e leitores usarão o mesmo contrato sem depender das implementações dos serviços. Controles de contagem acima de 64, fechamento com recurso vivo, estado divergente, razão errada, falha de escrita e ida e volta. Preservar relógio, formato, limites e ordem do leitor. Reverter consumidores e módulo juntos se houver divergência.

[Linux 621–632](../docs/research/reconstrucao/rodada_linux.md) · forma canônica de UUID em foundation, política de emissor preservada. R241-LR6 e seleção em `3EkiWXxb`, sete testes nativos de ashmem em `fco77YXP`.

[Observação IHealth](../docs/research/reconstrucao/core_onda2.md#core-65-a-68--observação-de-saúde) · manter perda explícita de linha parcial e serviço independente da entrega da telemetria.

[Publicação da sessão](../docs/research/reconstrucao/core_onda2.md#core-25-a-38--propriedades-de-sessão) · ordem da lista e validação da área preservadas. Piloto de coleta usa constantes efetivas do runtime.

[Resultado da revisita 12–24](../docs/research/reconstrucao/core_onda2.md#core-12-a-24--espera-supervisionada) · supervisor mantém o filho sob guarda no timeout. Políticas locais de prazo e saída preservadas.

Plano da revisita Core 12–24 da AET-241. Centralizar no supervisor da aplicação a espera de `Running` sem captura, hoje repetida em política, serviços, instalador e artd. Exercitar prazo zero sem encerrar o filho e saída não zero com diagnóstico. Manter sondagem, autorização, sinais, captura e handshake nos donos atuais. Reverter em conjunto adaptador e chamadas se houver divergência.

[Snapshot de aplicação](../docs/research/reconstrucao/core_onda2.md#revisita-core-2-a-11). Seleção única para congelamento e conferência da projeção.

Revisita das linhas 2–11 da fila Core. Em app_snapshot, separar a seleção das linhas do classpath da validação inicial. Comparar a projeção congelada por ordem e bytes, preservando rejeição de duplicatas e diferenças de metadados. Medir alocações novas no piloto com manifesto válido e linhas extras. Não dispensar a reabertura nomeada após clone.

[Estado de filhos](../docs/research/reconstrucao/core_onda2.md#core-418-a-426). Repetição limitada a Interrupted, preservados status e erros de posse.

Plano 418–426. Ampliar a observação não bloqueante de Running em services/supervision para devolver o estado de saída e repetir apenas Interrupted. Migrar observações de processos, amostras, serviços, artd, servidor, instalador e caminho direto. Manter sinais, prazos, verificação de status e coleta nos consumidores atuais. Piloto com interrupção seguida de saída, filho vivo e ECHILD. Não usar sinal para inferir posse. Verificar pilotos de supervisão e testes nativos. Reverter junto com os sete consumidores.

[Evento de parada](../docs/research/reconstrucao/core_onda2.md#core-410-a-417). Eliminada a reconversão do nome no pedido de parada.

Plano 410–411. Transportar ChildEvent do reconhecimento do serviço até a amostra de parada. Provar nos cinco serviços e no papel desconhecido que o contrato de texto permanece estável. Manter coleta do filho mesmo se o registro falhar. Reversão local em Service e no piloto de diagnóstico.

[Vínculo de imagem](../docs/research/reconstrucao/core_onda2.md#core-401-a-409). Precedência de erros e retorno serial cobertos. Controle de apresentação pendente.

Plano 401–409 e QuickCore. Manter a transferência de controle na thread dona. Em `quickcore/settings.rs`, testar a coleta de uma verificação auxiliar do JAR em paralelo com o manifesto. Exigir coleta mesmo após falha do manifesto, precedência do erro primário, falha do JAR adiada até o vínculo e fallback serial se a criação falhar. Propagar `stages::link`, preservar permissões e relógio do provedor. Reversão pela chamada serial anterior. Comparar primeiro quadro em laboratório antes de promover release.

[Medição QuickCore](../docs/research/reconstrucao/core_onda2.md#core-394-a-400). Abertura completa e pressão de memória pendentes.

Experimento QuickCore da onda 2. Em processos novos, comparar `permission_source` e `core_defaults` em série ou com um auxiliar de escopo limitado. Usar imagem local verificada, medir intervalo, CPU e pico RSS do processo separadamente com ordem alternada. Reprovar falha de qualquer entrada. Sem antecipar grants, tabelas, timestamp do provedor ou inicialização de Binder. Não extrapolar o recorte para o boot.

[Captura limitada](../docs/research/reconstrucao/core_onda2.md#core-387-a-393). Preservadas a drenagem e a supervisão do filho.

Plano 387–393 da AET-241. Verificar o transporte de spans e a coleta final dos dois pipes. Para `supervisor::finish`, `retention::tail` e `app_launcher::codesign`, compartilhar em `shared/codecs` a conversão de bytes próprios compatível com Rust 1.85. Provar reutilização pelo endereço no limite de captura e comparar bytes incompletos com a conversão padrão. Preservar drenagem, erros, timeout e assinatura. Reversão conjunta dos três pontos e do codec.

30/12/2026 · [Volumes 367–371](../docs/research/reconstrucao/core_onda2.md#volumes-e-entrada-única-do-apk). R248-VOL1 aprovado com as duas origens de Settings e com a trava de volume preservada.

30/12/2026 · Plano Core 367–371. Reutilizar o espaço de composição dos nomes de Settings nos dois caminhos da Lease. Pilotar as 16 consultas da origem nativa, recusar competidores, repetir conferência do volume e limitar alocações do caminho válido. Preservar global, secure, system e config, o caráter opcional de config, as provas de versão e a retenção da trava pelos descritores. Sem cache entre aberturas.

30/12/2026 · [R248-ROOT1/2 e R248-SLOT1/2](../docs/research/reconstrucao/core_onda2.md#transferência-única-por-geração). Revalidação nos dois regimes e entrega única do recurso durante toda a geração. Os consumidores continuam responsáveis pela E/S.

30/12/2026 · Plano R248-SLOT1, Core 364–366. Em cada geração, a entrega do leitor installd e o preparo de pacotes têm um produtor vencedor e uma única retirada. Compartilhar essa invariante sem I/O em core/foundation/synchronization.rs. Compor OnceLock e Mutex da biblioteca padrão. Manter os erros, volume e protocolo em app/activity. Testar vínculo repetido durante preparo, falha após consumo, concorrência, descarte e independência entre gerações. Não alterar executor ou agendamento. Reverter o recorte em conjunto se mudar ordem de recibos ou propriedade.

30/12/2026 · Plano Core 356–363. Consolidar no InstalledCode a comparação das raízes CE/DE nos caminhos direto e gerenciado, mantendo o metadado da versão recebida por cada um. Revalidar código e raízes antes do comprovante, depois dele e após preparar a projeção. Testar troca das raízes em cada etapa, descarte do preparado, contagens de revalidação e erros de recibo. Preservar a ordem, o dono dos descritores, o canal e as medições de open.installd_receipt. Reversão conjunta em code.rs e dispatch.rs.

30/12 · [R248-LPR1](../docs/research/reconstrucao/core_onda2.md#reserva-e-processo-de-lançamento) seleciona o processo antes da projeção de bibliotecas. A recusa interrompe o lançamento. Sem opção configurável nova.

30/12 · [R248-CAR1](../docs/research/reconstrucao/core_onda2.md#confirmação-do-processo-adicional). O processo só é liberado após confirmação de posse pelo leitor Binder. Medir o intervalo companion.binder sob pressão.

30/12 · [R248-ACH4](../docs/research/reconstrucao/core_onda2.md#ativação-de-artd). Falha ao instalar leitor revoga a geração oferecida. Reutilização da ocupada preservada.

30/12 · [R248-DIR1](../docs/research/reconstrucao/core_onda2.md#binder-direto). Terceiro consumidor de collect_scoped. Recusa da thread preserva fim do avaliador e dispensa o cliente.

30/12 · [BDM4 e OBS4](../docs/research/reconstrucao/core_onda2.md#coordenação-de-monitores-por-operação). Avaliador e broker consomem collect_scoped. Recusa parcial e pânicos múltiplos verificados.

30/12 · [R248-OBS1–3](../docs/research/reconstrucao/core_onda2.md). O adaptador usa a guarda compartilhada do Core desde o spawn. Falha de instalação, espera, EOF e coleta verificados. Prazos e falhas secundárias seguem abertos.

Em andamento desde 28/12/2026 na [AET-241](241-reconstrucao-core.md). Integra o [plano aprovado para implementação](../docs/research/reconstrucao/plano.md). Responsável técnico — Composição e supervisão. Dependências — AET-246, AET-247.

## Fronteira e execução

app_worker, neighbors, worker e binder_policy repetem E52, E57 e E59. Close encontra FIFO cheia e EOF pode preceder a liberação. [Análise do recorte](../docs/research/reconstrucao/encerramento.md) e [migração por origem e consumidor](../docs/research/reconstrucao/indices/migracao.tsv). Consultar também os [destinos sem origem anterior](../docs/research/reconstrucao/indices/novos.tsv).

Separar preparação, posse do filho, confirmação, retirada e join. Reutilizar validação de byte e construção de comando sem compartilhar efeito ou protocolo.

## Contraprova e recuperação

R248 · Saturar canal e pedir Close duas vezes. Injetar byte inesperado, EOF precoce, filho parcial e cancelamento enquanto chega evento de outra geração.

Um barramento global perderia a ordem local. Drenar sessão antiga, confirmar término e restaurar produtor e consumidor juntos.

## Critérios de aceite

- Cada solicitação recebe resultado verificável no prazo. Zero confirmação falsa e zero FD, monitor ou filho abandonado. Rejeitar geração antiga sem atingir a nova.
- Antes de implementar, registrar o Red de cada comportamento. Usar só o caso novo exato em Red, Green e Refactor e verificação rápida de compilação. Registrar fixture, ambiente, revisão, esperado, observado, custo e logs em cada passagem.
- Aplicar a [matriz de validação](../docs/research/reconstrucao/matriz.md) e documentar bloqueios, repetições, reversão, impacto na CLI e Settings e diferença frente à abertura. Atualizar a tarefa, o quadro e o diário. Não alterar expectativas legadas.

## Evidência

Fase 3 autorizada em 28/12/2026. Validação integral e aceite pendentes.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_supervisao.md). Guarda comum desde o spawn e monitor vinculado ao escopo. Confirmar cancelamento, prazo e saturação reais.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_stop.md). S4 a S9 aprovados. Uma sonda antes da inscrição e outra após. A confirmação exige envio bem-sucedido. Pendentes cancelamento forçado, saturação e geração.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_cancel.md). Confirmação de posse antes do sinal. Três pilotos novos e dois controles de coleta verdes. Sem prazo garantido para recusa permanente.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_diagnostic.md). Diagnóstico separado por responsabilidade. Mesma primeira exceção em cada fragmentação, nenhuma revalidação de UTF-8 após a decodificação. Testes anteriores preservados.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_posix_watch.md). Janela e ANGLE usam a fila comum. Tratados ESRCH na inscrição, EINTR e perda de posse. Quatro filhos reais sem janela ou porta Mach.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_supervision_text.md). Onze cenários mantiveram a causa e o recibo. Cada erro agora é formatado uma vez.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_guest_budget.md). VIEW6 verde. Preserva a primeira exceção completa e o cursor sem aguardar indefinidamente o fim de arquivo sob produção contínua. Falta integração com a fila real.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_retention.md). RET1 e RET2 verdes. Queda do stderr não interrompe a gravação filtrada. Leituras privadas compartilham a checagem do descritor. Troca simultânea do diretório ainda sem prova.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_managed_drain.md). O controle confirma a drenagem com stderr fechado. A caminhada reteve a contagem e o primeiro caminho e continuou a detectar erros.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_app_worker.md). AW1–2 passaram. Duplicação apenas na entrega ao apresentador, preservados EOF, recusa, confirmação de vida e byte de liberação.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_activity_root.md). AR1–2 e [VI1–2](../docs/research/reconstrucao/tdd_visual.md) passaram. Decisões restritas ao lease. Falha em wait permanece sem confirmação de coleta.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_session_close.md). CL1–3 passaram. Saturação devolve ResourceBusy em Close e mantém coalescência de Show.

29/12/2026 · [Evidências](../docs/research/reconstrucao/migracao_sessao.md). VD1–3 passaram. Separação do código instalado e da fachada ainda pendente.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_visual_code.md). Contratos de código e dispatch separados com a posse explícita no pai.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_module_identity.md). Os quatro controles sintáticos passaram. A transferência ainda exige conferência pelo compilador.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_binder_migration.md). Corte do domínio Binder com sete origens contendo legado. Listas idênticas antes e depois, WIRE4 passou em 034148.kMItndY6.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_400d877a.md). Separados startup, regime e composição dos processos. Recibo limitado à subárvore de app_worker. Check com keystore passou.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_activity_identity.md). Fachada de activity, bootstrap e provision com seis controles e igualdade de catálogos. Pendente a divisão da composição.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_session_transfer.md). Composição, preparação e coleta separadas, sem diferença de catálogo da biblioteca.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_service_owners.md). Supervisão e pilotos de sessão atualizados. A prova sintética não substitui saída fatal de processo real.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_artd_channel.md). ACH1–3 verdes. Resposta ausente ou recusada consome o controle de artd sem segundo envio.

29/12/2026 · [Evidências](../docs/research/reconstrucao/metodos_be2f97b1.md). Canais privados do ciclo da sessão retirados por um só dono.
