# AET-062 · Instalação autenticada persistente, etapa C

Base `b6917378`, branch `quickcore/aet-169`, árvore de trabalho em 20/12/2026. Recorte 2 do [plano](admissao-generica.md), com [matriz de implementação](instalacao-persistente-plano.md). Os resultados abaixo são de testes locais e análise estática da implementação. Ainda não há evidência da execução do comando de instalação nova pelo binário integrado.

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

Os testes novos `pending_record_never_grants_an_admitted_launch`, `rollback_is_bound_to_the_staging_inode_and_never_follows_links` e `stopped_installation_has_a_stricter_profile_than_preflight` constam individualmente como `ok`. Os controles de assinatura, preflight, alocação ordinária e usuário parado também foram preservados. O teste de formato da lista no binário foi preparado, mas não pertence ao inventário `--lib`; permanece sem contagem de execução nesta evidência.

Dois lotes intermediários registraram primeiro `dead_code` para `InstalledCode::direct_roots`, resolvido pelo reuso no mesmo caminho `admit_direct`, e depois `E0308` pela sombra de uma variável da cópia do APK sobre o estado booleano de publicação. Foram corrigidos e os quatro comandos finais acima passaram. Preserve-se a saída original intermediária. Nenhuma correção alterou o perfil de isolamento ou acrescentou dependência de SystemServer à instalação inativa.

## Revisão antes do build 91

O contrato de `Permissions::install` exige aplicativo comum não assinado pela plataforma e sem privilégios de sistema. A verificação adicional usa os certificados já decodificados durante a construção da imagem de pacotes em `Product::files` e recusa certificado idêntico ao de qualquer pacote da imagem. O controle unitário `ordinary_installation_refuses_certificates_of_the_platform_image` prepara certificado distinto aceito e duas identidades de sistema recusadas. A revisão não muda permissões, política ou pinos. A validação agrupada seguinte aprovou 810 testes de biblioteca, 0 falhas, 25 ignorados (`225024.YK9h0u6r`), inclusive `ordinary_installation_refuses_certificates_of_the_platform_image`. O controle adicional com APK da Calculator aprovou 1/1 (`225055.VkyvAwoR`). Os dois Clippy release com `--all-targets -- -D warnings` passaram, com keystore (`225056.tiq6yAgA`) e sem keystore (`225102.sveGqMqO`). Todos exit 0.

## Pendente

O [instrumento de CLI](installation_cases.py) usa fixture de pacote próprio externo à tabela, chave de teste temporária, versões 1/2, assinatura v2/v3, `--check`, `--preflight`, implantação sem boot, estado da lista, resolução recusada e controles de duplicata/adulteração/symlink. Aguardar build 91 e executar sob autorização da frente, sem lançamento do APK. Os resultados completos serão registrados aqui. A prova integrada de identidade, Settings persistente, contratos dos três regimes, confinamento efetivo e M00 segue nos recortes e etapas posteriores. Os critérios oficiais da AET-062 continuam abertos.
