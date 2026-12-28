# AET-250 · custo da troca de atividade

Base de investigação `19d73da1`. O [piloto R250-SW](../../../tests/reconstrucao/switch_cost.py) cobre a escolha de janelas e a ordem das interações na [troca de atividade](../../../src/subsystems/android/display/window_session/switching.rs). A fachada [window_session.rs](../../../src/subsystems/android/display/window_session.rs) conserva o processo admitido, a pilha de janelas, os canais, os registros de posições vagas e o bloco de testes existente. A visibilidade de `switch_activity` permanece limitada a `crate::subsystems::android::display`.

## Fluxos e trabalho por chamada

Linhas de origem anteriores à extração. O inventário de chamadas apontou as arestas entre os quatro métodos. A leitura das condições e das implementações de foco e apresentação determinou os efeitos que não podem ser combinados.

- `window_manager.rs:413–437` confere os objetos do parcel e colisão com callbacks da sessão. POP_ACTIVITY e POP_SEE_THROUGH trazem retornos diferentes. O código traduz PermissionDenied em recusa de autoridade e os demais erros em exceção de estado. Alterar a precedência das falhas seria observável.
- `WindowSessions::admit` 503–527 rejeita PID ou token já registrado. `owns_handle` 1062–1071 cobre tokens ativos, clientes, fundos e vagas. A verificação de colisão de next no avanço continua separada da busca do token anterior. A volta precisa aceitar o token já retido abaixo. O índice do processo só vale na chamada exclusiva, sem alterar o vetor de processos. `revoke_process` pode mover o último registro ao remover outro. Não se guarda índice entre chamadas.
- `switch_activity` 655–817 sempre buscava a última janela flutuante mesmo quando o resultado seria descartado na volta. A nova rota de retorno com stayed vai direto ao pai visível. A volta comum e o avanço sem flutuante usam iterador reverso filtrado por PID, UID e ausência de diálogo. A primeira base resolve também a atividade que terminou em onCreate sem adicionar janela. No retorno normal a segunda deve pertencer à mesma sessão, ter o token de fundo pedido e canal íntegro. Só depois são conferidas as bases restantes. O pai já validado satisfaz o predicado das demais. A ausência de base é ResourceBusy. Uma pilha inconsistente invalida announced para permitir nova tentativa.
- No caminho sem desenho, `undrawn` 262 evita operações de cena, preservando a cobertura dos diálogos e a retirada da espera. Com desenho, `is_overlay` 282 exclui overlays e a seleção restringe o dono e a base. Antes, any procurava o primeiro diálogo e filter repetia as mesmas verificações. Agora o próprio laço registra se cobriu algum, mesmo oculto. A base recupera foco da cena uma vez, depois das ocultações e antes da conferência de apresentação, latch e permissão de entrada.
- `cover_floating` 822–896 preserva a tentativa adicional quando o apresentador ainda precisa retirar a flutuante. A seleção da última flutuante usa `is_floating_activity` 274, com atributos de base e vínculo de diálogo. Uma falha ao ocultar após watch exige forget do novo token. Só após o sucesso o segundo laço transforma a flutuante em base retida. Fundir esses laços deixaria janelas já modificadas se outra ocultação falhasse. A atualização do processo reutiliza o índice original.
- `leave_floating` 900–954 procura a última base do dono e valida a visibilidade, o token retido e o canal antes de ocultar o topo. Entre ocultação e reapresentação ocorre forget. `holder` 2253–2263 seleciona o último diálogo visível ou a própria base. O foco pode usar o canal diretamente apenas se a autoridade permitir. O processo é o identificado pelo token, sem nova busca por PID e UID.
- `uncover` 957–977 foi movido sem mudar o corpo. Restaura a base e os diálogos do token e da superfície, exclui overlays, limpa o layout e mantém o canal para o próximo relayout. O método não recebe uma autorização mais ampla com a extração.

## Efeitos indiretos mantidos

`activity/authority.rs:327–333` delega watch e forget ao HostService, com o próprio handle como cookie. `display/window_authority.rs:398–445` verifica revogação ao mostrar e ocultar e exige o dono da superfície ao transferir foco. `permits_input` 190 verifica revogação, foco e a autorização da cena com camada, UID e PID. `display/input_dispatcher.rs:142` cancela o gesto ao perder foco antes de publicar. Uma falha de foco após confirmar a ocultação não desfaz a atualização de token. A falha de ocultação anterior à confirmação, por sua vez, retira a vigilância recém-criada. São fronteiras de efeito distintas.

## Prova isolada

macOS 27.0 arm64, rustc 1.100.1, edição 2024, Python 3.11.6. Cada método de SwitchCost compila e executa um piloto em processo privado. O piloto extrai os quatro métodos, admit, owns_handle, holder e os predicados de janela. Os dublês de aplicação, canal e cena registram efeitos em vetor previamente reservado e podem falhar em uma ação escolhida. A montagem não substitui prova de composição do módulo, parcel, publicação Binder, entrada real, fence ou GPU.

- **R250-SW1** · `test_return_stack` na linha 168. Retorno sem janela, troca com pai coberto, canal quebrado, sessão divergente, fundo incorreto, inconsistência abaixo, pilha vazia e rejeições de token. A medição envolve a única troca de retorno bem-sucedida com duas bases, depois da preparação. Usa o [contador de alocações novas](../../../tests/reconstrucao/allocations.py), que exclui realloc.
- **R250-SW2** · `test_dialog_cover` na linha 206. Com base, diálogo, overlay e diálogo de outro UID, conta chamadas a is_overlay e verifica a sequência de ocultação e transferência. Cobre também diálogo não mostrado, transparência, base não desenhada, entrada negada e falhas em hide e focus em lados opostos da confirmação. Não pretende medir a duração de uma dessas ações.
- **R250-SW3** · `test_floating_owner` na linha 249. Dois processos, colisões de PID e tokens incluindo vaga, avanços e retornos flutuantes, ocultação com falha e canal inválido. Conta início de iteração em processes e chamadas ao predicado flutuante. Avançar mantém a consulta de colisão de next além da identificação do processo. Retornar requer apenas identificar o processo.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask 022; exec "$@"' focal python3 -B -m unittest "tests.reconstrucao.switch_cost.SwitchCost.$metodo"
```

## Evidência e limites

Prefixo dos registros locais `run-20261228-`. Cada Red retornou 1 no unittest com 101 na asserção final do piloto. Os controles de ordem e de recusa passaram antes da verificação de custo. Cada Green e Refactor retornou 0 com um caso.

| Caso | Red | Green | Refactor | Observação inicial e final |
|---|---|---|---|---|
| R250-SW1 | 184715.GMUlmwjV | 184856.8TslNh0s | 185040.8XuZrzW7 | Alocações novas e consultas de flutuante (1, 1) → (0, 0) |
| R250-SW2 | 184718.jyp1wZRz | 184859.fbyw5i5w | 185042.NJ2488Qg | Consultas de overlay 5 → 3 |
| R250-SW3 | 184720.1GfbXAKf | 184859.g1XcJByZ | 185043.aXeVC72V | Percursos de processos no avanço 3 → 2, na volta 2 → 1, consultas de flutuante na volta 1 → 0 |

Na revisão final, a iteração de bases entrega a posição e a referência juntas. A classificação see_through é feita uma vez. Os comentários documentam estabilidade do índice e precedência do erro do pai. Linhas finais de switching.rs · switch_activity 7, cover_floating 172, leave_floating 249, uncover 306. O corpo de uncover permaneceu idêntico.

SHA-256 conferido antes da primeira gravação de produto e ao final. O piloto `tests/reconstrucao/switch_cost.py` permaneceu em `4c4ea168cb9c4cc77dd22da42869a6e4563bc774663340334208022139e33883`. O legado `src/subsystems/android/display/window_session/tests.rs` permaneceu em `3982a2cb3786377b0b6b9fc390b064b9b68a6bb46c53ff66143bb9bd04cc8ec4`.

Nenhuma interface administrativa ou opção de configuração mudou. A reversão pode restaurar os quatro métodos no módulo pai e retirar a declaração privada. Não foi executado Cargo, caso legado, teste diferencial, benchmark de abertura ou prova integrada de entrada por esta unidade.
