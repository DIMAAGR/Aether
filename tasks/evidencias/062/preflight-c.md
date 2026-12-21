# AET-062 · Preflight estático autenticado, etapa C

Base `363b4089` (build 88), `quickcore/aet-169`, alteração local em 20/12/2026. Recorte 1 do [plano](admissao-generica.md). A autoridade operacional de instalação e lançamento continua condicionada ao registro compilado. A etapa C permite análise estática e testes unitários; o provisionamento e a execução ficam no lote D/F.

## Implementação

- `install --preflight <caminho.apk>` existe no build com `keystore`. O comando novo permite avaliar um arquivo fora do registro. `install --check` conserva a procura pelo digest reconhecido, inclusive seu resultado e código de saída nas negativas AET-118. A instalação e a abertura continuam consumindo `visual::source` e `AdmittedApp`.
- `visual::read_source` compartilha a leitura existente de arquivo regular, sem seguir o link final, limitada a 16 MiB. O preflight rejeita também uma leitura que ultrapasse o teto e não usa o nome externo como identidade. `doctor::check_bytes` produz o inventário e as verificações de ELF de uma só inspeção, com os mesmos limites de ZIP, AXML, DEX e bibliotecas. A API `doctor::check` conserva as verificações e as duas fases indeterminadas anteriores.
- `package::signature` concentra a chamada ao verificador da AET-073. O mesmo Java e o mesmo JAR fixado do SDK 36.1.0 continuam atendendo `inspect --signature`, com a saída original encaminhada e os códigos 0, 3 e 4. O preflight passa os bytes já lidos, captura a resposta, exige API 35, v2/v3/v3.1, SHA-256 coincidente, certificados hexadecimais canônicos e protocolo de linhas completo. Duplicatas, campos desconhecidos, truncamento e digest divergente invalidam a resposta. Receber esses certificados não autoriza os signatários.
- `admission_check` cruza o digest autenticado, inventário e controles de Doctor. O perfil exige um signatário, nomes Java representáveis, versionCode positivo, SDK mínimo numérico até 35, target explícito numérico no limite do registro existente e o mesmo perfil de launcher habilitado, alias declarado, processo único, ausência de sharedUserId e ARM64 quando houver bibliotecas. O namespace `dev.aether.*` fica reservado às fixtures fixadas, e para este perfil externo os prefixos `android.*` e `com.android.*` ficam reservados à plataforma. Um alvo posterior à API 35 ainda pode ter mínimo compatível. Controles ELF/host incompatíveis ou indeterminados reprovam o perfil estático.
- A resposta separa a verificação criptográfica, a compatibilidade estática e o reconhecimento pelo registro (digest, signatário e manifesto). Um perfil compatível pendente recebe 0 somente no comando novo. Entrada ou perfil recusado recebe 3; erro do SDK, do host ou do protocolo recebe 4. A linhagem é evidência diagnóstica. Runtime, recursos em execução, contratos de serviços, identidade persistente, splits, atualização e isolamento de identidades externas demandam suas próprias provas.

## Controles locais preparados

| Caso | Resultado esperado | Implementação |
|---|---|---|
| Respostas v2, v3, v3.1, múltiplos signatários, linhagem original → atual | Parser retorna esquema, digest e certificados completos | `signature_responses_bind_the_digest_scheme_and_certificates` |
| Digest divergente, API/esquema fora do perfil, campo inválido, certificado fora do formato, duplicação, truncamento, ordem e UTF-8 inválidos | Nenhuma identidade retornada | `malformed_or_unbound_signature_responses_fail_closed` |
| Inventário externo autenticado, alvo 36 e mínimo 24, sem linha revisada; linha conhecida com ELF incompatível | Perfil e reconhecimento avaliados independentemente | `profile_and_registry_are_independent` |
| Múltiplos signatários, identidade reservada, versão zero, SDK fora do perfil, launcher ausente, alias incompleto, processo remoto, sharedUserId e ABI sem ARM64 | Perfil incompatível | `external_candidate_profile_refuses_unsupported_shapes` |
| Diretório, symlink, arquivo grande, ZIP inválido e entrada ausente | Recusa/erro esperado e leitura sem alteração da entrada | `preflight_only_accepts_regular_bounded_apks` |
| Recusas históricas de digest, pacote, versionCode, target, launcher, alias, sharedUserId, processo e ABI | Mesmos resultados anteriores | `the_admission_profile_names_each_refusal` |

A execução agrupada Rust da etapa C seguiu com a AET-169, árvore de trabalho sobre `363b4089`. Em Darwin 27.0 ARM64, Rust 1.100.1 (20ddd0171), JDK 25 e SDK Build Tools 36.1.0, o registro bruto local `run-20261220-221533.ukc8EPIx` (evidence-run) contém os cinco testes novos e o controle histórico de catálogo aprovados. Resultado da biblioteca agrupada: 795 aprovados, zero falhas, 25 ignorados, exit 0. Os ignorados não entram no aceite.

## Prova estática CLI executada

`preflight_cases.py` usa o executor de lotes existente, grupo `aet-169`, com stdout, stderr e exit de cada subcomando. APKs do cache são conferidos por digest antes e depois. O material alterado é uma cópia privada da fixture Counter dentro do lote. Nenhum comando instala ou executa APK.

| Caso | Expectativa |
|---|---|
| Counter e Calculator | Preflight 0, registro reconhecido e `--check` 0 |
| Notes e OpenCalc | Preflight 0, registro pendente e `--check` 3 |
| Counter e OpenCalc sob nome arbitrário .bin | Mesma resposta e códigos de seus originais |
| Music da imagem | Preflight 3, assinatura verificada, perfil incompatível e `--check` 3 |
| Counter unsigned e cópia com alteração dos bytes autenticados | Preflight 3 sem publicar signatário |
| SDK indisponível | Preflight 4, `--check` 0 |
| Symlink, diretório e arquivo acima de 16 MiB | Ambos os comandos retornam 3 |

Build 89, revisão `718c0fce`, SHA-256 da CLI `0c491205672fc51c7a0806ef739afc44e55d2dcc9b4126956bbf3c3f68e3fa5f`. A implementação da AET-062 está em `7b34ee0c`. Foram usados os artefatos de origem fixados no instrumento, JDK 25 e apksig do SDK 36.1.0. Reprodução desde a raiz do checkout, restaurando a máscara original no filho do evidence-run para preservar a transparência do wrapper:

```sh
aet062_mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$aet062_mask" python3 -B tasks/evidencias/062/preflight_cases.py target/release/aether
```

O primeiro lote `20261221-012214-9678820bee` (evidence-run `run-20261220-222214.WG9kLLaP`, exit 1) aprovou 10/11, com as respostas completas em `target/differential/suites/aet-169/<lote>/<caso>/`.

| Caso | Preflight observado | Check observado |
|---|---|---|
| Counter e cópia .bin | 0, v3, registro reconhecido | 0 |
| Calculator | 0, v2, registro reconhecido | 0 |
| Notes | 0, v2, registro pendente | 3 |
| OpenCalc e cópia .bin | 0, v3, registro pendente | 3 |
| Music | 3, v3, registro pendente, namespace da plataforma | 3 |
| Counter unsigned | 3, assinatura não verificada, sem signatário | Não chamado |
| SDK indisponível | 4 | 0 |
| Symlink, diretório, arquivo acima de 16 MiB | 3 em cada | 3 em cada |

O caso originalmente chamado `aet062-altered` recebeu 3, mas falhou na asserção criptográfica: a mudança escolhida dentro do bloco de assinatura resultou em outro SHA-256 do arquivo com o mesmo signatário verificado pelo apksig. O perfil recusou o namespace reservado fora do registro. Preservada a saída original. O caso não era uma prova válida de alteração de bytes autenticados.

O controle substituto altera metadado ZIP autenticado de uma cópia do próprio Counter, preservando o conteúdo de todas as entradas e seus CRCs. O lote seletivo `20261221-012257-2698c049f4` (evidence-run `run-20261220-222257.XUyLWtFd`, exit 0) aprovou 1/1. Preflight 3, sem signatário, diagnóstico `V3_SIG_APK_DIGEST_DID_NOT_VERIFY`; check 3, sem linha revisada. Nenhuma mudança na implementação entre os dois lotes. Reproduzir apenas esse controle com o argumento `--only authenticated-content-altered`.

Os dez casos aprovados no primeiro lote e o controle corrigido fornecem evidência das condições estáticas do recorte 1. A identificação externa pendente permanece distinta da admissão operacional. A matriz de instalação, identidade de sessão e confinamento integrado permanece pendente na AET-062. A regressão integral e M00 entram no encerramento do lote conforme ADR 075/085.
