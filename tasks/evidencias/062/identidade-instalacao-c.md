# AET-062 · Identidade da instalação e origem de Settings, recorte 3A

Árvore local sobre build 91 `1982911e`, depois da prova CLI 7/7. [Investigação e plano de sessão](identidade-sessao-investigacao.md). Somente identidade de instalação e modelagem de correlação em testes. Nenhum endpoint, worker ou regime passa a aceitar identidade pendente neste recorte.

## Comportamento implementado

- `activity::visual::installation_identity::InstallationIdentity` possui metadata do app, certificado, owner, inode do volume e origem de Settings. O `PendingApp` continua uma projeção diagnóstica da lista. O recibo não constrói `AdmittedApp` nem credencial de Binder, não usa registro global e não permite seleção por UID isolado.
- A instalação nova publica schema interno `AETP2` no mesmo arquivo terminal `pending-install-v1`. Além das vinculações do schema anterior, contém UID 10009, esquema v2/v3 e origem explícita `native-fresh-r1`; os pinos de imagem continuam exatamente os do produto. A denominação da origem identifica contrato imutável com a cobertura parcial de Settings do produto. Não autoriza materializar `SettingsTables`, e a implementação de reabertura fica para a próxima etapa. Uma mudança futura dos valores/cobertura desse contrato exige revisão da versão da origem, sem interpretar ausência de ABX como inicialização. O arquivo continua privado sob a reserva; publicação e rollback mantêm as regras do build 91.
- `InstallationIdentity::parse` aceita registros canônicos AETP1 e AETP2, valida campos e pinos e recusa representação ambígua, versão/UID/esquema/origem diferente. AETP1 permanece listado depois de conferir o volume e código, mas tem origem legada não especificada, recusada por `check_signature` do contrato novo. O `verify_receipt` reconstrói `PendingApp` dos bytes do APK efetivamente gravado, confere identidade/owner do diretório/volume, inode, certificado e esquema do bloco estático e os pares de dados no estado Android selado. A verificação estática do certificado não substitui a autenticação criptográfica. No commit novo, a identidade reaberta confere novamente a resposta criptográfica apksig que autenticou os bytes usados na instalação, com um signatário, sem rotação, mesmo digest/esquema e origem. Não abre ou flexibiliza a autoridade de execução.
- O protótipo de `SessionIdentity` e `SessionKey` existe apenas nos unitários para modelar a diferença entre os dados possuídos da instalação e a correlação Copy de geração/owner. A igualdade conjunta diferencia dono, geração, inode, digest/certificado, pacote, versão, alvo, launcher e origem. Credencial de processo, thread autorizada, Binder e especialização são etapas ainda ausentes do recorte, detalhadas no mapa do transporte. O teste usa dados sintéticos e não demonstra autenticação criptográfica nem isolamento.

## Matriz preparada

| Caso | Critério local | Teste/prova |
|---|---|---|
| Schema novo | Reconstrução idêntica entre valor e bytes canônicos | `receipt_binds_origin_and_profile_without_migrating_legacy_receipts` |
| Schema AETP1 | Mesmas informações listadas, origem legada não satisfaz contrato novo | Mesmo unitário + prova CLI de `list apps` com fixture do build91 `org.example.aet062.p6eaf29d661` ainda instalada |
| Recusas do schema | Pinos/UID/esquema/origem divergentes, inode zero/não canônico, truncamento | Mesmo unitário |
| Metadata física | Owner, inode, certificado, esquema e target divergentes recusados | `installed_identity_rejects_different_owner_code_profile_or_certificate_metadata` |
| Correlação de sessão | Identidade/owner/geração distintas; assinatura/digest divergentes e geração vazia recusados | `identity_model_requires_same_authenticated_installed_app_and_generation` (protótipo sem runtime) |
| Commit/list AETP2 | Fixture própria instalada e marcada pendente, `list apps` inclui AETP1 e AETP2, resolve/check bloqueados e negativos anteriores preservados | `installation_cases.py` em próximo build, sem boot/GUI |

O recibo AETP1 do build 91 não será alterado para simular uma migração durante a prova. A fixture AETP2 será outro pacote próprio, com uid coincidente e volume independente. A autorização operacional dos dois continua fechada. A seguir, coordenar com os donos uma origem Settings nativa vinculada à instalação e a substituição do identificador pinado somente em fronteiras de sessão explicitamente autenticadas. A matriz de isolamento AET-149 continua exigida antes de qualquer execução externa nova.

## Recorte 3B · Reabertura autenticada para diagnóstico de instalação

Implementação local agrupada com 3A antes da próxima compilação. `aether install --verify <pacote>` seleciona somente o nome completo validado de um pacote inativo. Não altera `install --check`, `--preflight`, `run` nem `resolve`. A verificação abre a instalação exata sob reserva e lease, confere o schema, identidade, APK e réplicas Android, guarda o inode/versão do base.apk, reinspeciona o snapshot e autentica-o com apksig, aplica o perfil de instalação e compara novamente recibo, código, dados, owner e estado. AETP1 continua reconhecido na lista; `--verify` recusa sua origem não especificada e informa a necessidade de migração explícita. Não recupera nem substitui dados da instalação legada.

`NativeFreshSettingsProof` só é produzido pelo cruzamento da assinatura da cópia autenticada com o valor AETP2 (origem nativa fresca, esquema e certificado), ligado ao owner/inode do volume. `volume::Lease::native_fresh_settings` confere lease, prova e diretório do usuário 0, recusa tabelas de Global/Secure/System/Config e suas cópias `.bak`, `.new` e `.fallback` (incluindo links), reconfere identidade, então oferece as tabelas frescas parciais existentes. Não seleciona essa origem por ausência de arquivo; a rota histórica `Lease::settings` que lê ABX permanece a mesma. O diagnóstico reutiliza `SessionSettings::prepare` apenas para projetar as configurações imutáveis e a metadata associada ao app, sem criar domínio, registrar serviço, tocar o stopped ou iniciar worker. Valida novamente o volume, recibo, código e a ausência do estado concorrente depois da projeção.

Controles preparados:

- Unitário `fresh_settings_origin_requires_the_exact_volume_and_no_competing_xml`: origin autenticada sintética e volume correspondente, erro para owner divergente, 16 combinações de nome/sufixo concorrente e link para sentinela externa à tabela. Confere manutenção dos bytes e volta da verificação após retirar o insumo avulso. A ausência de ABX continua recusada pelo leitor histórico.
- [Instrumento CLI](identity_cases.py): `list` e `--verify` do AETP1 retido (listado, recusa com diagnóstico de migração), segunda fixture própria e AETP2 em volume distinto, verificações de instalação/list/check/resolve, reautenticação positiva e comparação integral de arquivos antes/depois, ABX/backup/new/fallback introduzidos somente na segunda fixture e removidos depois, alteração da origem do recibo da segunda fixture e restauração, pacote inexistente e caminho recusados, duplicata preservada. Sem teste `run`, sem iniciar convidado, sem GUI. O código e o teste de Settings não concedem acesso à identidade por UID igual.

A projeção prepara apenas os contratos já disponíveis e não é uma prova de compatibilidade de todas as APIs executadas. A certificação da origem e dos consumidores Binder/Zygote permanece dependente das próximas fases vinculadas à identidade de sessão e ao confinamento.

## Validação agrupada 3A e 3B

Árvore combinada base `8253f32e`, Darwin 27.0 ARM64, Rust 1.100.1 (20ddd0171), mesma toolchain do build 91. Os registros brutos `~/.local/share/aether-context-tools/logs/run-20261220-<id>/` conservam argv, stdout, stderr e exit, com umask 022 restaurado no comando observado.

| Registro | Comando | Resultado |
|---|---|---|
| `231028.GUkzdHdC` | `cargo test --release --features keystore --lib` | 817 aprovados, 0 falhas, 25 ignorados, exit 0 |
| `231031.UbUlzZD3` | `cargo clippy --release --features keystore --all-targets -- -D warnings` | exit 0 |
| `231042.wsLmKU0G` | `cargo clippy --release --all-targets -- -D warnings` | exit 0 |

Os quatro testes novos de schema, metadata física, igualdade de modelo de sessão e `fresh_settings_origin_requires_the_exact_volume_and_no_competing_xml` constam individualmente como `ok`. A prova CLI aguarda build 92.
