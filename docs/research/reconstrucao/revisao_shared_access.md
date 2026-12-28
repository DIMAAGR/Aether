# AET-251 · caminhos e autoridade do armazenamento compartilhado

Inspeção estática em `22f91173`. S designa `src/subsystems/linux/descriptors/volume/shared.rs` (SHA-256 `c96c21e2fa7b2802e7c198bbc4640475e678697cb241c1d54d579c788a8adcab`), V designa `src/subsystems/linux/descriptors/volume.rs`. Esta leitura incorpora a mudança de posse em [tdd_volume_scope](tdd_volume_scope.md). A prova anterior de descritores cobre a montagem. Nenhum teste ou benchmark foi executado nesta revisão.

## Inventário da unidade

Posição e quantidade de chamadas sintáticas do inventário local, com macros em coluna própria. As funções internas de closures entram na contagem mesmo quando o caminho não as executa.

| S | Método | Chamadas | Macros | Decisão por método e consumidor |
|---|---|---:|---:|---|
| 32:15 | identity | 1 | 0 | Conservar. V333,428,479,931 projetam UID/GID 1023, modos 02770/0660 e rótulo fuse s0 inclusive em arquivos externos do Finder. A conversão do rótulo cria uma String por identidade. |
| 41:15 | created_label | 0 | 1 | Conservar. V466–474 pede CREATE com o nível do processo antes da criação. A identidade apresentada depois pode ter outro nível. |
| 47:15 | resolve | 18 | 0 | Candidato. S55 constrói o prefixo para comparar após falha dos dois aliases, S67 reconstrói para a saída. S56–66 guarda componentes num segundo vetor. V1173 faz a primeira consulta inclusive para /data quando o compartilhado existe. |
| 76:15 | above_user | 1 | 0 | Conservar. V1499 distingue os ancestrais já existentes no mkdir de caminhos montados e ENOENT. |
| 83:8 | Access::everything | 9 | 1 | Conservar. A leitura de Cell em S99 pode observar a escrita S95 após recv e accept. WouldBlock retorna falso sem concluir a concessão. A espera é não bloqueante e local ao worker. |
| 104:19 | Access::reach | 7 | 0 | Candidato para eliminar a coleta dos componentes, preservando a chamada S109 em todos os caminhos. A entrada precisa vir de resolve. |
| 137:41 | Descriptors::grant_shared_storage | 16 | 0 | Conservar. Captura Arc do domínio admitido, pacote próprio e a consulta futura de política. O segundo is_activity_probe dentro de probe_package (domain.rs:392–401) repete um predicado puro uma vez por montagem. Baixa prioridade. |
| 166:19 | Descriptors::attach_shared_storage | 19 | 1 | Conservar alteração entregue. Exige volume privado com escopo, raiz diretório modo 0700 e montagem única. A única clonagem de FD é da raiz privada para locks. ScopeRoot::Volume usa a própria raiz compartilhada. Os RefCell em S190,194 isolam recuperação e vetores, com vidas e tipos distintos. |

Os três agrupamentos sintáticos repetidos são concat, Cell::get e RefCell::default. Apenas o primeiro produz o mesmo conteúdo descartável no mesmo caminho sem efeito intermediário relevante. As duas linhas de montagem já têm registro em `indices/revisoes.tsv` neste hash.

## Quem concede e quem fiscaliza

1. Em `src/core/app/activity/regime.rs:306–329,439–446` a instalação e as escolhas do UID antecedem a criação de SharedStorage para container. Em `src/subsystems/android/permissions/requests.rs:269–284,316–318` a primeira aplicação usa get_or_insert. Só Some(Some(false)) permite solicitar a abertura tardia. Ausência da solicitação e autorização inicial não instalam o callback.
2. `app_worker.rs:76–112,118–141,259–266,955–965,979` prepara o perfil do host, cria par de datagramas quando necessário e herda o FD ou sinaliza acesso amplo inicial. O perfil restringe data e obb e reabre as pastas próprias. Os companions recebem o estado inicial sem canal tardio. O adaptador em `tests/differential/m03.rs:3094–3118` instala primeiro os dados privados, depois repassa o FD herdado e a geometria com magic FUSE ao Linux. S145–163 exige ActivityProbe ou VisualProbe, deriva o pacote do principal e marca o receptor como não bloqueante. Erro impede publicar a montagem.
3. `src/subsystems/android/activity/authority/grants.rs:404–453` relê escolhas no retorno de Settings ou atualização solicitada. Se Allow e ainda elegível, chama open_storage. O Core emite extensão para a raiz do usuário e envia com NUL antes de atualizar permissões e fachadas. Erro de envio desativa o callback. O envio bem-sucedido não confirma consumo pelo worker. `src/platforms/macos/confinement.rs:207–232` copia/libera a oferta e consome a extensão até o fim do processo. S84–99 recebe até 2048 bytes por consulta enquanto pendente. CStr inválida ou recusa de accept mantém fechado. Não há confirmação ou reenvio garantido após erro do receptor. A retirada efetiva exige encerrar o processo. Não registrar tokens nas provas.
4. V1170–1178 rejeita NUL na seleção. S47–73 só reconhece prefixos completos de /sdcard, /storage/self/primary e /storage/emulated/0. Ignora separadores vazios e ponto, recusa subir acima do usuário. V348–355 nega Nothing antes de percorrer o host. V362–371 exige Everything em operações além da passagem. A normalização lexical não substitui a caminhada ancorada, a grafia exata e a rejeição de links em `src/platforms/macos/private_files.rs` (entry, open_directory). V340–345 exige SEARCH em cada diretório. V307–311 dispensa a checagem DAC do modo sintético no compartilhado.

| Nome sob o usuário, após resolve | Restrito | Amplo |
|---|---|---|
| raiz, Android, Android/media | Passage | Everything |
| Android/data ou Android/obb | Passage | Passage |
| pacote próprio e descendentes em data, obb ou media de Android | Everything | Everything |
| outro pacote em Android/data ou Android/obb | Nothing | Nothing |
| restante, inclusive outro pacote em Android/media | Nothing | Everything |

### Política em cada acesso

V274–304 aplica a máscara a cada require. A chave local (rótulo copiado, classe) aloca inclusive em acerto. Um vetor zero é uma resposta cacheável que nega uma máscara não vazia com EACCES. Uma falha do fornecedor retorna EIO e não preenche a chave. A primeira consulta por chave chama S150–154, obtém o TID corrente e chama `src/subsystems/android/binder/domain.rs:448–455` com a classe e a máscara ffffffff. O domínio extrai a primeira palavra hexadecimal do resultado. O descritor não compartilha vetores entre volumes, pacotes ou sessões.

`domain.rs:411–416,715–762` usa diretamente o contexto local ou passa pelo transporte de `binder/context_transport.rs:112–127,1447–1474` com TID, tamanho limitado, principal da conexão e delegação da transação. A autoridade valida origem, alvo, classe e máscara. A exceção para ServiceManager na classe 100 não vale para o app. A consulta av é serializada pelo lock da política. `binder/policy.rs:367–379,388–415` envia uma requisição menor que 1024 bytes, interpreta código 3 com seis palavras little-endian e código 2 como ausência de vetor. Falha de transporte ou resposta inválida inutiliza o canal. Repetir require em uma chave quente evita IPC, mas ainda verifica a máscara. Reduzir alocação de chave exige uma revisão independente do contrato de V. Não ampliar o cache nem deduzir autorização de um nome canônico.

## Multiplicidade por caminho

Contagem derivada do fluxo normal de sucesso para nomes compartilhados sem observadores prévios, sem incluir consulta adicional de notificações. Cada reach pode consumir um datagrama enquanto a concessão estiver pendente.

| Operação | resolve | reach | Origem em V |
|---|---:|---:|---|
| status | 2 | 1 | 1315,625,350–351 |
| access com leitura/escrita | 3 | 2 | 1323–1325,632,635. Sem bits 6 cai para 2 e 1 |
| open comum | 4 | 2 | 1225,610,613,1273. O_PATH pula 613, mantém o nome de /proc/self/fd |
| mkdir novo | 4 | 2 | 1506,1515,525,532. EEXIST pode encerrar antes do último |
| watch | 5 | 4 | 1367,1371,1372 via access READ e 1373 via status |
| rename no mesmo volume | 8 | 4 | 1761,749–752,1773–1774 somando os dois nomes. A travessia entre concessões retorna EXDEV antes da mudança |

V1387–1417,1516–1518,1758–1760,1783–1786 acrescentam consultas condicionais a volume_key e status para localizar nomes e pais atuais. Essas consultas testemunham estado mutável. V1247–1248 e V333 consultam metadados duas vezes no mesmo FD compartilhado. V615,619 também levam à nova busca de open_found. Separar qualquer mudança nessas leituras do trabalho lexical, mantendo ordem de erros, identidade e autorização antes de truncar ou atualizar.

## Próxima unidade proposta e controles TDD

Manter a assinatura de resolve. Comparar o prefixo canônico sem concatenação temporária, dimensionar uma única saída pelo prefixo mais o sufixo e truncar até a última barra para cada retorno, recusando ultrapassar a raiz. Preservar bytes arbitrários e a barra final do argumento original para V616. Em reach bastam os três primeiros componentes após o usuário, com uma única chamada a everything na mesma fase. Não armazenar Reach ou decisões entre consultas. Esta mudança não reduz a quantidade de chamadas da tabela.

* **R251-SHARED1 · resolve_allocations**. Piloto isolado com o método real, alocador contador por janela em uma thread, entradas pré-montadas e retorno observado fora da janela. Red esperado ao exigir zero alocações para /data/user/0 e no máximo uma incluindo realocações para caminho canônico profundo e ambos os aliases. Conferir resultado byte a byte, componente não UTF-8, pontos, barras repetidas, prefixos 01 e sdcardx, retorno à raiz e tentativa de excedê-la. Recusa lexical acima da raiz não precisa da meta de zero. Se mudar constantes, conferir a extração em `tests/reconstrucao/volume_scope.py` preservando todas as expectativas.
* **R251-SHARED2 · reach_without_collection**. Com entradas já normalizadas e canal ausente, exigir zero alocações na classificação profunda de cada linha da matriz, com pacote igual, prefixo parcial, outro pacote e descendentes. Red esperado pela coleta S105–108. Separar preparação, comparação e diagnóstico da janela de contagem.
* **R251-SHARED3 · delayed_access**. Controle comportamental com UnixDatagram local não bloqueante e accept instrumentado sem extensão real. Fila vazia, bytes inválidos, recusa simulada, oferta válida ao consultar pacote próprio, depois leitura ampla e negação de data alheio. Confirmar que a oferta foi consumida já na consulta própria e que nova mensagem fica na fila após sucesso. Preservar a possibilidade de mudança de Passage para Everything entre parent e beyond_passage. Este controle pode passar antes da alteração.
* **R251-SHARED4 · policy_isolation**. Em piloto de V com fornecedor contador por montagem, repetir SEARCH e GETATTR na mesma chave com máscara parcial, variar classe e nível CREATE, simular erro seguido de nova consulta e repetir em outra montagem. Exigir uma consulta por chave respondida, nova tentativa após EIO, EACCES para bits ausentes e independência entre volumes. Não atribuir ao piloto prova de IPC, libsepol ou sandbox.

O legado `volume/shared/tests.rs:47–76,92–266,291–577` usa attach direto, política controlada e later ausente. Cobre aliases, isolamento, política, observação e operações de arquivo. `app_worker.rs:1830–1934` controla o perfil nativo e a concessão tardia no host. Nenhum desses recortes substitui a medição de alocações ou a sequência do receptor S83. Sem nova superfície configurável em Settings.
