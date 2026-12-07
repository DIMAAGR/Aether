# AET-029 — Validar a primeira transação de serviço

**Estado** — Em investigação.

**Dependências** — [AET-023](023-dex-interpretado.md), [AET-028](028-inventario-framework.md).

## Entrega

Escolher o primeiro serviço exigido pela fixture e provar o transporte Binder no recorte.

## Critérios de conclusão

- [ ] Demonstrar descoberta e chamada entre dois processos com resposta equivalente à referência.
- [ ] Testar perda de serviço, identidade do chamador e limpeza de recursos.
- [ ] Comparar as opções de conservar o caminho upstream e adaptar seu transporte ou fornecer o contrato mínimo observado. Provar descoberta, volta de erro, identidade autenticada, autorização, vida útil e morte do serviço com dois processos. Exercitar handles, FDs, chamadas assíncronas e reentrância quando a transação selecionada os usar. [Host Native First](../docs/compatibility/host-native-first.md)

[Referência de escopo](../docs/roadmap/roadmap.md#provas-incrementais)

## Primeira prova de transporte

O Binder Probe usa `AServiceManager_checkService` de `libbinder_ndk.so` e `AIBinder_ping`. O Android de referência encontrou o serviço `activity`, recebeu resposta ao ping e retornou ausência para o nome de controle. A prova foi executada com a APEX 0004 interpretada da AET-023. DEX `d80e3fa9…`, ELF dependente de libbinder_ndk `28a052b6…`, ambos conferidos pelo harness. A configuração isolada da fixture inclui o SONAME público documentado pela própria imagem. O namespace da prova anterior de JNI foi preservado.

No Aether, o mesmo ELF carregou no namespace isolado do Bionic. A consulta não retornou antes do timeout de 6 s. O trace bruto registra repetição de `clock_gettime` após a carga e a árvore de chamadas mostra atividade dentro da mediação Linux. Nenhuma transação respondeu no Aether. O backend ainda precisa implementar a descoberta e o contrato de transporte com identidade autenticada e vida útil de referências. A causa completa da espera permanece em investigação.

O caminho do Activity Probe usa Binder do kernel, inclusive callbacks e objetos no parcel. O Binder RPC upstream oferece um candidato de transporte sobre socket; comparar sua semântica, a identidade e as consequências para os pontos de entrada já usados antes de escolhê-lo. [API upstream RpcSession](https://android.googlesource.com/platform/frameworks/native/+/3e3161d76831009a15e09c69c5d25cac270569eb/libs/binder/include/binder/RpcSession.h) · [Harness](../tests/differential/managed-probes.py) · [Manifesto de evidências](evidencias/028-029-framework.tsv)
