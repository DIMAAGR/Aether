# AET-247 · Resultado da entrega ao instalador

Plano em 493f1283 com a [janela já localizada](revisao_vizinhos.md). I é src/subsystems/android/activity/authority/package_installer.rs. P é package_changes.rs. N é core/app/activity/visual/neighbors.rs. A semântica dos estados segue [PackageInstaller](https://developer.android.com/reference/android/content/pm/PackageInstaller#STATUS_FAILURE_ABORTED). Referência de entrega terminal em [PackageInstallerSession](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/pm/PackageInstallerSession.java). A observação do staging no Mac é responsabilidade do Aether. Não há equivalente a manipular uma pasta .aet na referência Android.

I:1620 install_staged preserva a extensão APK independentemente de caixa. I:1797 hand_to_installer só marca kept no aceite. I:852 awaited inclui só essas sessões. P:63 attend_packages atualiza N::changed_packages e entrega broadcasts antes de I:1854 finish_installs. Em erro não conclui. I consulta has_apk em memória pelo digest do conjunto e, no negativo, abre o staging. Há três defeitos. Extensão em maiúsculas vira ausência. Erro de leitura vira ausência. Entre o mapa e a ausência pode ter havido publicação. A fila segue legível até a reconciliação. Evitar reenumerar todos os pacotes ou abrir um APK para resolver a dúvida. end_session 1828 entrega o resultado, remove o item e notifica uma única vez.

Plano de pilotos R247-END1–4, direitos e kqueue reais no temporário privado do probe Darwin, app, status, catálogo e sessões controlados. Não iniciar instalador ou alterar arquivos pessoais.

1. test_uppercase · .APK e .ApK aguardam, um nome sem extensão não. Confirmar que apenas kept participa.
2. test_io · erro de leitura não comprova cancelamento. Diretório que sumiu e pasta sem APK ainda cancelam.
3. test_race · injetar publicação e retirada do APK após a consulta negativa. Não drenar o sinal novo, evitar aborto e concluir com sucesso no atendimento seguinte, uma vez.
4. test_batched · apenas um poll não bloqueante para todos os candidatos negativos terminais. Um sucesso não espera pela confirmação dos negativos. Nenhuma sondagem com staging ocupado ou todos confirmados. Sinal ausente preserva contrato de doubles sem fila. Falha da fila mantém a sessão.

Extrair a decisão de conclusão local como responsabilidade privada junto ao instalador, preservando nome, assinatura, visibilidade e ordem das notificações. O código em I contém outras mudanças prévias do mantenedor e testes legados congelados. Isolar a edição. Abertura inválida que persista pode adiar indefinidamente a conclusão. O protocolo depende de publicar antes de remover o estágio e de receber o sinal, não prova atualidade de um mapa positivo. Sem novo ajuste no Settings. Reversão atômica com o módulo de conclusão e a fachada.

## Resultados e decisão

macOS 27.0 26A428, rustc 1.100.1, libc de Cargo.lock. Um seletor por processo, CARGO_NET_OFFLINE=true, CARGO_BUILD_JOBS=1, evidence-run nice -n 12 python3 -B -m unittest e nome completo em cases.tsv. O adaptador de rights_cost já cria área privada e compila os módulos fd_events e directory_changes sem executar os testes deles. O piloto controla o momento de publicação e o mapa observado. Usa kqueue e poll reais. A falha de poll é injetada.

| ID | Red, saída 1 | Green, saída 0 | Refactor, saída 0 |
| --- | --- | --- | --- |
| END1 | 212224.8JzFHG6x | 212352.AZ73yAp6 | 212423.TF3qFatr |
| END2 | 212226.QK6LAdTO | 212356.6gcKeCaI | 212429.CQ5Dqsmw |
| END3 | 212227.zXgsCFki | 212400.pnvxROE1 | 212432.HKcA2usD |
| END4 | 212229.DDoSGwvd | 212402.FGpEb7qU | 212434.Yb7mlwiT |

Recibos run-20261228-. Antes do Red válido a extração exportava Interest além da visibilidade de crate. E0365 em 212211.8rOSKwIf, 212214.6FjrL5RU, 212216.c1XYtDOC e 212217.NAg7ZO9u. Corrigida a visibilidade do adaptador sem tocar no produto. Red então abortou sessões com APK maiúsculo e erro NotADirectory, enviou status 3 na corrida e encerrou os dois negativos mesmo sem confirmação do observador.

No módulo privado package_installer/completion.rs, stage_empty reconhece nomes sem materializar todo o caminho. O erro de leitura, inclusive de entrada individual, deixa a sessão em espera. quiet aproveita poll_one sobre o descritor emprestado, timeout zero, sem retirar o evento. finish_installs mantém a ordem e toma a decisão conjunta após olhar todos os estágios. Observamos zero sondagens em espera e em sucesso, uma para dois negativos terminais por atendimento, adiamento após falha e sucesso único após reconciliar o sinal ainda legível. ON_SESSION_FINISHED e a limpeza continuam exclusivamente em end_session. O método conserva a visibilidade à autoridade e seu único ponto de entrada em attend_packages. A extração não move os testes antigos nem mistura as mudanças locais de metadados do instalador.

O teste não estabelece que todo fechamento do aplicativo nativo obedece à sequência, nem mede starvation sob publicações externas contínuas. Não cobre falha persistente do observador, retirada simultânea do pai ou troca após uma leitura positiva. Dispositivo de referência, integração de interface e callbacks da aplicação continuam na matriz.
