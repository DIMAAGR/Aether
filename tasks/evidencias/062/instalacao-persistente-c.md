# AET-062 · Instalação autenticada persistente, etapa C

Base `b6917378`, branch `quickcore/aet-169`, árvore de trabalho em 20/12/2026. Recorte 2 do [plano](admissao-generica.md), com [matriz de implementação](instalacao-persistente-plano.md). Os resultados abaixo são de testes locais e análise estática da implementação. A prova do comando de instalação pelo build 91 está registrada abaixo.

## Implementação

- O `install <apk>` conserva o caminho histórico para os digests revisados. Para a identidade externa, compõe Doctor e a verificação criptográfica dos mesmos bytes, exige perfil estático aprovado, namespace não reservado (inclusive case), nome de pacote representável nos diretórios do volume (até 230 bytes), assinatura v2/v3 com certificado corrente único sem linhagem/rotação e target >=28. A verificação APK de diagnóstico usa os bytes autenticados do JAR pinado do SDK 36.1.0 e o fonte Java incorporado pelo build, ambos publicados em uma scratch privada, ambiente Java limpo. Falha de ferramenta, inventário ou perfil impede criação de instalação.
- O escritor de PackageManager recebe a representação autenticada de um APK e confere a interpretação do bloco de assinatura contra o digest, esquema e certificado corrente. Reaproveita o provisionamento nativo de Settings de pacotes, `installd` em canal privado, verificação de UID/SDK, inodes CE/DE, código, identidade e réplicas. A instalação permanece stopped em volume de um único app. O serviço de dados mantém sua própria autoridade e a verificação da thread inicial. Nenhuma concessão de worker/Activity/Binder foi adicionada pelo recorte.
- O mecanismo usa um diretório `pending-install-<nonce>` reservado, recebe cópia do snapshot verificada por digest, provisão do volume e selo de pacote. O recibo **pending-install-v1** no mesmo diretório vincula owner, inode do volume, identidade, digest, certificado, imagem de sistema/produto e launcher. O nome `installed-<package>` aparece somente com rename exclusivo após verificação do estado parado, código/label/inode, CE/DE, certificado e receipt, com sync do pai. Duplicata, colisão, symlink ou alteração impede commit. Se a própria reserva mudar de nome/identidade, o rollback preserva a árvore e falha. A limpeza opera sobre diretórios pinados, verifica a identidade e não segue symlink nem retira instalação existente.
- `list apps` conserva os registros históricos e apresenta instalações inativas como `installed-pending-admission`. A procura se restringe a diretórios de instalação, verifica o recibo, estado selado do volume e artefato, sem iniciar Android. `install --check`, `resolve` e `run` continuam exigindo uma identidade admitida. A instalação pendente não possui `launcher-v1` e não permite migração implícita pelo caminho de resolução de linha revisada. A configuração de Settings da instalação descartável segue parcial e volátil; sua reabertura persistente é uma dependência adicional da [investigação de identidade](identidade-sessao-investigacao.md), não entra na concessão deste recorte.

## Validação local agrupada

Darwin 27.0 ARM64, Rust 1.100.1 (20ddd0171), JDK 25 e SDK Build Tools 36.1.0 do checkout. Evidências originais em `~/.local/share/aether-context-tools/logs/run-20261220-<id>/`, com `stdout.log`, `stderr.log`, `exit.txt`, `argv.nul`. O executor restaurou umask 022 no processo observado, conforme o diagnóstico local do wrapper.

| Comando | Registro | Resultado |
|---|---|---|
| `cargo test --release --features keystore --lib` | `224557.fpYbiFuM` | 809 aprovados, 0 falhas, 25 ignorados, exit 0 |
| Controle ignorado `calculator_visits_restore_main_and_reject_late_callbacks_after_splash` com `AETHER_LIST_APK` da Calculator fixada | `224629.Pflp4XnT` | 1/1, exit 0 (controle existente da autoridade Activity, não uma instalação nova) |
| `cargo clippy --release --features keystore --all-targets -- -D warnings` | `224629.gXeMgWLM` | exit 0 |
| `cargo clippy --release --all-targets -- -D warnings` | `224635.7lxDdpUm` | exit 0 |

Os testes novos `pending_record_never_grants_an_admitted_launch`, `rollback_is_bound_to_the_staging_inode_and_never_follows_links` e `stopped_installation_has_a_stricter_profile_than_preflight` constam individualmente como `ok`. Os controles de assinatura, preflight, alocação ordinária e usuário parado também foram preservados. O teste de formato da lista no binário foi aprovado na bateria CLI de 10 testes, `225204.JxU6hOSH`, exit 0.

Dois lotes intermediários registraram primeiro `dead_code` para `InstalledCode::direct_roots`, resolvido pelo reuso no mesmo caminho `admit_direct`, e depois `E0308` pela sombra de uma variável da cópia do APK sobre o estado booleano de publicação. Foram corrigidos e os quatro comandos finais acima passaram. Preserve-se a saída original intermediária. Nenhuma correção alterou o perfil de isolamento ou acrescentou dependência de SystemServer à instalação inativa.

## Revisão antes do build 91

O contrato de `Permissions::install` exige aplicativo comum não assinado pela plataforma e sem privilégios de sistema. A verificação adicional usa os certificados já decodificados durante a construção da imagem de pacotes em `Product::files` e recusa certificado idêntico ao de qualquer pacote da imagem. O controle unitário `ordinary_installation_refuses_certificates_of_the_platform_image` prepara certificado distinto aceito e duas identidades de sistema recusadas. A revisão não muda permissões, política ou pinos. A validação agrupada seguinte aprovou 810 testes de biblioteca, 0 falhas, 25 ignorados (`225024.YK9h0u6r`), inclusive `ordinary_installation_refuses_certificates_of_the_platform_image`. O controle adicional com APK da Calculator aprovou 1/1 (`225055.VkyvAwoR`). Os dois Clippy release com `--all-targets -- -D warnings` passaram, com keystore (`225056.tiq6yAgA`) e sem keystore (`225102.sveGqMqO`). Todos exit 0.

## Prova CLI de instalação, build 91

Revisão `1982911e`, versão `0.10.14`, SHA-256 da CLI `738aa7c3abb71910cb57477b2ca2c55bdbc96aec0d63a3c370f1a8436fc6253f`. JDK 25, SDK API 35 e Build Tools 36.1.0. Fixture própria `org.example.aet062.p6eaf29d661`, reutilizando o código de `HelloActivity.java`, manifesto gerado, aapt2, javac/d8, ZIP alinhado e duas chaves EC P-384 descartáveis, com v3 como esquema verificado. A fixture e os controles permanecem no lote fixado, e a instalação inativa fica retida para o próximo recorte. Não houve início de worker APK, SystemServer, GUI ou lançamento de fixture.

Reprodução (gera novo pacote de fixture e nova chave descartável):

```sh
aet062_mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$aet062_mask" python3 -B tasks/evidencias/062/installation_cases.py target/release/aether
```

Lote `20261221-015559-6eaf29d661`, diretório `target/differential/suites/aet-169/20261221-015559-6eaf29d661`, evidence-run `225559.3wSgVxLK`, **7/7 aprovados**, exit 0. O lote conserva argv, stdout, stderr e exit de cada subcomando. A instalação verificou os logs dos serviços de dados pela regra `diagnostics::check_installation` antes de retirar a scratch (ADR 084); os logs internos descartados pelo modo usual `install` não foram retidos como evidência independente. Nenhum teste de execução é inferido desse resultado.

| Caso | Resultado observado |
|---|---|
| Fixture própria | APK versão 1, versão 2 com mesmo certificado, versão 1 com outro certificado, APK unsigned produzidos. |
| Recusas antes de commit | Unsigned 3, alteração em bytes autenticados 3 (`V3_SIG_APK_DIGEST_DID_NOT_VERIFY`), SDK indisponível 3, destino symlink 3 com sentinela intacta. Nenhuma instalação nova nessas tentativas. |
| Commit | Preflight 0, v3, perfil compatível e registro pendente; install 0, `instalado, admissão de execução pendente`. Cópia de APK e base.apk idênticas no digest, CE/DE e identidade do volume verificadas, recibo privado publicado e `launcher-v1` ausente. |
| Lista e admissão | `list apps --json` 0 com uma linha do pacote em `installed-pending-admission`, SHA-256 idêntico, version 1, target 35 e launcher. `resolve` 3, `install --check` 3. |
| Mesmo digest | install 3, estado e bytes da instalação existente idênticos. |
| Versão nova, mesmo certificado | install 3, estado e bytes anteriores idênticos. |
| Mesmo pacote, certificado novo | install 3, estado e bytes anteriores idênticos. |

APK v1 SHA-256 `e48aebe51aa8152b84df0834185761c228f38d03ba62e186d41e634d7e208733`, certificado verificado `baebfc5b282240148c4ea4acb6ca37b0283f9ca9e5f3f718ba3b5d19ba1b8155`. APK unsigned `27a1eeca41e6f997617a64c1bfe6cb29d30df3307d04ba4b837f7dd582aa0791`, versão 2 `96aa37628526c2df94c2dcafc09d19f529ce45ea6ec16243c8076962e8705615`, versão 1 com outro certificado `d3d73ef55c208e559af8d4999b5f0b3d9e0541c8b3e1f5dc2e672bd08b31a0a1`. A inspeção posterior da instalação confirmou APK de 8396 bytes e recibo com modo 0600, CE e DE modo 0700, igual identidade nos dois diretórios e digest do base.apk correspondente.

## Pendente

A prova CLI conclui o recorte de instalação inativa para o perfil demonstrado. A prova integrada de identidade, Settings persistente, contratos dos três regimes, confinamento efetivo e M00 segue nos [recortes e etapas posteriores](identidade-sessao-investigacao.md). Os critérios oficiais da AET-062 continuam abertos.
