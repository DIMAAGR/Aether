# AET-247 · Preparação do catálogo e buscas de admissão

Base de investigação `d83a14e6`. Esta unidade segue a [revisão por método](revisao_admission.md). Escopo de produto limitado a parse, visual_package, from_digest e VisualFixture::app em `src/subsystems/android/admission.rs`, com eventual auxiliar privado de conversão entre posição e handle. As alterações paralelas nos nomes Java são independentes. Não modificar a validação, as entradas ou o conteúdo dos registros.

## Plano antes do Red

- **R247-ADM1** conta as formatações do prefixo de pesquisa de pins em um catálogo válido e exige no máximo uma construção por linha assinada. Preservar espaço final e correspondência por digest e arquivo, a ordem determinada pelo arquivo assinado, o segundo next para detectar duplicidade e o diagnóstico de pin excedente. Não criar índice persistente.
- **R247-ADM2** conta entradas no getter registry, separadas de inicializações do OnceLock. Exigir uma consulta por procura no catálogo com acerto inicial, tardio ou ausência. Confirmar a mesma posição retornada, sem depender da ordem do enum. Manter o caminho de sessão em primeiro lugar quando aplicável.
- **R247-ADM3** verifica limites de identidade em processo privado. Preservar tags, ordem com entradas verificadas permutadas, recusa de ambiguidade e ausência de pin, exclusão da identidade de sessão do catálogo, idempotência exata e recusa de substituição ou colisão por digest. A sessão deve continuar visível onde o contrato já a contempla sem consultar o catálogo quando há correspondência direta.

O piloto usa os registros compilados, VisualFixture e código de admissão corrente. Instrumentação somente na cópia temporária. A execução será por nome exato em processos separados. Uma divergência de identidade ou erro bloqueia o corte independente das contagens. Reversão local por operação, sem desfazer alterações de nomes Java ou remover os controles adicionados.

## Resultado das alterações

| Símbolo no arquivo resultante | Decisão |
| --- | --- |
| `parse` 359 | changed. Construir o prefixo uma vez por linha assinada antes de filtrar verified.lines(). A iteração continua linear por fixture, com o segundo next e a verificação de excedentes preservados. Não há novo custo residente após a inicialização. |
| `AdmittedApp::visual_package` 166 | changed. Manter a sessão antes do catálogo. Comparar as linhas compiladas diretamente por pacote, sem construir handles para inspecionar os candidatos. |
| `AdmittedApp::from_digest` 178 e `VisualFixture::app` 254 | changed. Buscar a posição da linha compilada por digest ou pela fixture, preservando o erro esperado para ausência de fixture e a distinção entre catálogo e processo. |
| `AdmittedApp::registered` 184 | Novo auxiliar privado usado pelas duas buscas de identidade. Uma resolução da fatia, comparação por posição e handle apenas para a correspondência. A conversão da posição em u8 é limitada pelas 64 linhas já verificadas em parse. |

Green realizou as duas buscas por posição diretamente. O refino concentrou a conversão em registered, sem repetir a enumeração para calcular o índice. all continua disponível para enumeração, for_process_digest consulta primeiro a sessão e bind_session ainda rejeita digest de linha compilada. O restante desta unidade segue como mantido no inventário. Os cinco testes legados foram comparados como bloco com a base e ficaram idênticos. Não se afirma execução desses testes.

## Medição local e reprodução

Ambiente da série de 28/12/2026 em macOS 27.0 arm64, rustc 1.100.1 edição 2024 e Python 3.11.6. Cada piloto temporário inclui visual_fixture.rs e copia a parte de produção de admission.rs, com includes apontando para os arquivos originais. Habilita na cópia os ramos de sessão da feature keystore. O cálculo de digest do conjunto está fora da medição e falha explicitamente se for chamado. O contador de formatações observa o sufixo literal `.apk ` no resultado do format! durante parse de fixtures válidas. O contador de registry observa entradas na função, sem confundir chamadas e reconstruções. Prefixo local dos registros `run-20261228-`.

| ID e seletor final | Antes | Green | Refactor |
| --- | --- | --- | --- |
| R247-ADM1 · test_pin_prefix | 195431.DF1ilQFG | 195450.0i4rzYJV | 195501.3W1387JI |
| R247-ADM2 · test_registry_visits | 195436.9NQ5Mn2u | 195452.M1QPt62T | 195502.zt2JtDQR |
| R247-ADM3 · test_identity_boundaries | 195437.f5zlMwSv | 195453.Bb8zyzpS | 195502.ToyrU39P |

- ADM1 saiu com 1 em Red e observou 36 construções para seis fixtures. O resultado nas duas fases seguintes foi seis.
- ADM2 saiu com 1 em Red. Os pares de buscas por digest e pacote no início, fim e na ausência, seguidos pelas seis fixtures, visitaram registry [2, 2, 8, 8, 8, 8, 2, 3, 4, 5, 6, 7] vezes. Green e Refactor observaram uma visita em cada busca.
- ADM3 é controle de preservação. Passou nas três etapas, inclusive para recusa da segunda identidade e manutenção da primeira. Uma busca direta da sessão por pacote ou digest processual não visitou registry. Todos os Green e Refactor saíram com 0.

Executar uma operação por vez com o seletor da tabela.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" python3 -B -m unittest -v tests.reconstrucao.admission_cost.AdmissionCost.test_pin_prefix
```

O ganho demonstrado é limitado a formatações e acessos à função. As buscas permanecem lineares. Não há prova de tempo de abertura, disputa entre threads, assinatura APK, integração com o worker ou medição de alocações. Nenhuma mudança de configuração ou exposição no Settings.
