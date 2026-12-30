# AET-246 · Contratos, configuração e recursos do Core

Em andamento desde 28/12/2026 na [AET-241](241-reconstrucao-core.md). Integra o [plano aprovado para implementação](../docs/research/reconstrucao/plano.md). Responsável técnico — Core, domínio e fundação. Dependências — AET-243, AET-244.

## Fronteira e execução

activity.rs decide web_asset, window_asset, counter_asset e script_asset. Limites e fallback se espalham pelos adaptadores. [Análise do recorte](../docs/research/reconstrucao/plano_core.md) e [migração por origem e consumidor](../docs/research/reconstrucao/indices/migracao.tsv). Consultar também os [destinos sem origem anterior](../docs/research/reconstrucao/indices/novos.tsv).

Unificar E29 e E55 com carregamento por chave. Extrair validação de configuração sem I/O e erros tipados com causa local. Manter constantes por contrato.

## Contraprova e recuperação

R246 · Duas primeiras leituras simultâneas, recurso ausente e outro válido, preferência truncada, versão futura e valor no limite.

Um cache geral confundiria versões. Desligar o novo leitor, recompor adaptadores e descartar só estado efêmero próprio.

## Critérios de aceite

- Uma inicialização por chave e geração estável. Falha não contamina outra chave. Preservar precedência, saída, erro e possibilidade de recuperação sem lock global de leitura.
- Antes de implementar, registrar o Red de cada comportamento. Usar só o caso novo exato em Red, Green e Refactor e verificação rápida de compilação. Registrar fixture, ambiente, revisão, esperado, observado, custo e logs em cada passagem.
- Aplicar a [matriz de validação](../docs/research/reconstrucao/matriz.md) e documentar bloqueios, repetições, reversão, impacto na CLI e Settings e diferença frente à abertura. Atualizar a tarefa, o quadro e o diário. Não alterar expectativas legadas.

## Evidência

### Constantes compartilhadas · 30/12/2026

Segunda rodada sobre `e4b0de10`. [Contratos Android](../src/core/constants/android/mod.rs) passam a compartilhar descritores AIDL, códigos Binder e Parcel, máscaras de tela, pacotes, identificadores e contextos SELinux com NUL. O Core reúne 113 constantes, 26 a mais. Comparação local de 36 declarações anteriores e 22 linhas de verificação de identidade. O teste `data_request_checks_uid_boundaries_and_target_sdk` cobre os UIDs reservados, ambos os limites da faixa, vizinhos externos e SDK inválido. Passou. As checagens offline da biblioteca padrão e com keystore passaram com avisos. A sincronização local voltou a funcionar após recuperação de espaço.

Seleção com `CARGO_INCREMENTAL=0 cargo test --offline --lib --features keystore -- android::installd:: android::netd:: android::health:: android::gatekeeper:: android::audio:: android::display::fullscreen:: android::binder::offers:: android::package::settings_provider:: android::package::settings::initial:: android::graphics_allocator:: android::storaged:: android::vold:: android::binder::wire:: android::permissions::`. Cada execução teve 157 aprovações, uma falha e um caso ignorado que exige dados de usuário. Em 100357.I2fUmNAv, 100449.BAy3T7Ky, 100501.dxglSZ1e e 100552.qtnLBoqA, `concurrent_writers_lose_no_choice` recebeu ENOENT em `permissions/decisions.rs:380`. Em 100542.DBHOnX60, com TMPDIR privado, esse teste passou e `visual_credit_waits_for_the_last_reference_and_home_stays_cumulative` falhou com (-8, 1) na linha 418 do alocador.

Contraprova com os dois nomes como filtros e `--test-threads=1`. A revisão anterior isolada (100628.QIc2Ix4K, 100704.zOSb3PJ5, 100705.IFdOCm1k) e a árvore alterada (100645.AcCEAbNt, 100704.791liW5j, 100705.c6SF4iSX) reproduziram ENOENT nas três tentativas de cada uma. Alocador aprovado nas seis. A causa da intermitência permanece aberta. Nenhum teste foi dispensado para aprovar a seleção.

#### Primeira rodada

O levantamento dos 870 arquivos Rust de `src` separou unidades, contratos Android compartilhados, constantes locais e referências independentes de teste. [Core](../src/core/constants/mod.rs) reúne 87 constantes, incluindo os limites de inspeção reexportados pelo pacote e os códigos de Binder e Parcel. A CLI converte o MiB público para ponto flutuante. Permanecem locais os valores específicos de implementação e das camadas sem dependência do Core. Os códigos de `CHECK_URI_PERMISSION` 28 e 53 pertencem a interfaces distintas.

Comparação dos 275 valores e tipos alterados contra o Git, incluindo 234 declarações locais removidas. Verificação offline da biblioteca e dos testes com `keystore` aprovada com avisos. Após corrigir imports e repetir sem cache incremental por falta de um objeto do Cargo, 39 testes focais passaram. Reprodução com `CARGO_INCREMENTAL=0 cargo test --offline --lib --features keystore -- android::binder::parcel:: android::binder::bundle:: android::package::tests:: android::activity::authority::storage_stats:: android::properties::tests:: android::package::gapps::archive::`. Evidências locais 095047.HYX5MSOO, 095054.ayNwxVqg e 095202.bIlZbdQJ. AET-246 permanece em andamento, sem bateria integral, diferencial ou M00.

Fase 3 autorizada em 28/12/2026. Validação integral e aceite pendentes.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_recursos.md). Sessão e apresentador escolhem o mesmo recurso sem antecipar a janela para Counter e Script. Cada uso ainda verifica o arquivo. A configuração e a validação por interfaces seguem pendentes.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_configuracao.md). Display compartilha a decodificação de três preferências. A política separa a leitura privada da decisão. Permanecem as verificações por interface e os testes de regressão autorizados apenas no fechamento.

28/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_json_reader.md). JSON1–4, CFG1–5, ELF1–2 e RES1–4 passaram. Preservados escopos e duplicatas recusadas. Onze seleções avulsas vinculadas ao inventário, incluindo os dois perfis de recursos.

29/12/2026 · [Evidências](../docs/research/reconstrucao/tdd_system_split.md). Separados os cinco destinos previstos, sem modificar o bloco legado.
