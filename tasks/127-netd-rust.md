# AET-127 — Registro INetd do ambiente em Rust

**Estado** — Concluída para o registro do M05. [ADR 033](../docs/decisions/decisoes.md#adr-033--inetd-privado-por-ambiente) · [Provas](evidencias/030-binder-system-server.tsv)

## Contrato observado

O [NetworkManagementService](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/net/NetworkManagementService.java) esperava netd. O ensaio sem o serviço expirou com 165 avisos. A transação 90 do proxy DEX da sessão registra um [listener INetd](https://android.googlesource.com/platform/packages/modules/Connectivity/+/android-15.0.0_r1/staticlibs/netd/binder/android/net/INetd.aidl). [NetdNativeService](https://android.googlesource.com/platform/system/netd/+/android-15.0.0_r1/server/NetdNativeService.cpp) exige NETWORK_STACK ou MAINLINE_NETWORK_STACK. [EventReporter](https://android.googlesource.com/platform/system/netd/+/android-15.0.0_r1/server/EventReporter.cpp) mantém referências e remove por morte. Fontes Apache 2.0.

O [daemon](https://android.googlesource.com/platform/system/netd/+/android-15.0.0_r1/server/main.cpp) inicia controladores Linux, netlink e fwmark. O [serviço Rust](../src/subsystems/android/netd.rs) usa HostService e o canal Unix existente. Só o SystemServer autenticado do perfil tem a permissão aplicável. Conferir UID, SID, token, objeto traduzido e tamanho antes de reter. Não conceder acesso a outro serviço pelo UID. Sem concessões IP, não há evento de interface autorizado a transmitir. Nenhuma API de administração de rede foi implementada.

## Prova e limites

- [x] AVD fixado em enforcing com netd ativo, oculto ao shell e network_management visível. Mesma invisibilidade de netd no Aether. Entre cinco papéis avaliados pela política da imagem só netd pode publicar o nome.
- [x] No Mac ARM64, recusar registro pelo shell, SID incorreto, UID errado, parcel incompleto e método fora do recorte. Resolver o descritor pelo SystemServer. Observar um listener do cliente original, morte com zero restantes e nome revogado. Teste local de ciclo de vida, sem instrumentar o daemon do AVD.
- [x] M00 completa com Android em 12 dez. 2026. [Reprodução](../tests/differential/README.md#registro-inetd)

## Dependências futuras

O [SystemServer r1](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/java/com/android/server/SystemServer.java) inicializa o cliente NetworkStack cedo. A partida do componente ocorre depois, em StartNetworkStack. NetworkStats antecede NetworkPolicy e ConnectivityService. O DEX de service-connectivity contém chamadas de controle de redes, interfaces e regras por UID. IDnsResolver tem contratos próprios de cache por rede, configuração, descoberta de prefixos e listener. O inventário estático não comprova que esses caminhos são obrigatórios neste boot. Medir cada chamada antes de ampliar o perfil. Não há prova de tráfego IP, resolução DNS, entrega de eventos de rede ou múltiplos aplicativos simultâneos.

### Estado inicial do firewall

O [ADR 062](../docs/decisions/decisoes.md#adr-062--reafirmação-do-estado-inicial-de-inetd) cobre a chamada 76 pelo SystemServer. Em fecd5a46 e 54775d19, o servidor confirmou DENYLIST sem transição nem concessão de IP. Os testes exercitam identidade e parcelas inválidas. O verificador de inicialização e retirada do INetd passou, inclusive após falha parcial do APK. [Registros](evidencias/030-binder-system-server.tsv)
