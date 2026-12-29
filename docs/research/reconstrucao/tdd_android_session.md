# AET-252 · E58 · Sessão hospedada

## Plano sobre 08e473cb

`src/core/app/activity.rs:536` chama `tools/android_session/hosted.py:82` que executa `session.py` por caminho. O mesmo script é carregado pelo laboratório, cujo ramo lê cenários legados. A entrada, o conjunto de argumentos, os arquivos lock, a ordem de recusas e os cenários são contratos. `tools/release/package.sh` prepara o binário e restaura o runtime, sem uma lista própria destes scripts. Testar árvore mínima isolada com os dois locks de visual-probes e outro cwd. Isso prova o recorte copiado. A distribuição assinada requer verificação separada.

- `start_audio_policy:1472`, `start_netd:1574` e `start_health:1818` entregam uma ponta a `process:152`. O último não tem flags. Há três cópias de fileno → enter_context → close, cada qual perde o fechamento imediato se a entrada falha. Centralizar só a posse em `transport.py`. `process` conserva a validação de argv, o dup no Core e a lista explícita para subprocessos. O [ExitStack](https://docs.python.org/3/library/contextlib.html#contextlib.ExitStack.enter_context) assume a saída após entrada bem-sucedida. [pass_fds](https://docs.python.org/3/library/subprocess.html#subprocess.Popen) define os descritores adicionais do filho. Fechar a referência do pai também na recusa. Não estender a autorização. IVold tem admissão e mídia, installd valida armazenamento e rótulos. Os dois lançadores são do Lab, inclusive o fileno repetido da admissão em IVold. Preservar esses cenários e observadores nesta fase.
- `exercise_readiness:3346` mistura classificação com áreas e leitura do ambiente. Extrair classificação em `readiness.py`, manter o predicado público e a consulta condicional à variável no chamador. Medir tamanho e consultas ao catálogo por pedido. Preservar recusa de instalação ao reabrir, no Lab ou com digest estranho. O seletor não autoriza payload.
- `parse_profile:4932` constrói parser, admite entradas com efeitos e valida serviços. Mover gramática e verificações puras para `profiles.py` com descrição e limites recebidos. Manter a ordem em torno de stdin, credenciais e validação de catálogo. Usar [run_path](https://docs.python.org/3/library/runpy.html#runpy.run_path) por caminho absoluto irmão, sem alterar sys.path ou injetar o namespace da sessão.
- R252-SES1–3 exercitam cada entrada real com socketpair e trabalhador local controlado. Conferir marcador, vida da duplicata, EOF e recusa sem vazamento. SES4 percorre formas, modos e catálogo com contadores. SES5 verifica CLI, grupos e primeira falha. SES6 carrega cópia isolada com nomes homônimos no cwd. Sem boot, fixture de aplicativo, autoridade nova ou configuração para Settings. Reverter adaptadores e montagem em conjunto se divergir argv, diagnóstico, propriedade ou entrada.
## Achado antes do segundo corte

SES6 encontrou terceiro insumo obrigatório, `src/subsystems/android/admitted-apps.lock`. Corrigir a árvore copiada mantendo a recusa quando o registro falta. `admitted_rows` em 08e473cb lê `signed.lock` uma vez para cruzar digest e nome com cada pin e outra no início para `FIXTURE_FILES`. São seis fixtures e seis pins. O laboratório também reabre tabelas explicitamente. SES7 mede uma leitura de cada arquivo na entrada e exige releitura explícita, ordem, SDK 35, rejeição de pin ausente ou ambíguo e separação do terceiro. Construir as duas projeções na mesma passagem. Um índice transitório de pares deve manter a multiplicidade. SES8 cobre o curto-circuito do seletor público antes de tocar em pedidos de modos incompatíveis.
## Evidência de 29/12/2026

macOS 27.0 arm64, Python 3.11.6. Cada ID foi chamado isoladamente por `python3 -B -m unittest tests.reconstrucao.android_adapter.AndroidAdapter.test_<nome>`. Recibos locais sob run-20261229-. Na primeira rodada, SES1–3 leram o FD uma vez e fecharam zero vezes na entrada recusada. Na última, uma leitura e um fechamento em sucesso e erro. Marcadores A, N e H e a lista exata de argumentos passam pelo validador real de `process`. A duplicata permanece utilizável até a saída da pilha, depois há EOF. O trabalhador é um gerenciador de contexto controlado. Não mede o processo remoto nem o backend de subprocesso do Lab.

| ID | nome | Red | Green | Após refatorar |
| --- | --- | --- | --- | --- |
| 1 | audio | 041024.cQJ47Qsa | 041107.geYS9bcX | 041353.A0XlJqi8 |
| 2 | netd | 041025.wjxXKhEw | 041107.wrpq74M8 | 041354.zFgE71lh |
| 3 | health | 041025.ABvIccGL | 041108.ViFKLrgq | 041354.Wn7O7AXn |
| 4 | selection | 041025.jsy9lCce | 041108.cHAGX3H0 | 041355.tcqOVrws |
| 5 | profile | 041025.2TbykSWo | 041108.nxc8qnAZ | 041355.JguciDgm |
| 6 | bundle | 041025.Q99QMVEI | 041149.poqwHQ1f | 041355.EpiJbdJm |
| 7 | tables | 041149.4GIDzQmj | 041244.BElZ40Wh | 041355.Ge9JVRxY |
| 8 | short_circuit | 041150.o9gHdVxf | 041244.PWLh2j4Q | 041356.9NrWr6zK |

SES4–6 começaram com símbolos ou arquivos ausentes. SES4 percorreu 320 combinações e pedido ausente, até uma leitura de comprimento e uma consulta por caso. SES6 encontrou em 041108.uUdyQnuT a ausência do registro de terceiros na montagem. A cópia final inicia com três tabelas e falha sem a terceira. SES7 detectou duas leituras de signed.lock. Agora a entrada lê cada tabela uma vez e o pedido explícito lê de novo as três. SES8 encontrou uma leitura de comprimento antecipada na primeira extração. A recusa por modo, reabertura ou Lab voltou a preceder essa leitura.

Em 041411.b3TOLABh, comparação AST de `parse_profile` com 08e473cb, reinserindo no lugar das três chamadas os corpos de arguments, validate_dependencies e validate_services, removendo docstrings e retorno auxiliar e substituindo nomes dos três parâmetros de descrição e espera. Iguais as 167 instruções na ordem original, incluindo 90 declarações de argumentos e 69 pontos de diagnóstico. A seleção de testes não inicia o driver legado.
