# G12.4bg · Destinos do menu da Calculator

20/12/2026, etapa C, sobre 0f4fb621. Diagnóstico de org.fossify.math 1.4.0, código 10. O aplicativo primeiro abre um popup. Só ao escolher uma linha o callback inicia uma Activity. O diagnóstico da abertura do menu não verifica os destinos.

## Primeira falha e recortes

Em activity-b76a854961b376897efd3bc128a23ccf, activity-probe.stderr 770–787, o clique em onMenuItemClick chega a IActivityTaskManager.startActivity pela Instrumentation e recebe BadParcelableException. O log isolado não identifica qual item. O erro de prioridade da queued-work-looper em 421 é independente e continua reprovando a sessão. Em activity-966021a862c278cf7cb6d945dbca1954, a primeira falta de recursos de superfície em 774 refere-se ao conversor. Não atribuir o sendSignal posterior a Settings ou About.

Leitura estática dirigida do APK admitido com SHA-256 7c5443c2… via jadx, run-20261220-215301.M02MNdfO, extração parcial, saída 3. No trecho recuperado de I1.b, 164–166, SettingsActivity recebe uma lista de inteiros. Em 178–188, AboutActivity recebe também textos, número longo, indicador e FAQ. A leitura da destinatária em 215429.aB3PGe95, linhas 75 e 79, confirma Serializable e IntegerArrayList. O leitor de Intent exigia -1 no lugar dos extras antes de resolver o destino. O manifesto ainda exige distinguir a visita interna a um componente próprio exportado do caso inicial estritamente privado.

## Contrato e segurança

Android 15 r1 em frameworks/base, core/java/android/content/Intent.java 12199 e 12260, os/BaseBundle.java 1808–1827 e 1869–1911, os/Parcel.java 324 e 334. O envelope Java tem tamanho, alinhamento e magic. Apenas a visita explícita após o primeiro desenho encaminha o corpo opaco. O Android do próprio processo lê os tipos do aplicativo. O host não instancia classes, não interpreta os valores como autorização e não inclui o conteúdo na representação Debug. O serviço recusa objetos adicionais nos offsets, inclusive Binder e descritores. Conserva o par de objetos do chamador e do token, identidade de sessão, UID, PID, SID, vínculo, processo, ausência de URI, ClipData, permissões de Intent e flags. A consulta a provedores e a transição anterior ao desenho continuam recusando extras.

A projeção confere o tamanho de scheduleTransaction com configuração e ActivityInfo antes de solicitar a pausa. A Activity de origem permanece viva, sem transição quando o pedido não cabe. A autoridade move os extras ao despachar LaunchActivityItem e não guarda cópia após a entrega. Não há novos serviços, fallback, regras por pacote ou mudanças de escalonamento.

## Evidência unitária

Mac ARM64, aether 0.10.10+87 local, perfil release com keystore, CARGO_INCREMENTAL=0. Registros de 20/12 via evidence-run com a máscara do chamador restaurada no subprocesso. Rustfmt 215624.Vc7KX29W e 215739.vRgJlkMG. Com AETHER_LIST_APK apontando para a cópia conferida do APK da Calculator, executar `cargo test --release --lib --features keystore private_extras -- --include-ignored`.

- 215637.aFesBF6W falhou antes da nova projeção de atributos das Activities. Passaram os controles de envelope e entrega. A resolução no manifesto falhou.
- 215711.XJT6HJz7 conferiu a projeção de componentes próprios na autoridade de pacotes.
- 215757.WjsLQROm passou nos três testes, nenhum ignorado. O manifesto real resolveu Settings e About com uma lista sintética. O teste exige igualdade em bytes do Intent entregue, recusa dos extras antes do desenho, dos offsets adicionais, da permissão de URI e do pedido cuja entrega excederia o limite Binder. Os demais controles cobrem envelope inválido, vazio e truncado, rejeição no leitor comum e liberação do conteúdo no despacho.

O teste não executa o APK nem consulta os dados privados do usuário. Em D exigir duas sessões independentes, com identificação visual do destino, retorno à expressão original, avaliação e fechamento sem exceções ou recusas inesperadas. Registrar como bloqueado se a sessão gráfica não estiver disponível. A navegação nos dois destinos continua sem aceite.
