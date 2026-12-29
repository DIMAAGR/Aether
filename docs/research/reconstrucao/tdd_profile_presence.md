# AET-245 · consulta de presença sem ativação

Plano anterior à edição, em 1100ef62 com árvore compartilhada. [Fronteira administrativa](controle_perfil.md). A consulta host deve aceitar exatamente um componente, observar o próprio link final sem seguir o destino e preservar o errno da consulta relativa. A ausência não deve criar arquivo, abrir reserva, adquirir lock ou alocar CString para um nome fixo. A decisão de usar a sonda permanece no dono, fora desta unidade.

* R245-PRES1 ProfilePresence.test_absent. Usar diretório privado temporário e nome de REQUEST_NAME ou, na base, representação C estática idêntica a NAME. Conferir ausência, contagem de alocação nova de Rust, um fstatat por pedido e nenhuma entrada criada. Controle positivo de arquivo regular e paridade do ramo de bytes.
* R245-PRES2 ProfilePresence.test_component. Symlink com destino existente e depois pendente deve retornar o tipo do link e zero alocações no nome estático. Nomes vazios, pontos, barras, NUL interno nos bytes e componente Unix não UTF-8. Nenhum acesso ao sistema de arquivos para nomes inválidos. Red buscado nas alocações, sem atribuir defeito de symlink à implementação original.
* Usar função comum de validação para os caminhos de CString e CStr. Ajustar apenas a montagem das cópias em profile_lock, private_objects, startup_reader e session_close. Não editar asserções ou usar produto convidado. Repetir individualmente os pilotos afetados. Reversão conjunta da primitiva, constante e montagens.

## Implementação e alcance

Em `src/platforms/macos/private_files.rs` a gramática de componente de `component` (138) ficou em `validate_component` (131). A exclusão de NUL interno decorre do tipo CStr ou da construção de CString. `status_of` (605) constrói a cópia terminada do nome dinâmico e delega a `status_of_component` (611). Essa ordem pode alocar antes da recusa de um nome dinâmico inválido, com o mesmo InvalidInput e sem syscall. O empréstimo de CStr evita a cópia. A função valida antes de consultar o descritor relativo, usa AT_SYMLINK_NOFOLLOW e só lê a saída inicializada em sucesso. O erro do host permanece imediato.

`src/core/services/telemetry/activation.rs` (15–16) fornece REQUEST_NAME e deriva NAME em compilação. Nenhuma mudança em Store, Ops, formato ou chamadores. Uma consulta bem-sucedida observa a entrada naquele instante. Não concede acesso, não valida a reserva e não protege contra troca posterior. O consumo efetivo ainda depende da autorização e da operação sob lock. Em caso de ausência, a chamada custa um fstatat quando invocada. O contador mede alocações Rust no trecho isolado, sem estimar custo temporal, trabalho interno do sistema nem frequência por abertura do runtime.

## Execução focal

macOS 27.0 arm64, rustc 1.100.1, Python 3.11.6. Piloto `tests/reconstrucao/profile_presence.py` SHA-256 `ebbd021482cb248aaeae000cbc188c36383d575c39a794e88f475c9d14b09742`. Rustc isolado com libc local e nomes em diretório temporário próprio. Para reproduzir cada seletor individualmente, substituir o nome qualificado no comando abaixo.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" env CARGO_BUILD_JOBS=1 CARGO_NET_OFFLINE=true nice -n 15 python3 -B -m unittest tests.reconstrucao.profile_presence.ProfilePresence.test_absent
```

Recibos locais com prefixo `run-20261229-`. Em Red o adaptador da prova chama a implementação de bytes anterior quando falta a função emprestada. Os dois casos falharam nas contagens previstas com saída 1. Em Green e após esclarecer as invariantes de NUL e tempo da observação ambos saíram 0.

| Caso | Red | Green | Refactor | Observação |
| --- | --- | --- | --- | --- |
| R245-PRES1 test_absent | 024944.cChR5bl0 | 025004.8Sew3FPC | 025019.Pm1E7Gqj | 16 ausências, 16 chamadas, 16 → 0 alocações. Arquivo existente 1 → 0. |
| R245-PRES2 test_component | 024946.WI2I4Yzr | 025007.Cd5nmkAe | 025021.wqgDrgFT | Duas observações de link, 2 → 0 alocações. Inválidos sem fstatat. |

Na revisão compartilhada 6c97e75c foram repetidos os casos afetados abaixo por seletor de cases.tsv em série, todos com uma execução e saída 0. Nos quatro primeiros arquivos ajustou-se apenas a extração da dependência validate_component. L3, L4 e SR1 não usam a montagem afetada. Os dois últimos arquivos consomem a ativação por módulo e permaneceram intactos.

| Arquivo | IDs em ordem | Recibos |
| --- | --- | --- |
| profile_lock.py | R245-L1, L2 | 025138.kKkpBVME, 025140.u9rvFFAr |
| private_objects.py | R251-PO1, PO2 | 025141.n03mfNfJ, 025142.cTY6WDzq |
| startup_reader.py | R241-SR2, SR3 | 025143.6ICpY9WJ, 025143.39mfcQGE |
| session_close.py | R248-CL1, CL2, CL3 | 025144.iYjcs6tT, 025145.X8zdP9KW, 025146.sz66MrlY |
| open_reservation.py | R245-OR1, OR2 | 025147.Zu2JzPnq, 025148.oDQbEZSj |
| profile_gate.py | R244-GATE1, GATE2 | 025149.X5O2T53O, 025150.dOyrxbE3 |

O recorte rastreado passou em `git diff --check`. O índice Context Mode sinalizou as fontes editadas como desatualizadas na retomada. Conferência direta pontual e processamento dos recibos pelo Context Mode, resumos Git via daily/RTK. Sincronização conjunta pela coordenação. Nenhum Cargo, regressão em lote ou execução convidada.
