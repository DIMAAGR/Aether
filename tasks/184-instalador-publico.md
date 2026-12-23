# AET-184 — Instalador público do Aether para macOS

**Estado** · Em andamento na trilha independente das interfaces, sem condicionar o M07. O empacotador e o fluxo do GitHub existem. A publicação está travada até o runtime funcionar fora do checkout.

**Relacionadas** · [AET-167](167-distribuicao-studio.md) distribui o Studio com as mesmas identidades. [AET-182](182-configuracoes-android.md) é o app de configurações incluído no pacote. [AET-063](063-proveniencia-upstream.md) registra as licenças upstream.

## Necessidade

Quem baixa o Aether precisa de um instalador que o macOS aceite sem avisos. Isso exige um pacote assinado com Developer ID e notarizado pela Apple, com a CLI, o instalador de APKs e as configurações dentro dele.

## Fatos levantados em 22/12/2026

| Fato | Fonte |
| --- | --- |
| O runtime localiza artefatos por `env!("CARGO_MANIFEST_DIR")`, o caminho do checkout que o compilou, em 31 arquivos de `src` contando testes | busca no código |
| Os artefatos Android ficam em `target/` e não estão no repositório. Só `target/store` tem 1,9 GB e `target/m05-aosp-profile` 683 MB | medição local |
| O provedor gráfico usa o ANGLE do emulador do Android SDK | `src/core/app/activity/angle.rs` |
| A verificação de assinatura de APK usa o `apksigner.jar` do SDK Build-Tools 36.1.0 | `src/subsystems/android/package/signature.rs` |
| `Aether Installer.app`, `Aether Settings.app` e os launchers chamam a CLI pelo caminho em `AetherCLI` do `Info.plist` | `installer.swift`, `app_launcher.swift`, `interfaces/settings` |
| Este Mac não tem identidade de assinatura | `security find-identity` |

Conclusão: um pacote feito hoje instala, mas não abre apps em outro Mac.

## Partes

| Parte | Entrega | Estado |
| --- | --- | --- |
| 1. Empacotador | `tools/release/package.sh` monta o `.pkg` com a CLI dentro do instalador, Hardened Runtime e assinatura de dentro para fora | Escrito |
| 2. Fluxo do GitHub | `.github/workflows/release.yml`. Execução manual gera pacote sem assinatura. Tag `vX.Y.Z` abre um release em rascunho, assinado e notarizado se os segredos existirem e sem assinatura se não existirem | Escrito, nunca executado |
| 3. Trava | `AETHER_RELEASE=1` recusa a CLI presa ao checkout e exige as identidades ou a escolha explícita `AETHER_UNSIGNED=1` | Escrita |
| 4. Runtime relocável | Um único ponto resolve a raiz dos artefatos. No checkout ela continua sendo o repositório e no pacote é um diretório de dados do Aether | Pendente |
| 5. Artefatos | Conjunto mínimo por digest, com origem e licença conferidas, embutido ou baixado e verificado na primeira abertura | Pendente, exige ADR |
| 6. Gráficos e verificação de APK | ANGLE e verificador de assinatura sem depender do Android SDK do usuário | Pendente, exige licença conferida |
| 7. Prova | Instalação e abertura de um app em um Mac sem checkout e sem SDK | Pendente |

## O que depende do mantenedor

Em 22/12/2026 o mantenedor informou que tem só a conta gratuita e que o instalador será gerado pelo GitHub Actions. A conta gratuita não emite Developer ID nem notariza, e compilar no GitHub não muda isso. Até haver conta paga, o release sai sem assinatura, marcado como prévia, e o usuário libera o pacote em Ajustes, Privacidade e Segurança. Para tirar o aviso:

- Conta paga no Apple Developer Program, com os certificados Developer ID Application e Developer ID Installer.
- Chave da App Store Connect para a notarização.
- Cadastro, no ambiente `release` do GitHub, de `MACOS_CERTIFICATES_P12`, `MACOS_CERTIFICATES_PASSWORD`, `NOTARY_KEY_P8`, `NOTARY_KEY_ID` e `NOTARY_ISSUER_ID`. Os valores nunca entram no repositório nem nos logs.

## Segurança

- Só a CLI recebe `com.apple.security.cs.allow-unsigned-executable-memory`. O código Android é copiado para memória anônima e depois passa a executável, sem nunca ser gravável e executável ao mesmo tempo. A necessidade é medida comparando a CLI com e sem a permissão.
- Validação de bibliotecas, proteção de páginas e variáveis `DYLD_*` continuam com o padrão do Hardened Runtime.
- O job de pacote não recebe segredos. O de release usa um ambiente próprio, chaveiro temporário e publica apenas rascunho.

## Controles negativos

- Release sem uma das identidades ou sem o perfil de notarização é recusado, salvo a escolha explícita de sair sem assinatura. Parte dos segredos cadastrada também é recusada.
- Release com a CLI que contém o caminho do checkout é recusado.
- Tag diferente da versão do `Cargo.toml` é recusada.
- O empacotador não instala nada e não altera os apps já instalados.

## Critérios de conclusão

- [ ] Pacote local instala a CLI, o instalador e as configurações com assinaturas válidas. O Aether Settings abre fora do checkout.
- [x] CLI com Hardened Runtime abre um app Android, e o resultado sem a permissão está registrado.
- [ ] Runtime abre um app fora do checkout.
- [ ] Origem e licença de cada artefato distribuído registradas.
- [ ] Release gerado pelo GitHub instala em outro Mac, com o aviso e a liberação descritos nas notas.
- [ ] Com conta paga, release assinado e notarizado é aceito pelo Gatekeeper em um Mac limpo.
- [ ] Atualização e remoção preservam os apps e dados instalados.

## Resultados

**22/12/2026 · Hardened Runtime.** Mac ARM64, macOS 27, assinatura ad hoc, Unitto no QuickCore, CLI de auditoria com opção `runtime`.

| CLI | Resultado |
| --- | --- |
| Sem permissões | O `servicemanager` encerra antes da prontidão e o app não abre, saída 3 (activity-25ed72c3083ff940e2151788298c6920) |
| Só com `allow-unsigned-executable-memory` | O app abre, segue o roteiro e fecha, saída 0 e sem falha fatal (activity-8df9fffd0b9aa27930416c13cfbcb008) |

A permissão é necessária e bastou para o Unitto. Apps com o provedor gráfico ANGLE ainda não foram testados assim.

**22/12/2026 · Empacotador.** O primeiro pacote ad hoc teve as três assinaturas válidas ao ser expandido, sem instalação. O exame mostrou dois defeitos, já corrigidos no script: a CLI entrava com modo 0700, inacessível ao usuário depois de instalada pelo root, e uma CLI de outro build era aceita. As recusas por falta de identidade, por dependência do checkout e por versão divergente foram exercitadas. Falta repetir o pacote corrigido com a CLI do build 117.
