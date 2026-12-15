# AET-118 — Validar e estabilizar aplicações Android nativas antes do Flutter

**Estado** — Planejada.

**Dependências** — [AET-033](033-entrada-e-foco.md), [AET-039](039-identidade-e-isolamento-ipc.md) e [AET-069](069-fixture-visual-probe.md). Execução de APKs de terceiros exige a admissão da [AET-062](062-admissao-apks-terceiros.md).

Na consolidação, usar os [controles de HOME e WindowManager](../docs/research/home-window-manager.md) validados pela AET-119 como referência. Intercalar janela, foco, rotação e duas instâncias com a implementação upstream. Conferir callbacks, proprietário do token e ordem de revogação quando um processo terminar antes do outro.

## Entrega

Executar a etapa Android Native Compatibility & Stabilization entre M06 e M07. Começar com Hello, Counter, duas instâncias Counter, Input e Layout. Selecionar depois apps Java/Kotlin open source por complexidade progressiva. A seleção compara licenças e proveniência e começa por uma Activity simples, depois inclui UI e persistência e, quando o perfil admitir, rede. A execução no Aether depende do recorte de segurança aprovado.

## Critérios de conclusão

- [ ] Fixar versão, origem, licença, SHA-256, dependências, APIs, entrada e estado inicial por app. Registrar a mesma prova no Android de referência e no Aether, com falhas de resolução, linking, syscalls, serviços, framework, renderização, interação e isolamento.
- [ ] Classificar cada fluxo como funcional, parcialmente funcional, incompatível, bloqueado por segurança ou não testado. Registrar limites, recursos consumidos e reprodução mínima das divergências observadas. Vincular incompatibilidades relevantes a tarefas.
- [ ] Passar três execuções intercaladas com a mesma entrada por cenário obrigatório, incluindo falha independente, isolamento e recuperação do M06. Nos três ciclos, verificar liberação de processos, memória mapeada, superfícies e recursos da sessão. Usar uma janela de tolerância documentada para observações do host que não sejam determinísticas.
- [ ] Demonstrar no conjunto de fixtures nativas o recorte necessário ao Flutter release inicial, incluindo linking/JNI, ciclo de vida de Activity, superfície, entrada e encerramento. Corrigir qualquer bloqueio crítico nesse recorte ou manter M07 bloqueado. Preservar M00, oráculos de segurança e limitações classificadas dos demais apps.

[Roadmap](../docs/roadmap/roadmap.md#android-native-compatibility--stabilization) · [Aplicativos reais](070-compatibilidade-apps-reais.md) · [Compatibilidade Flutter](050-flutter-apk-release.md)
