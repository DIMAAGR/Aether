# AET-169 · Conferência da etapa C em ff6bc743

20/12/2026 · Releitura de código e de evidence-run 135510.l7k26IgT (715 aprovados, 14 ignorados). Seis marcações no quadro de [AET-169](../../169-quickcore-autoridade.md). Sem nova execução.

- G5 e último item. Em activity/authority/tests.rs, the_captured_conversation_is_reproduced compara o holder da operação 30, os nós de provedor e conexão e as chamadas de IApplicationThread. Conferir offsets e bytes estáveis pela regra G9.2, excluindo cabeçalho variável e identidades Binder. Em activity/transaction/tests.rs, the_captured_transactions_are_rewritten_byte_for_byte cobre os quatro agendamentos. Em display/display_manager/tests.rs, the_captured_answers_are_reproduced cobre as 17 respostas de display. Igualdade limitada às formas capturadas.
- [G6.6](pacotes-g6.md). user_unlock_query_requires_the_admitted_process_and_a_live_ce_grant cobre user 77, usuário 0, com a concessão CE do processo. Em D acompanhar a saída de Application.onCreate da Fossify e a revogação.
- [G8](settings-g8.md). G8.1 a G8.6 implementados no recorte. A leitura pública LIST_config ampliou o conjunto inicial. Observadores sem consumidor identificado continuam ausentes. Confrontar a geração e os valores em D.
- [G12.4](regimes.md). regime.rs e app_worker.rs entregam InitialActivity. binding_uses_one_display_and_the_live_workers_identity verifica identidade e configuração. Fontes pré-instaladas com mapa nulo. Ainda comparar a inicialização completa.
- [G12.5](janelas-g12.md). O domínio direto autoriza a composição. Em surface_flinger.rs o WindowSlot passa de Reserved a Ready e empresta next_connection ao gerenciador. Testes de window_session cobrem entrega, token remoto, desenho, remoção e morte. A observação manual do build 72 deixa pixels e encerramento em aberto. G9.8 segue pendente.

## Instalação e composição em 20/12

Sobre 90c20a4f, 65/86 itens marcados, incluindo G6, G6.7 e G12.2. A contagem inclui implementação e validação. Não equivale ao aceite.

- [G6.7z](pacotes-g6.md) conecta a instalação descartável ao caminho da CLI. A autoridade de pacotes gera uma única instalação. O verificador da lista não concede lançamento. O pacote e as restrições têm duas réplicas cada. A abertura mantém o catálogo, a testemunha de armazenamento e o primeiro uso da instalação normal.
- G12.2 encerra os dois pontos de G12.2aa. O despachante já produz TouchMode e o caminho aleatório agora tem consumidor no instalador. Em G5–G9 as expectativas restantes estão condicionadas à ausência de keystore e de testes, sem composição visual nesse perfil. Clippy nos dois perfis.
- D deve confrontar Counter e Fossify por caminho e pelo catálogo nos três regimes. Registrar APK e versão, UID, caminho, estado parado e transição única, layout, processos e política, provedor, recibo Metal, fechamento e limpeza. Variar logs completos, sem retenção e benchmark, preservar os controles de troca de volume, negação de acesso, biblioteca incompatível, falha fatal e arquivo truncado. Falha de autorização ou de apresentação reprova o positivo. Exercitar a retirada do volume temporário também na falha.

## Transporte em 20/12

[G3.2](transporte-g3.md) sobre b5a07542. Os quatro controles adicionais exercitam a fila, o único fio da autoridade, as chamadas na pilha original e morte recíproca com o broker local. G3 marcado em C, 66/86. Validação integrada pendente.
