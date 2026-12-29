# AET-247 · Custo da projeção de PackageInfo

Plano sobre 33b766c6. Seguir a [análise de identidade](plano_identidade_157a.md). As duas rotas de projeção, authority/projection.rs e authority/others/listing.rs, primeiro verificam visibilidade, seleção de fábrica e flags. Quando solicitam certificado, reported_signing produz um valor temporário para app_info::complete. O caminho normal de microg.rs copia o certificado e toda a história, até para GET_SIGNATURES que precisa apenas do mais antigo. Além disso calcula o digest antes de verificar se a política sequer se aplica. Separar o custo do temporário do custo dos campos finais.

Preservar a política e os predicados de origem, permitir o cálculo de digest apenas nos dois pacotes que já dependem dele com a opção ligada, sem mudar o resultado em nenhum dos ramos. Uma identidade efetiva diferente continua tendo dono temporário e não pode alimentar instalação, atualização ou verificações de permissão. Usar Cow no limite interno e as_deref nos dois consumidores. Não guardar referência depois de montar a resposta. Nenhum cache global, reuso de digest de APK ou mudança de opção na CLI e no Settings.

R247-IDP3 observa o número de chamadas ao adaptador de digest em pacotes excluídos e nos dois nomes candidatos. O adaptador sintético sempre devolve identidade não elegível. Exigir preservação do esquema, certificado e histórico em todos os casos e uma chamada nos caminhos em que a verificação é exigida. R247-IDP4 observa clones, flags separadas, juntas ou ausentes, falta de assinatura e linhagem rotacionada. Repetir PV6, PV8, PV9 e SNP5 para cobrir seleção, ordenação de erros e controles da opção. Reversão conjunta da assinatura interna e dos dois consumidores sem modificar as expectativas ou a variante de is_play_store.
## Execução no Mac ARM64 em 29/12

Python 3.11.6, rustc 1.100.1, macOS 27.0. Prefixo run-20261229-. Executar individualmente `python3 -B -m unittest tests.reconstrucao.report_cost.ReportCost.test_report_cost` e o mesmo comando com `test_package_fields`. As duas versões de microg foram preparadas em 060510.cdyng0Wy e aplicadas em 060511.UjZdUdp4 sem alterar o trecho local.

| Seletor | Red | Green | Refactor |
|---|---|---|---|
| IDP3 | 060427.yY6h5VSz | 060726.cgP8VRT4 | 060739.vA5bH06o |
| IDP4 | 060429.Jg1Ap5pY | 060727.r7gSomGS | 060740.6vlQNqAt |

Com a opção desligada, três chamadas de digest passaram a zero. Com ela ligada, três passaram a duas. Ambas correspondem aos únicos nomes candidatos, sob a verificação original do certificado. O piloto reforçado exige o mesmo endereço do registro emprestado no caso negativo. O contador de clones nas combinações sem campos, assinatura antiga, moderna e ambas passou de 0/1/2/2 a 0/0/1/1. O campo moderno final continua sendo próprio. O controle usa identidade sintética inválida, não instala APK nem comprova novos certificados.

PV6, PV8, PV9, SNP4 e SNP5 em 060727.I8htMpk9, 060728.xX5XYnAK, 060729.kdim65Qr, 060729.A5JU5xq5 e 060730.yXGDuDaE. VAR1, VAR2 e VAR4 em 060730.0xNqlqrf, 060730.Wb0aSH0u e 060730.X7g7oP1w. Todos com saída zero. Os dublês preservam a projeção de teste e retornam Cow::Owned. O corte de SNP5 encontra a mesma função sem exigir que o parêntese venha antes dos parâmetros de vida.
