# Tradução, sugestões e instalação de completion

Plano sobre 58a3a4a5. [Revisão](revisao_cli_language.md). A execução usa seletores individuais tests.reconstrucao.cli_language.CliLanguage.test_NOME. Não iniciar a suíte anterior, não instalar nada no HOME real, não executar nenhum comando traduzido. Reversão isolada por função se o diagnóstico ou a ordem dos dados ou efeitos divergir.

- CL1 prefix. Exercitar complete com vocabulário real, lista de admitidos e containers sintéticos e aliases duplicados. Contar alocações quando nenhuma palavra de topo casa e chamadas de stem e package. Manter comparação ASCII sem copiar as duas strings, preservar caixa não ASCII, não cortar caractere UTF-8, impedir cláusula já usada, manter ordem e precedência. Sem cache de inventário, sem alterar o limite de 64 entradas nem seguir caminhos a mais.
- CL2 show_task. Exigir show task ID sem pânico no tradutor e em explain, preservando o ID original, a nota e o argv da aba Tasks. Controlar sensibilidade ASCII, espaços, Unicode, consultas desconhecidas e dashboard. Medir alocações de show apps sem normalização redundante.
- CL3 timeout_arguments. Passar call e probe pela tradução e parsers públicos reais, sem executar. for e with timeout não podem consumir o primeiro valor depois da duração. Controlar números negativos, formas curta e longa, posição anterior ou posterior aos valores, excesso, resíduos e limites.
- CL4 activity_duration. Verificar a forma curta e a completa do hold em activity. Manter a precedência de erro da duração. Recusar qualquer sufixo ignorado depois do trecho reconhecido, sem alterar outras rotas ou a ordem de argv.
- CL5 startup_file. Exercitar install em pasta descartável privada, com target_path redirecionado ao diretório do piloto, sem tocar perfis reais. Recusar conteúdo não UTF-8, erro de leitura e link pendente. Somente ausência real permite criação exclusiva. Manter link para arquivo legível válido, conteúdo anterior, idempotência e corpo dos scripts bash/zsh. Deixar o caminho dedicado de fish inalterado.

## Red

Mac arm64, macOS 27, rustc 1.100.1 edição 2024, Python 3.11.6. Executar uma vez por nome `~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -ec 'umask 022; exec nice -n 15 python3 -B -m unittest -v tests.reconstrucao.cli_language.CliLanguage.test_NOME'`. Cada executável vive apenas no TemporaryDirectory de selecao.pilot. Prefixo dos logs locais `run-20261229-`. stderr e exit.txt conferidos com Context Mode.

| Foco | Red, código 1 | Observação sintética |
|---|---|---|
| CL1 | 002816.CNihygVd | 153 alocações novas no prefixo de topo sem acerto. Nove acessos ao stem e quatro ao pacote em cinco admitidos para uma única sugestão admitida, uma consulta de containers. |
| CL2 | 002748.dZ8Ha8Ev | Acesso ao índice dois com dois elementos. |
| CL3 | 002755.Ib72eKJZ | Perdeu o argumento 1 e conservou somente -2. |
| CL4 | 002802.0b9rZgqz | Aceitou resíduo após for 5m. |
| CL5 | 002805.ghvqJM03 | Perdeu texto não UTF-8 e criou o destino de link pendente no diretório sintético. |

002747.7jR438Th falhou na declaração de visibilidade do módulo de vocabulário extraído. O piloto colocou pub depois de #[path] antes de obter o Red de CL1. Nenhuma prova usou o HOME pessoal. Os dados dinâmicos de CL1 são dublês locais e CL5 troca o resultado de home_dir pelo diretório descartável.

CL6 test_startup_replacement, extensão planejada antes de alterar install. Durante replace_block o piloto troca o arquivo por outro de mesmo tamanho, entre leitura e abertura antiga para sobrescrita. Exigir erro e preservação dos dois conteúdos. Na via existente abrir uma só vez para ler e escrever, validar a versão pelo caminho antes de gravar no FD mantido. Não truncar antes da escrita.

## Green e Refactor

CL6 Red 003331.TqvHtNv4, código 1, demonstrou escrita na entrada substituta. Os doze focais seguintes saíram com código 0 e uma prova cada, conforme saída original e exit.txt.

| Caso | Green | Refactor |
|---|---|---|
| CL1 | 003346.B5DLqeXW | 003417.oOflJwYN |
| CL2 | 003348.if6MW9Rp | 003420.o80TUdYm |
| CL3 | 003349.0eY9lhiN | 003425.bi25FaUf |
| CL4 | 003352.YyvHCFYs | 003429.9UQbwcpD |
| CL5 | 003353.QKV5aGc9 | 003431.jMwm8FJY |
| CL6 | 003354.tJKoeyGr | 003433.ZNaireDM |

- CL1. complete mantém o veto a cláusulas já usadas. matches_prefix compara bytes ASCII sem cortar uma str entre bytes de um escalar. compute_raw filtra pares antes de criar candidatos. dynamic_apps usa o stem uma vez e o conjunto empresta os nomes no escopo do pedido. dynamic_environments e complete_paths mantêm os filtros, inclusive o componente folha sensível à caixa. Resultado no mesmo exemplo de topo sem acerto, zero alocações novas. Na lista dinâmica, cinco consultas de stem e uma de pacote, sem nova consulta de containers. Conferência mecânica dos literais de context.rs encontrou todos os 242 originais e uma ocorrência a mais de keystore em cfg. Não houve medição da latência de shell ou de I/O real por sugestão.
- CL2. parse_show guarda até cinco vocábulos fixos em pilha e deixa o dashboard receber toda a entrada, inclusive consultas longas. parse_show_dashboard empresta tokens já normalizados. O ID de task é o segundo argumento do recorte. explain conserva a grafia e a limitação de abrir apenas a aba. Em show apps, cinco alocações novas para os dois vetores e três textos de saída.
- CL3. parse_call_or_probe avança a partir do valor sem contar duas vezes o conector. Os dois argumentos chegam na ordem e o parser de destino recusa excesso e resíduo. O teste usa o parser de args com a constante de dois argumentos do contrato. Não chama a biblioteca.
- CL4. parse_activity exige fim após duração reconhecida e validada. O erro novo é `Unexpected trailing arguments after activity duration.` Mantém a precedência do erro de limite.
- CL5–6. install delega perfis compartilhados a update_profile. Um único descritor lê e escreve o arquivo regular. O caminho é conferido por dispositivo, inode, tamanho, mtime e ctime com nanossegundos antes da escrita. Versão trocada é recusada e nenhum dos dois arquivos simulados muda. Um perfil idêntico dispensa escrita. Na falta, create_new falha diante de symlink pendente ou entrada criada enquanto isso. O link para perfil existente continua apontando para o mesmo arquivo. Fish dedicado não usa essa rotina.

Não há exclusão contra editor agindo no mesmo inode após a conferência. Uma substituição posterior de caminho não redireciona o descritor, mas a atualização ainda pode atingir o arquivo original já renomeado. A escrita seguida de set_len não é transação e pode falhar parcialmente. Ausência de necessidade de truncar não elimina o requisito de leitura e escrita no mesmo arquivo. Nenhum dado pessoal foi lido ou escrito, nenhum script de shell foi executado. A prova não cobre instalação real, compilação Cargo, legado ou baseline.
