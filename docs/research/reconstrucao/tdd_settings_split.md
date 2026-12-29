# AET-245 · Página de perfil e fronteiras do Settings

## Antes do corte

Base 400d877a. A análise de [CLI e Settings](proxima_cli_d204.md) identifica o estado em model.rs:386–472, a invalidação de show e answered e os usuários da janela. Uma única thread AppKit detém a tabela de alvos. O worker recebe Job pelo canal e devolve Answer. Não cruzar o limite com a própria vista, o empréstimo da tabela ou identificador mutável. Preservar o serial monotônico e a comparação de pacote, ação e serial em finish. O Core continua decidindo a elegibilidade.

* SETX1. Renderizar profile_card com o método real em cópia privada. Um nome sintético longo permite isolar alocações do pacote de strings de aparência. A página com estado Off tem três alvos ativos e hoje materializa o mesmo pacote três vezes. Exigir uma cópia no total, zero enquanto só aguarda e zero pedidos durante o desenho. Compartilhar apenas dentro dessa página, sem cache entre seleções.
* SETX2. Executar o ramo de perform com canal fechado e canal presente. Uma tentativa de envio por ação aceita e nenhuma repetição depois de erro. A lista de alvos deve poder ser invalidada durante o redesenho. Troca de página antes do clique não pode aceitar o alvo anterior.
* SETX3. Resposta atrasada após recarga e retorno ao mesmo pacote. Rejeitar a resposta anterior mesmo com o mesmo verbo. Conservar a recusa a mudanças depois de resposta desconhecida e exigir consulta explícita. Não reexecutar comandos de resultado incerto.
* SETX4. Composição da janela e modelo. Uma única definição de classe, callbacks no pai e um único canal de trabalho. Separar inicialização da janela, exibição e gerenciamento, deixando no pai os helpers comuns às páginas. Preservar o caminho de include_bytes para a marca. Provas históricas inteiras no novo mod.rs. Adaptar somente montagens das provas PS e SET de campanha.

A alternativa de remover o pacote do alvo e confiar apenas na página atual perde a verificação de origem. Arc para cada botão criaria um contador independente por alvo. Usar Rc local criado somente para o primeiro botão habilitado. Manter a identidade enviada à thread como valor próprio, sem afetar a API do modelo. Reversão conjunta da fachada, módulos filhos e caminhos dos pilotos. Nenhuma nova opção de runtime.
## Conferência

R245-SETX1–3 erraram a montagem em 035321.7zFAuqzV, 035322.wybsk3da e 035322.8NfAjBe3 por capturar Profile em Job. Após ancorar no enum Target, SETX1 mediu três alocações grandes na testemunha de 4.093 bytes em 035332.ZT8Ei3TD, SETX2 e 3 já conservavam o comportamento em 035334.xgWRCA2v e 035335.vvF1yNJS. SETX4 recusou o monólito em 035322.otjQEnbI.

Green na ordem 035411.JQE4sjZM, 035411.GvUPhoZ7, 035412.zfSb0BXY e 035412.9OlCzpU1. Agora uma alocação grande para três alvos ativos. Zero enquanto aguarda. O contador exclui realocações e strings menores. Não mede o heap completo de uma janela. A página guarda Rc<str> por desenho. O botão envia ProfileRequest com String própria e preserva a decisão de página e pacote. Os casos PS1–4 em 035412.O8JhRRc2, 035413.ybQNKN1A, 035413.QdkcyiDZ e 035414.0OKeJ0oC e SET1–2 em 035414.AS0h70tu e 035414.68AaixSg também passaram.

Settings com AppKit compilou nos checks --tests e normal 035426.MH7qOMKa e 035428.wSzOrsw9. O primeiro rustfmt --check 035429.c7PG1Zlb encontrou diferenças nos módulos e em código anterior, inclusive testes congelados. Formatei os quatro filhos novos e conferi em 035501.rgPUM7lY. As fachadas ainda têm diferenças de estilo preexistentes. Sem abrir janela, simular sucesso de uma ação real ou ativar perfil. Após a formatação o [registro conjunto](metodos_400d877a.md) cobre as repetições. Prefixo local run-20261229-, macOS 27.0, rustc 1.100.1 e Python 3.11.6.
