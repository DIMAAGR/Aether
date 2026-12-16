# AET-118 — Validar e estabilizar aplicações Android nativas antes do Flutter

[Frente pós-M06](evidencias/043/README.md) · A coorte controlada usa quatro APKs. Os 27 APKs externos inspecionados permanecem bloqueados e dois itens estão ausentes da imagem.

[Campanha de 16/12](evidencias/118/README.md) · [Matriz de admissão](evidencias/118/matrix.md). Critérios ainda abertos.

**Dependências** — M06 aprovado com AET-033, 039 e 069 para fixar os controles próprios. Concluir a campanha de otimização e integrar AET-130 antes de ampliar para outros apps. Terceiros exigem também AET-062.

**[Consolidação pós-M06](../docs/research/consolidacao-pos-m06.md)** — O headless e uma imagem estática não cobrem interação. Fixar primeiro os APKs próprios e seus oráculos de referência. Depois ampliar o corpus somente com admissão válida.

**Aceite e reversão** — Comparar Hello, Counter em duas instâncias, Input e Layout antes e depois de cada troca. Medir primeiro frame, resposta, falhas e interferência. Provar fechamento, morte e retomada isolados. Guardar traços e imagens por geração. Em divergência, restaurar o backend de controle e repetir o caso. Aplicar os controles comuns de segurança, lote e evidência do plano.

**Estado** — Controles próprios em andamento. Ampliação bloqueada pela consolidação e admissão.


Na consolidação, usar os [controles de HOME e WindowManager](../docs/research/home-window-manager.md) como referência upstream inicial. Aplicar os mesmos casos ao candidato da AET-119 na validação final. Intercalar janela, foco, rotação e duas instâncias com a implementação upstream. Conferir callbacks, proprietário do token e ordem de revogação quando um processo terminar antes do outro.

## Entrega

Executar a etapa Android Native Compatibility & Stabilization entre M06 e M07. Começar com Hello, Counter, duas instâncias Counter, Input e Layout. Selecionar depois apps Java/Kotlin open source por complexidade progressiva. A seleção compara licenças e proveniência e começa por uma Activity simples, depois inclui UI e persistência e, quando o perfil admitir, rede. A execução no Aether depende do recorte de segurança aprovado.

## Critérios de conclusão

- [ ] Fixar versão, origem, licença, SHA-256, dependências, APIs, entrada e estado inicial por app. Registrar a mesma prova no Android de referência e no Aether, com falhas de resolução, linking, syscalls, serviços, framework, renderização, interação e isolamento.
- [ ] Classificar cada fluxo como funcional, parcialmente funcional, incompatível, bloqueado por segurança ou não testado. Registrar limites, recursos consumidos e reprodução mínima das divergências observadas. Vincular incompatibilidades relevantes a tarefas.
- [ ] Passar três execuções intercaladas com a mesma entrada por cenário obrigatório, incluindo falha independente, isolamento e recuperação do M06. Nos três ciclos, verificar liberação de processos, memória mapeada, superfícies e recursos da sessão. Usar uma janela de tolerância documentada para observações do host que não sejam determinísticas.
- [ ] Demonstrar no conjunto de fixtures nativas o recorte necessário ao Flutter release inicial, incluindo linking/JNI, ciclo de vida de Activity, superfície, entrada e encerramento. Corrigir qualquer bloqueio crítico nesse recorte ou manter M07 bloqueado. Preservar M00, oráculos de segurança e limitações classificadas dos demais apps.

[Roadmap](../docs/roadmap/roadmap.md#android-native-compatibility--stabilization) · [Aplicativos reais](070-compatibilidade-apps-reais.md) · [Compatibilidade Flutter](050-flutter-apk-release.md)
