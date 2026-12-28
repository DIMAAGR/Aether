# AET-249 · Mediação de chamadas Binder

Base `d83a14e6`. Escopo de produto em `src/subsystems/android/binder/domain.rs`. As linhas iniciais citadas são da base. Não se altera a interface Binder, o público autorizado, qualquer recurso configurável ou Settings.

## Plano anterior ao corte

O broker em `context_transport.rs:1476–1510` lê números e Parcel, confirma flags, profundidade de pilha e ticket antes de invocar Authority::send_call. Ali uma operação de janela hospedada compara as mesmas identidades através de window_peers na validação da transação e na classificação da resposta via window_add. Os dois caminhos exigem códigos incompatíveis, 8 e 2. Usar a forma do pedido antes da comparação dos pares, incluindo sincronia e quantidade de offsets onde exigida. Fazer o mesmo em provider_file com código 14 antes de activity_region_peers. A origem de perfil HomeProbe passa pelo leitor de IGraphicsStats mesmo que a decisão final em profile_request só admita ActivityProbe e VisualProbe. Impedir a decodificação inelegível. Não ampliar ou restringir a autorização.

Instrumentar o trecho real de send_call desde a regra de composição hospedada até a atribuição de profile_request, junto dos classificadores originais e do leitor e escritor Binder. Medir entradas em window_peers, activity_region_peers e Reader::interface em chamadas alheias e elegíveis. Red para visitas dispensáveis e controle independente da matriz de decisões com origem, destino, nó, código, flags, forma, interface e truncamento. Comparar marcações e recusa, inclusive com identificadores inicialmente verdadeiros. Preservar ordem de pin, política, gravação de contadores, captura, transferência e entrega. Nenhum código no piloto deve depender de serviço ativo, credencial ou dispositivo de usuário. Em divergência restaurar as condições iniciais sem remover o piloto.

## Revisão nominal e dependências

O inventário local identificou 91 funções incluídos 14 casos legados. As decisões abaixo são `kept` salvo os cortes explicitados na seção de resultados. Os controles locais congelados tratam simultaneidade de fontes, visibilidade e identidade, canal e provedor, regiões, contexto, políticas e observação. Nenhum deles é executado ou editado nesta unidade.

| Símbolos na base | Chamadas e posse |
| --- | --- |
| `host_ready` 30 | Entram em poll apenas FDs vivos. Sinal Binder ocupa 0, display ou origem 1, finish 2 e storage presente 3 em Activity. Erro de descritor invalida, revogação de storage prevalece sobre tráfego e finish. Os dois now cercam uma espera potencialmente interrompida. Não reutilizar o primeiro horário. |
| `RemoteLease::drop` 256, `Authority::new`, `observe`, `finish_observation`, `direct` 282–333 | RemoteLease retém a conexão por Arc e libera a concessão. direct nasce sem captura de ambiente. new habilita observadores opcionais. observe seleciona arquivo privado e contagem. finish consome a saída disponível e só então escreve o relatório. Preservar o caminho ausente. |
| `Domain::new`, `remote`, `require_manager_policy`, `security_context`, `network_control` 350–386 | Dono local encaixotado ou canal remoto por Arc. Principal definido na composição. A política do gerente existe nas duas formas. A operação de rede exige dono remoto. |
| `is_artd`, `is_activity_probe`, `probe_package`, `is_system_server`, `uid` 388–409 | Consultas do principal, com nome sob demanda e papéis distintos mesmo quando o UID coincide. Não classificar pelo UID. |
| `Domain::compute_access`, `require_initial_access`, `permits`, `access_vector` 411–456 | Exigir thread inicial no recurso pré-composto, calcular vetor via dono local ou remoto e conferir todos os bits pedidos. Primeiro campo hexadecimal é a resposta da política. Não reaproveitar permissões de outra operação. |
| `display_descriptor`, `require_verity_policy`, `watch_display`, `connect_display_vsync`, `display_refresh_hz`, `has_suspend_authority`, `suspend_blocker` 458–502 | Descritor, inscrição e conexão têm ciclos diferentes. Verity aceita os dois donos. Indicação de dono remoto não substitui a decisão por aquisição de bloqueio. |
| `connect_zygote`, `connect_lmkd`, `serve_lmkd`, `admit_process` 504–533 | Exigem canal remoto. Produzem conexões próprias ou identidade e descritor de término de uma instância. Evitar retenção por PID. |
| `submit_parcel`, `thread_exit`, `acknowledge`, `disconnect`, `retire`, `free_buffer`, `node_counts`, `change_reference`, `death_notification`, `transport_looper_entered` 535–615 | Chamadas unitárias ao transporte controlam slots, thread, desligamento, referências, morte e looper. Dono local ignora saída de thread, desconexão, liberação de buffer e entrada de looper, nega contagem e sinaliza ausência de conexão para operações que a exigem. Não uniformizar erros. |
| `receive_parcel`, `receive_native`, `receive_or_wait`, `Domain::install_context` 617–684 | Modos distinguem nodes_only, espera nativa e espera externa do leitor Linux. EOF do descritor sinaliza nova tentativa no broker, nunca autorização. Evento simultâneo pode deixar Binder enfileirado. Instalação remota devolve uma concessão que preserva Arc da conexão. |
| `Authority::owns_context`, `manager_is_listening`, `require_manager_policy`, `compute_access` 688–761 | Verificar nó vivo, identidade por ponteiro e, quando necessário, looper ativo. Requisição tem quatro campos, origem autenticada ou delegação do chamador corrente apenas à classe 100 pelo gerente. A segunda validação no broker é autoridade própria. |
| `Authority::install_context`, `revoke`, `publish_readiness` 763–808, 984–1005 | Ocupação precede consulta de política e comparação do UID histórico. Instalação guarda fracas, a concessão mantém o nó. Revogação despublica antes da queda sob mutex de contexto. Publicação exige gerente ativo e dono atual, autorização fresca e atualização da sessão. |
| `authorize_display`, `Authority::require_verity_policy`, `authorize_suspend_blocker` 810–859 | Cruzar plano e principal antes de aceitar janelas hospedadas. A política de display na composição mutável, verity e bloqueio de suspensão são decisões independentes. |
| `Authority::serve_lmkd`, `retire_lmkd`, `authorize_zygote`, `connect_lmkd`, `admit_process` 861–930 | Provedor exclusivo com timeout de escrita. Por cliente validar política, criar par, transmitir PID e direito na ordem, invalidar serviço em envio ambíguo. Consultar membro vivo e recusar serviço host antes de autorizar término. Zygote depende de canal instalado, SystemServer e política. |
| `authorize_artd_start`, `set_session_property` 932–982 | Escuta, contexto de controle e política de propriedade específicos. Para power, exigir SystemServer e durabilidade antes de chamar o dono. Evitar cache entre trocas do gerente. |

### Transações sob a autoridade

- `send_call` 1007–1329 trava contexto e resolve o nó pelo gerente ou pelo objeto do endpoint. O alvo de handle fica fixado no Parcel antes da promoção do dono. A guarda de política continua cobrindo as decisões e a transferência. Formatos restritos, origem de exportações e retorno de PendingIntent são avaliados antes de reescrever bytes. `hosted_storage_call` 1913 só abre a forma síncrona específica de Vold, `activity_peers` 1954 controla as relações gerais. `allows_shared_request` 1489 usa `apps` 1477 ou a escrita síncrona de sessão. `allows_withheld` 1533 não permite qualquer método do gerente.
- `window_peers` 1706 distingue a sessão tradicional da composição específica de app admitido e SurfaceFlinger. `window_add` 1777 exige IWindowSession. `provider_file` 1727 exige a autoridade do próprio app e IContentProvider. `profile_request` 1861 confere serviço e pacote. `activity_region_peers` 1972 é mais restrito que o filtro de chamadas gerais. `settings_request` 1984 e `settings_method` 2021 validam código, direção, nó hospedado, atribuição dimensionada, autoridade, método e escopo de leitura. Atribuição continua sob controle do provedor.
- A alocação gráfica e Drawing seguem caminhos diferentes. O broker escreve PID autenticado fora do campo one-way da ABI. `font_binding` 1502 aceita processo conforme o manifesto admitido e direção, preservando diferença entre catálogo fixo e declaração explícita. Vold e Keystore têm condições próprias de limpeza e política. Nenhuma classificação de resposta permite contornar binder_call.
- `policy.rs:286–320,382–415` envia consultas reais. `Parcel::transfer` e `translate_object` em parcel.rs consultam fd_use para o receptor e binder_transfer para o remetente conforme a espécie. Há até uma consulta por objeto não nulo sujeito a tradução. Cada troca pode falhar e invalidar a conexão. Não memorizar uma aprovação anterior. FirstUse::lookup limita tamanho, offsets, fim e nomes. TransactionCount::lookup aplica outra política de nomes. Não unir essas leituras opcionais. Contagem e captura observam antes da transferência. Startup prepara depois da transferência, e o commit, oferta de pacotes e first_use dependem de post bem-sucedido. Manter o ticket pai somente para chamada síncrona de retorno ao endpoint correto.
- `send_reply` 1331–1474 revalida tipo, status, consentimento de arquivos, sentido, marca do pedido e, quando exigido, PID. provided pode virar shared entre apps. A segunda chamada de apps nesse caminho é pura, mas requer preservar também a entrada shared sem provided. Isolar em prova futura. O ticket pode expirar entre a sondagem anterior à transferência e post. Ambas as verificações são necessárias, inclusive para a liberação de referências em resposta abandonada.

## Decisão e resultado

| Símbolo | Estado | Alteração |
| --- | --- | --- |
| `Authority::send_call` 1007 | changed | Verificar nó 3, código 8, sincronia e dois offsets antes de comparar pares de janelas. Manter a validação de exportação do último objeto antes da tradução. No perfil verificar código 1, sincronia, um offset e ausência de arquivo antes das identidades. Somente ActivityProbe e VisualProbe chegam ao leitor, como já exige profile_request para um resultado positivo. |
| `provider_file` 1728 | changed | Código 14 e sincronia antes das identidades de autoridade e região. |
| `window_add` 1778 | changed | Código 2 e sincronia antes da comparação dos pares. Assim uma chamada não visita as duas classificações de janela por identidade. |
| `profile_request` 1862, `window_peers` 1707, `activity_region_peers` 1973 e demais símbolos inventariados | kept | Mantidos inclusive os erros privados de desserialização de profile_request e a revalidação de send_reply. |

Não há efeito observável omitido antes da recusa. AdmittedApp é um identificador u8 com igualdade derivada. Os classificadores só consultam valores da chamada e os leitores consomem um cursor sobre bytes imutáveis. No caso HomeProbe a leitura antes resultava em false ou erro convertido em false pelo chamador. A marca continua false, sem rejeição nova da própria chamada. A condição de permissão de send_reply não basta sem a marca de pedido. O descritor de arquivo já foi recebido pelo transporte e nenhuma das operações antecipadas solicita, consome ou transfere um FD. A posição da validação de opcode, política, observação e efeitos de entrega não mudou.

### Pilotos isolados

Ambiente da série de 28/12/2026 em macOS 27.0 arm64 com rustc 1.100.1 edição 2024, Python 3.11.6. Cada execução criou um diretório temporário privado. Os registros locais têm prefixo `run-20261228-`. A primeira leitura vermelha de DOM1 em `194918.g4OurFTH` tinha aviso de variável sem uso na fixture. A matriz abaixo registra a repetição sem o aviso antes do corte.

| ID e método de BinderDomain | Antes | Green | Refactor |
| --- | --- | --- | --- |
| R249-DOM1 · test_window_cost | 194928.Shx3PXQI | 194945.eudsnusJ | 195000.klOWDpAL |
| R249-DOM2 · test_profile_cost | 194930.ncXxO3xj | 194947.BBPa5QxU | 195002.49tJdSos |
| R249-DOM3 · test_call_scope | 194931.j2RFbzSi | 194948.HU93rPY1 | 195003.1g2CUICZ |

- DOM1 saiu com 1 no Red. Em nove chamadas com janelas hospedadas, window_peers caiu de 18 entradas para 2 e activity_region_peers de 3 para 1. As duas leituras de interface necessárias continuaram ocorrendo, uma para janela e outra para provedor.
- DOM2 saiu com 1 no Red. Para HomeProbe, ActivityProbe, VisualProbe correto e VisualProbe com pacote errado, as consultas de interface passaram de [1, 1, 1, 1] para [0, 1, 1, 1]. Foram preservados os resultados falso, verdadeiro, verdadeiro e falso.
- DOM3 passou nas três etapas. Controla os planos ausente, coincidente e divergente, destino, direção, flags, forma de offsets, identidade de exportação e todos os prefixos dos três pedidos de referência. Green aplicou os filtros. Refactor organizou também a condição de perfil por forma, documentou por que HomeProbe é distinto e localizou dados de fixture nos casos que os consomem. Todas as execuções Green e Refactor saíram com 0. A comparação estática dos 14 blocos legados de teste com a base mostrou igualdade integral.

Reproduzir uma execução por vez com o nome da tabela.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" python3 -B -m unittest -v tests.reconstrucao.binder_domain.BinderDomain.test_window_cost
```

O piloto usa leitor e escritor reais, classificação real e um trecho delimitado de send_call. As identidades, estado mínimo da autoridade e resposta de local_export são sintéticos. As medições são visitas instrumentadas na origem. O compilador pode eliminar comparações redundantes sem instrumentação. Não há conclusão de ganho de latência, execução de Cargo, operação de FD, teste da política externa, prova do broker completo ou diferencial Android nesta unidade.
