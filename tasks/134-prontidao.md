# AET-134 — Separar lançamento e boot global

**Marco de aceite** · [M10](../docs/roadmap/roadmap.md#provas-incrementais)

**Em andamento** · M10 · QuickCore e sessão · depende de AET-133, AET-138, AET-139, AET-140.

## Implementação

Substituir as barreiras de fase 550, idle 600 e USER_UNLOCKED uma de cada vez por concessões reais para identidade, armazenamento, tarefa e display. Retirar a chamada a checkFinishBootingLocked da rota candidata somente após extrair seus efeitos necessários. Manter o controle original por sessão.

## Matriz e aceite

Atrasar cada callback não consumido, retirar uma concessão durante attach e repetir em dois ambientes. Exigir zero espera por eventos globais na rota independente, zero acesso após retirada e redução do p95 até spawn. Conferir os sete eventos do Probe e o término dos quatro visuais.

Aplicar o [protocolo comum e reversão](../docs/research/consolidacao-pos-m06.md#saída-do-pós-m06). Registrar falhas, condições e métricas por tentativa antes de decidir.

## Subtarefas

Checklist derivado em 19/12/2026 dos critérios desta tarefa e dos resultados já registrados abaixo. Marcado só o que tem evidência no próprio arquivo. O texto original foi preservado. 3/9 concluídas.

- [x] S1. Decompor a referência pública da68e588 e as dependências de 2d86c3908b.
- [x] S2. Separar as três provas distintas da abertura (boot, isUserRunning, Intent real).
- [x] S3. Decompor o preparo e validar a persistência (builds 16 e 24).
- [ ] S4. Substituir a barreira de fase 550 por concessão real.
- [ ] S5. Substituir a barreira idle 600 por concessão real.
- [ ] S6. Substituir a barreira USER_UNLOCKED por concessão real.
- [ ] S7. Retirar checkFinishBootingLocked da rota candidata depois de extrair seus efeitos.
- [ ] S8. Matriz: atrasar cada callback não consumido, retirar concessão durante attach, dois ambientes.
- [ ] S9. Aceite: zero espera global na rota independente, zero acesso após retirada, menor p95 até spawn, sete eventos do Probe e quatro visuais.

## Decomposição da referência pública da68e588

[Marcos de ativação](evidencias/140/pre-spawn.jsonl) em ordem. Do preparo até managed.spawn, 948,482 ms. Até observar package e activity, mais 2939,595 ms. Até disponibilidade do handler de armazenamento, mais 1639,148 ms concorrentes com o shell. Até o pedido direto, 0,350 ms. Até USER_UNLOCKED, 584,060 ms. Até o despacho pelo Core, 352,322 ms. Até autorizar o produtor, 108,734 ms. Até spawn, 17,176 ms. Total de 6589,867 ms. São intervalos de parede, com trabalho concorrente. O primeiro corte deve atacar a preparação que antecede as duas ofertas e os efeitos da fase 550. Mover apenas o recibo de unlock não elimina esses custos.

## Dependências observadas em 2d86c3908b

[WMS, AMS e UserController](evidencias/139/authorization-2d86c3908b.log) ainda antecedem o acesso de LockSettings. Em [UserController:775](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/am/UserController.java#775) a transição exige CE já desbloqueado e a geração atual do usuário. A instalação de provedores e o broadcast vêm depois. Na investigação do segundo app, distinguir usuário já disponível e abertura bloqueada. A primeira consulta do cliente visual hoje rejeita um componente já disponível. Antes de alterar o caso, exigir vínculo de ambiente, PM e AMS atuais, elegibilidade da Activity, prova CE, confirmação de autorização quando exigida e token novo por consumidor. Exercitar retirada em cada intervalo. Não reaproveitar um broadcast, o estado de outro usuário ou a seleção anterior do Core.

## Três provas distintas na abertura

1. ActivityTaskSupervisor.java:1424–1435 altera o estado de boot e chama ActivityTaskManagerService:5236. A mensagem executa finishBooting e habilita a tela conforme o estado original. ActivityManagerService:5219–5350 publica propriedades, inicia monitoramento, notifica UserController e agenda perfis. O [traço](evidencias/140/device.jsonl) mostra FinishBooting de 109–126 ms e SystemUserUnlock de 67–85 ms inclusivos. Reconciliar dados e instalar provedores continuam efeitos obrigatórios quando consumidos. Não mover a chamada para antecipar boot.
2. ActivityManagerService:18266–18277 valida o chamador de isUserRunning. UserController:2982–3024 pode devolver verdadeiro para FLAG_AND_UNLOCKED durante STOPPING e SHUTDOWN se CE ainda estiver aberto. O Core precisa rejeitar uma sessão em retirada antes de acoplar e antes de publicar recursos, inclusive quando PM e AMS ainda respondem. Exercitar nova geração e acesso DE sem CE.
3. ActivityManagerService:3335 delega a ATMS. ActivityStarter.java:1118–1147 aplica permissão, firewall e política ao Intent real. O caminho abortado em 1221–1229 pode voltar como START_SUCCESS em 825 e 1396. Um recibo do shell não prova criação, attach ou autorização do produtor. Controle negativo obrigatório com aborto interno, resposta externa zero e nenhum frame, processo de APK ou concessão residual. Ver [fronteira Binder](135-cliente.md#fronteira-de-substituição-do-shell).

## Intervalos da CLI com o Core integrado

Lote 134, 138, 139 e 140, referência 5be65da com alterações locais. Analisar os diários preservados das rotas instaladas e temporárias de builds 10 a 14. Para cada caso aprovado, ligar stdout às pastas da mesma execução. Distinguir o tempo das preparações anteriores do tempo da sessão visual. Separar session.prepare, managed.spawn, package.offers.observed, direct.request, user.unlock.observed, activity.spawn e core.visual.attached. As observações de prontidão não provam dependência. Rejeitar marcador ausente, repetido ou invertido, caso incompleto, sessão alheia ou contagem inesperada. Contar separadamente os casos reprovados. Comparar intervalos disjuntos e reconciliação com o total. Não somar durações de callbacks concorrentes. Manter boot e autorização até evidência de independência. Reversão pela retirada do relatório offline.

O primeiro levantamento em 123940.2Gm61kxJ concentrou o tempo temporário antes da sessão visual. Em activity.rs::provision o laço termina ao confirmar igualdade do arquivo após uma a três preparações. Classificar os cortes pelo início da sessão seguinte, incluindo a transição. Exigir o perfil real de três a cinco sessões, a confirmação da instalação, o commit de cada preparo e a mesma origem de evidência. Contar mudanças de configurações sem exportar valores ou chaves e distinguir o último preparo sem mudança. A ausência de eventos por si só não substitui a verificação dos bytes.

### Resultado dos sete lotes

[Relatório bruto por rota](evidencias/134/counter-cost.jsonl) · macOS 27 arm64, 8 GB, Rust 1.100.1, Counter assinado, 17/12/2026. Treze casos, sete aprovados analisados e seis falhas preservadas sem imputação. A comparação entre builds não controla carga nem seleção das repetições. Sem p95 ou inferência de ganho. A origem é session.prepare, o fim core.visual.attached. Não inclui toda a CLI nem mede apresentação.

| Build | Até a anexação na rota temporária | Instalação | Preparo 1 | Preparo 2 | Preparo 3 | Antes da sessão visual |
|---|---:|---:|---:|---:|---:|---:|
| 10 | 62,239 s | 17,590 s | 8,124 s | 10,143 s | 11,435 s | 76,0% |
| 12 | 77,604 s | 20,962 s | 16,867 s | 13,583 s | 13,619 s | 83,8% |
| 14 | 124,612 s | 20,606 s | 20,538 s | 27,428 s | 35,308 s | 83,4% |

As três sequências de preparo registraram nove, três e zero eventos de alteração de configurações. O último ciclo demonstra que um novo boot preserva o arquivo. Não o eliminar com base na contagem. Próxima experiência da AET-125/134 em volume descartável, sem despacho do APK. Observar o retorno da escrita, validação do arquivo primário e da reserva e identidade da geração antes de verificar a estabilidade. Comparar em sombra com o terceiro ciclo. Testar atraso da gravação, mudança de identidade, registro ausente, valor alterado e reabertura. Qualquer divergência mantém o controle.

Nos quatro casos instalados, managed.spawn até direct.request concentrou 71,0% a 81,7% do intervalo. A parcela até package.offers.observed foi de 3,119 a 9,495 s, e a seguinte até direct.request foi de 1,738 a 4,635 s. A [decomposição na AET-135](135-cliente.md#cronologia-do-cliente-e-armazenamento) separa criação do cliente, proxies e armazenamento.

Reproduzir em zsh na raiz com os lotes preservados. O relatório lê apenas registros locais, sem construir a CLI ou iniciar Android. Testes 3/3 em 124258.fg53qhwZ, Clippy 124300.nrIMIpYO e execução 124300.Lc8boG5r. Conferência independente em 124311.BSpagMsp. A soma de until_next_ns equivale a prefix_ns e os dez intervalos disjuntos fecham total_ns nas sete aberturas aprovadas.

```sh
cargo run --locked --manifest-path tests/support/dashboard/Cargo.toml --target-dir target --example counter_cost -- target/differential/suites/m06/*{596056d522,684ed2bd37,52a2c2581a,2712b125ce,5fdb6591bc,2bd48e055d,1bb8f1fc4f}
```

[Subintervalos após os proxies](135-cliente.md#separação-das-esperas-de-áudio-e-armazenamento) · em 17/12 preservar os controles e decompor storage_ns antes de alterar a prontidão. [Busca local](141-reuso.md#busca-de-prontidão-do-servidor) sem mudar o contrato Android.

Build 15 · [seis sessões em duas rotas](evidencias/135/preflight15.jsonl). Da primeira preparação a core.visual.attached, 21,456 s no instalado, dos quais 13,610 s entre managed.spawn e package.offers.observed. No temporário, 53,682 s, dos quais 45,747 s (85,2%) em instalação e três preparações anteriores à sessão visual. O terceiro preparo levou 8,300 s até a próxima sessão e registrou zero alterações após nove e três. Investigar o custo de confirmar estabilidade mantendo a prova de persistência. A conexão visual precede a apresentação do primeiro quadro. [Espera e carga concorrente](135-cliente.md#resultado-do-build-15).

### Decomposição do preparo

17/12, 53f10f0. Antes de mudar o runtime, ampliar counter_cost.rs para dividir cada preparo temporário até o próximo session.prepare. Usar managed.spawn, package.offers.observed, storage.dispatch.available, direct.request, user.setup, user.login.committed e session.readiness.withdrawn. Medir também o intervalo externo depois da retirada. Recusar ausência, inversão, duplicata e sobreposição com a próxima sessão. Conferir a soma e a preservação dos campos anteriores em oito lotes da CLI. Comparar preparos finais sem alterações. Reverter removendo somente os novos campos do exemplo Rust.

[Relatório de oito lotes](evidencias/134/setup-cost.jsonl) · 25 sessões em nove casos aprovados, seis falhas preservadas sem tempos. Os campos anteriores coincidiram e os oito intervalos somaram exatamente o tempo até a sessão seguinte em 12/12 preparos. Cada chave em setup_ns marca o início do intervalo, na ordem indicada acima, desde session.prepare. O último termina na preparação seguinte.

| Último preparo por ordem de lote aprovado | Duração em s | De managed.spawn a storage.dispatch.available |
|---|---:|---:|
| 1 | 11,435 | 74,23% |
| 2 | 13,619 | 77,25% |
| 3 | 35,308 | 77,88% |
| 4 | 8,301 | 69,21% |

Nenhum dos quatro últimos preparos registrou mudança de configuração. Em 5bad193de5 foram 3,548 s até observar as ofertas após managed.spawn e 2,196 s adicionais até validar armazenamento. Depois de retirar a prontidão, 0,538 s até a preparação seguinte. Priorizar o custo do novo SystemServer e investigar se é possível confirmar estabilidade no próximo início visual antes de autorizar a interface. Qualquer proposta precisa manter a reabertura, detectar escrita tardia e impedir apresentação se houver divergência. Nenhuma etapa foi dispensada.

17/12, rustc 1.100.1 no macOS 27 ARM64. 14 testes do painel e seis do exemplo, Clippy e análise offline aprovados. Logs locais 131320.ZI5tXHip, 131322.l1oesusI, 131324.Qos9gost e 131342.qCyX0heo. Reproduzir com os lotes retidos em zsh, depois verificar a cópia de stdout preservada.

```sh
cargo run --locked --manifest-path tests/support/dashboard/Cargo.toml --target-dir target --example counter_cost -- target/differential/suites/m06/*{596056d522,684ed2bd37,52a2c2581a,2712b125ce,5fdb6591bc,2bd48e055d,1bb8f1fc4f,5bad193de5}
jq -se --slurpfile old tasks/evidencias/134/counter-cost.jsonl --slurpfile latest tasks/evidencias/135/preflight15.jsonl '([.[] | if .sessions then .sessions |= map(del(.setup_ns,.android_ms)) else . end] == ($old+$latest)) and ([.[].sessions[]?]| length==25 and all(.[]; (.android_ms|length)==4)) and ([.[].sessions[]?|select(.phase=="setup")]|length==12 and all(.[]; (.setup_ns|length)==8 and (.setup_ns|add)==.until_next_ns))' tasks/evidencias/134/setup-cost.jsonl
```

### Persistência no build 16

17/12, 9dadce6. provision compara bytes após a saída do processo e confirma identidade do volume. Settings::verify ocorre antes da saída, sem como excluir escrita tardia. Manter a terceira sessão quando necessária. Em user_settings::Previous::verify reutilizar os registros da entrada quando os bytes são iguais, preservando validação de todos os padrões, negação de novo ANDROID_ID e detecção de mudanças na reabertura. Controle negativo com arquivo idêntico e incompleto. Provar com testes locais e [lote de ofertas](135-cliente.md#notificação-do-produtor). Reversão pela segunda leitura ABX. Não promover ganho de latência sem comparação controlada.

[Resultado](135-cliente.md#notificação-do-produtor) · três preparos e reabertura aprovados em de336470b0, incluindo confirmação final sem alteração. Teste negativo de padrões incompletos aprovado. Mantida comparação posterior à saída.

### Sequência observada no build 24

Base ff8def2. Na [rota temporária anterior](evidencias/148/counter23.jsonl), provision em activity.rs:173–205 repetiu o preparo por 8,719 s, 8,983 s e 8,315 s. A primeira execução registrou nove alterações de settings. A segunda ainda mudou id e preserve_in_restore de default_device_input_method, input_methods_subtype_history e zen_settings_updated. A terceira não registrou mudança, e os bytes após o fim do processo foram estáveis. Settings::verify em binder_grants.rs antecede a saída, portanto não substituir a comparação final por essas observações. Manter no máximo três tentativas, comparar por volume e diretório fixos com leitura limitada do mesmo arquivo. Não alterar o SettingsProvider.

HeadlessServer.java:124–166 confirma vold antes de postar o idle na fila principal. Em onIdle:91–120 confirma fase 600 e display, registra o receptor e só então pede checkFinishBootingLocked. onReceive:14–19 filtra usuário zero. session.py:2902–2965 faz esperas separadas com reabertura do arquivo e passagem do FD e PID para readiness.rs. Não há necessidade dessa retransmissão no caminho hospedado em que managed.rs já tem o produtor e o stdout. Manter os três contratos. A observação não substitui a consulta de elegibilidade pelo shell nem autoriza o app.

Plano AET-134/135/148. Fixar os leitores de managed e installer no spawn. Usar o mesmo leitor de linhas e Watch no Darwin para consumir uma vez storage, idle e desbloqueio, com prazos 12, 12 e 45 s. Recusar ordem invertida, EOF, perda de controle, saída e marcadores incompletos. Observar o cliente prévio e encaminhar a confirmação pelo supervisor diretamente para o cliente da mesma geração. Sem transferir novos descritores ao adaptador, sem mudar o diferencial. Preservar ordem das medições e barreira final de D. Verificar caso com vários eventos na mesma leitura, perda de controle enquanto espera, geração retirada, preparo sem despacho, PM incorreto e isolamento de volume. Provas locais e CLI seletiva instalada e temporária, confronto launch_cost e counter_cost. Voltar ao par binário/adaptador anterior se houver quebra. Não contar redução da espera como demonstrada sem séries.

### Resultado do build 24

17/12/2026 · macOS 27 ARM64, rustc 1.100.1, Counter instalado e temporário Android 15. [Executáveis](evidencias/134/build24.sha256) 0.6.4+24. O adaptador hospedado solicita uma operação ao servidor. O supervisor Rust espera o componente assinado, escolhe o seletor pela fase, consome o stdout fixado a partir do pedido e exige as três linhas exatas em ordem. O mesmo kqueue observa escrita, saída e cancelamento pelo controle. Só então o supervisor envia o sinal de usuário ao cliente. A consulta de usuário e a revalidação do PM permanecem no cliente e a admissão do app é separada. A comparação após saída usa diretório e volume fixados, arquivo regular privado e limite de 1 MiB. Nenhum marco do Android foi dispensado.

[Lote 58fd7a577c](evidencias/134/58fd7a577c.jsonl) 3/3 em 65,4752 s, incluindo build. [Intervalos da CLI](evidencias/134/counter24.jsonl) e [aberturas](evidencias/134/launch24.jsonl). Nos três preparos houve nove, três e zero mudanças de configurações observadas. Um único despacho na rota temporária e 25,974 s de preparo acumulado. Dos 25,974 s, 17,132 s entre managed.spawn e storage.dispatch.available. [Leitura](evidencias/134/readiness.jq) de seis sequências em cada [build 23](evidencias/134/readiness23.jsonl) e [build 24](evidencias/134/readiness24.jsonl) sem inversão. Intervalo de user.unlock.observed ao início da amostragem do cliente de 0,119–0,173 ms e 0,089–0,150 ms, respectivamente. A mudança de observador limita a comparação.

[Par instalado com hold 1](evidencias/134/matched24.jsonl) e [etapas](evidencias/134/intervals24.jsonl). CPU do shell até D de 5,538 ms em Rust e 362,027 ms no controle. Primeiro Metal após 10170,158 ms e 8295,637 ms respectivamente. O candidato levou 1874,521 ms a mais, incluindo 789,300 ms antes de iniciar o cliente. [Rust](evidencias/141/native24-load.jsonl), [controle de mesma duração](evidencias/141/matched24-load.jsonl) e [suíte](evidencias/141/control24-load.jsonl) sem Studio ou CPU de compilação observados. Ambos os clientes mantiveram os seis pedidos e 16/16 filhos recolhidos. Um par não basta para concluir regressão ou ganho. Não promover a feature.

Logs locais run-20261217-142040.u1uy4EBT a 142123.VTDliTKi. 55 testes experimentais e 61 do controle, com sobreposição. 14 do adaptador, sete do perfil gráfico, 29 do painel, Clippy, formatação, quadro e diff. Testados múltiplos registros num bloco, ordem errada, duplicação, fim parcial, morte do produtor e cancelamento com produtor vivo. Testadas troca de diretório, escrita tardia, link e excesso de tamanho. Cliente experimental 142151.RZeIZZM4, restauração 142209.Dav3byJm, suíte 142234.ju85DBVO, relatórios 142348.Wvze5NMe a 142351.kTrmUhhm e controle adicional 142412.bU7G27Vl, conferido em 142429.JrG0cCxm a 142429.kmfE9b3v.

```sh
cargo test --locked --features native-launch-client --lib -- --include-ignored host_service binder::offers core::app::activity
cargo build --release --locked --features native-launch-client
cp -n target/release/aether target/release/aether-native-24
target/release/aether-native-24 run dev.aether.probes.counter -l --hold 1
cargo build --release --locked --features keystore
target/release/aether test m06 --only v6-public --only v6-temporary
target/release/aether run dev.aether.probes.counter -l --hold 1
jq -nce -f tasks/evidencias/134/readiness.jq target/differential/activity-2bff606c*/activation.jsonl target/differential/suites/m06/*58fd7a577c/v6-*/activity-*/activation.jsonl
cargo run --locked --manifest-path tests/support/dashboard/Cargo.toml --target-dir target --example launch_cost -- target/differential/activity-{2bff606c,bf445fa1}*
```
