# AET-245 · Caracterização dos leitores de criação

Plano em `f8e8c0ad` a partir da [triagem](triagem_createargs.md). Etapa inicial de estudo, novos controles Python em `tests.reconstrucao.create_proof.CreateProof`, sem alterar ferramentas, prova do Core, protocolo, logs do serviço ou testes antigos. Extrair os corpos reais em tools/android_session/session.py sem importar o adaptador, iniciar Android ou abrir dados de sessão. Diretórios privados sintéticos e entradas inventadas. Controles de caracterização documentam o comportamento atual, inclusive limites. Eles não estabelecem conformidade onde o leitor aceita pouca evidência.

- R245-CPR1 test_activity_uid. Limites de UID, pacote literal, modo, usuário, volume, sucesso, ausência, repetição e conflito. Medir se a versão exata e uma resposta truncada têm efeito.
- R245-CPR2 test_setup. Comparar packages.list completo e seinfo com dados fictícios, ausência e divergência de UID, inversão de conflitos e SDK. Isolar somente a validação dos registros lacrados, que ocorre antes da leitura de CreateArgs.
- R245-CPR3 test_death. Os três marcadores de transcript com 5 ou 7 pacotes, ausência de cada marcador e existência de qualquer CreateArgs, inclusive falha e pedido externo.
- R245-CPR4 test_live_inventory. Confirmar se o caso vivo com nomes e diretórios completos mas sem mapeamento de UID executa a verificação de propriedade. Repetir com um registro conhecido e com erro de serviço para distinguir falta de observação de falha explícita.

Referência Android 15 r1. [Installer.java, criação e lote](https://github.com/aosp-mirror/platform_frameworks_base/blob/android-15.0.0_r1/services/core/java/com/android/server/pm/Installer.java#L214-L228) associa usuário, volume, pacote, flags, appId e SDK à requisição. A opção de SDK acrescenta um bit. [O retorno do lote](https://github.com/aosp-mirror/platform_frameworks_base/blob/android-15.0.0_r1/services/core/java/com/android/server/pm/Installer.java#L367-L377) conclui cada operação de acordo com sua própria exceção. [AppDataHelper.java](https://github.com/aosp-mirror/platform_frameworks_base/blob/android-15.0.0_r1/services/core/java/com/android/server/pm/AppDataHelper.java#L198-L250) obtém o SDK do estado do pacote e pode tentar recuperação individual após erro. Repetição não implica falha por si só. O AOSP não prescreve a expressão regular, verificação de boot ou política de evidência do Aether. A leitura da tag não constitui execução diferencial.

## Execução em 29/12/2026

Uma seleção por processo em macOS 27.0, Python 3, sem Cargo, rustc, volume real ou import de session.py. Casos novos com `ast` restrito às três funções indicadas. Conferir a revisão da árvore ao interpretar os achados.

```sh
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$(umask)" python3 -B -m unittest tests.reconstrucao.create_proof.CreateProof.MÉTODO
```

| ID e método | Recibo final (saída 0) | Resultado observado na fonte atual |
|---|---|---|
| R245-CPR1 test_activity_uid | `070532.Dde1WuPn` | Aceita 10000, 10009 e 19999, repetição idêntica e o modo 1 quando solicitado. Recusa zero ocorrências, pacote parecido, modo incorreto inclusive bit extra, usuário e volume errados, falha, UID divergente e SDK negativo. SDK decimal diferente e linha interrompida logo depois de Ok(()) passam. |
| R245-CPR2 test_setup | `070532.6iYCW6gn` | Com os oito itens esperados em packages.list (SDK sandbox sem criação), falta de android, UID divergente ou divergência final falham. Inverta a ordem dos registros em conflito e o mapa aceita. O estado correto de packages.list com SDK de criação 34 em vez de 35 passa. Uma linha com Err também satisfaz o mapa isoladamente. |
| R245-CPR3 test_death | `070532.EWQg3EGj` | Com ou sem provedores, exige os três marcadores e rejeita CreateArgs mesmo parcial, externo ou com erro. Ausência de marca de criação com transcript completo é aceita. Não confundir com prova de ausência de efeitos num processo morto no meio do método. |
| R245-CPR4 test_live_inventory | `070532.hUfjVW7e` | Inventário sintético completo de cinco pacotes sem registros em stderr passa com zero chamadas a inode_identity. Inserir um único registro android válido alcança a consulta, que o dublê interrompe intencionalmente. Err e evento installd.failed recusam antes de chegar à consulta. |

A primeira montagem passou CPR1 e CPR3 (`070523.6WvIJ4Z1`, `070523.PBtsa1hL`). CPR2 `070523.ACt4qFJQ` detectou dois rótulos incorretos na fixture, corrigidos segundo as linhas 2067–2068. CPR4 `070523.2F8Cee09` atingiu resolução do nome MODULE ausente no dublê, incluído com o pacote do perfil. Ambos retornaram 1 por montagem. Não são Red de produto. A aprovação de caracterização registra limites, sem declarar correta a aceitação de uma divergência.

## Alcance da lacuna e contrato mínimo para decisão

- `check_installd_boot` (:2207–2297) confere nomes dos diretórios contra o conjunto packages, depois percorre apenas o mapa derivado de stderr. O dublê de CPR4 falha na primeira consulta, portanto o sucesso sem registros demonstra que o laço de identidade pode ser vazio. A origem dos nomes é independente do registro. O produtor escreve depois da operação. Uma ausência de registro não prova que houve corrupção real, mas impede concluir que os proprietários foram verificados. `check_package_settings` é chamado só com package_storage (:4690–4692), após a checagem de boot (:4618–4624). Não generalizar o falso positivo isolado para toda sessão. A rejeição antecipada de Err no caminho vivo mitiga especificamente a linha falha de CPR2.
- Primeira mudança elegível após aprovação. No ramo vivo, após acrescentar probe e HOME com seus modos próprios e antes do laço de identidades, exigir cobertura de **todos** os pacotes esperados com evidência apropriada. Manter a verificação existente de entradas excedentes, até demonstrar se seu conjunto pode ser fechado por igualdade. Não fabricar UID a partir de packages.list ou do próprio diretório. Provar falta total e parcial e conferir que cada item esperado causa leituras. O caso morto deve continuar decidido separadamente, com rejeição de qualquer resultado de criação, e manter o SIGKILL explícito de :4066–4069.
- Para migrar o formato, um único leitor de linhas completas, validado por versão e por produtor, deve indicar presença de tentativa registrada, resultado, volume interno e user 0, papel do pacote vinculado à seleção, modo exato e appId, sem depender do texto livre. Manter a precedência de falhas no ramo vivo. Recusar conflito anterior no mapa de sistema e comparar SDK exato são decisões funcionais adicionais. Precisam de contrato independente de qual SDK é esperado, caso de recuperação admissível e provas novas. Não derivar o SDK de versão longa da lista. O recibo privado continua obrigatório na rota que o exige e continua pertencendo ao Core.
- Após decidir a correção, construir Red específico sob a nova política e preservar a caracterização de f8e8c0ad como referência histórica. Até essa etapa de caracterização o leitor permaneceu intacto. A matriz integrada com setup, morte, provedor, DE, reabertura, HOME e APP1 continua em fase 4.

## Separação entre diagnóstico e política

Os quatro resultados históricos acima incluem diagnósticos transitórios. A montagem publicada foi reduzida aos controles legítimos. Não há asserção exigindo que um leitor futuro aceite divergência, linha truncada, erro isolado ou mapa vazio. Em CPR4 o teste usa o conjunto completo antes de alcançar a primeira verificação. A repetição individual passou em `070707.sENvYg7i`, `070707.YXSSeQVw`, `070707.pjFld3b9` e `070707.gmSTEIvc`. Os dados de diagnóstico permanecem nesta nota.

`tools/architecture/legacy.json` não contém `tools/android_session/session.py` em files nem inline. A classificação de `inventory.py:26–33` não o torna entrada protegida. O hash histórico de base.tsv é de inventário, distinto do hash em f8e8c0ad, e o mapa AET-252 prevê redistribuir o adaptador. A condição de prova continua exigindo preservar os cenários e seu alcance. A inicialização do adaptador continua sensível a leituras adicionais em `tests/support/session_inputs.py`. Nenhuma nova dependência de inicialização ou ferramenta avulsa prevista.

### Próximo Red

O ponto de verificação independente é o conjunto de diretórios já exigido, antes do laço que usa o mapa para inspecionar donos. O conjunto de pacotes previstos pode ser calculado sem consultar o log. O [AOSP em AppDataHelper.java](https://github.com/aosp-mirror/platform_frameworks_base/blob/android-15.0.0_r1/services/core/java/com/android/server/pm/AppDataHelper.java#L399-L426) separa apps não core adiados e conta preparações antes da execução do lote. O contador não garante presença de um resultado por pacote. No adaptador, `profiles.py:129–133,186–190` permite perfil AOSP sem package_storage e condiciona provedores a package_storage. O caso de morte continua separado. Exigir cobertura por inclusão apenas depois de compor os modos de Activity e HOME evita tratar uma instalação DE como ausência ou confundir o pacote do serviço de sandbox com um pacote que requer diretório.

R245-CPR5 `test_missing_creation` deve recusar inventário completo com evidência ausente ou incompleta, e aceitar cinco pacotes comprovados com todas as leituras de identidade. R245-CPR6 `test_profile_coverage` deve detectar omissão de um item adiado na presença de outros registros e direitos corretos, preservando o caso positivo com provedores, módulo, localização, probe e HOME. Não tocar em scripts de testes históricos.

## Verificação de elegibilidade antes do corte

Foram encontrados dois installd.stderr preservados em sessões de target/differential, ambos de QuickCore, sem CreateArgs ou managed.stderr. Não pertencem à chamada de `check_installd_boot` aqui tratada. A conferência de recibos históricos considerou comandos diretos do adaptador com --aosp-profile, resultado zero e mensagem de preparação do inventário. Encontrados 35, quatro com cinco pacotes sem persistência da lista e 31 com confirmação de packages.list. Exemplos por recorte, sem copiar saídas de sessão ou conteúdo do usuário.

| Perfil histórico | Ocorrências | Recibo representativo |
|---|---:|---|
| Cinco, sem package_storage | 4 | 10/12 `212235.g9N7ApWI` |
| Sete, com pacote persistido | 12 | 11/12 `093015.6uRLo7yL` |
| Sete, reabertura | 5 | 11/12 `090336.GXz02dx5` |
| Nove, com provedores | 12 | 11/12 `125846.LapjJKkb` |
| Nove, sem provedores no comando | 1 | 11/12 `114901.tFZ6vIVE` |
| Treze, reabertura com lançamento, provedores, módulo e localização | 1 | 15/12 `201148.dZ1uZCvl` |

Os relatórios atestam execução anterior dos perfis, não preservam os CreateArgs individuais que permitiriam reavaliar a nova guarda. A decisão se apoia adicionalmente nas seguintes condições da revisão ativa.

- `tools/android_session/profiles.py:130–155,186–190` condiciona provedores e persistência a package_storage. Módulo e localização também seguem essa dependência. Quando habilitada, a comparação posterior em `check_package_settings` já exige o mesmo vínculo de UID por pacote, inclusive na reabertura, com exceção da SDK sandbox que não integra os diretórios exigidos. Sem package_storage o perfil de cinco pacotes não usa volume persistente. `installd/layout.rs:108–141` cria somente o layout base sobre raiz vazia ou verifica o layout existente. Diretórios herdados não provam os atributos de cada item.
- A instalação com CE bloqueado exclui somente a pasta de dados CE do alvo e já obtém a identidade por flags 1. Se HOME está sendo instalado, a do probe é reconstruída com flags 3 e a de HOME com 1. Não houve exceção legítima identificada ao conjunto exigido, sem presumir que toda imagem Android externa siga a mesma regra. A morte do serviço segue o retorno antecipado anterior. A reabertura privada por OPN1 não aciona a condição só por existir.
- A guarda local limita-se a exigir que cada pacote do inventário tenha uma entrada no mapa antes das leituras. Não ressignifica o formato de campo, não recusa repetições válidas nem introduz precedência nova entre valores conflitantes. A completude da sintaxe dos registros, o SDK exato e a migração de Debug para evidência fechada continuam abertos.

## Resultado do corte autorizado

Alterado exclusivamente `check_installd_boot` em `tools/android_session/session.py:2269–2272`. A marca de erro é fixa e não reproduz o nome faltante. Em vez de novo verificador sem consumidor, o próprio leitor vivo compara a cobertura antes de começar a iteração final. As checagens de entradas excedentes, APK, conteúdo e identidade, inclusive o circuito separado de morte, permanecem no mesmo lugar.

| Caso | Red (1) | Green (0) | Refactor (0) |
|---|---|---|---|
| CPR5 | `070842.JhLE1GSe` | `071052.7Du4L81w` | `071059.KTQLOSwV` |
| CPR6 | `070842.JUs3Hsqm` | `071052.fNEkXT6X` | `071059.fS9AVd9R` |

No Red o leitor não recusou três ausências em CPR5 nem quatro omissões em CPR6. No Green a inclusão do conjunto cobriu as duas rotas. No Refactor a comparação usa a visão das chaves em vez de solicitar conversão do dicionário em conjunto. Não há releitura de arquivo, mudança em IPC ou estimativa de ganho temporal. Os positivos comparam todos os caminhos consultados, 40 para os cinco pacotes e 109 para os 14 do caso sintético de HOME com DE. São fixtures de função, sem alegação de perfil de lançamento integrado nessa combinação. Repetição individual de CPR1–4 após a guarda, todas com saída 0 em `071058.eM0RBCDb`, `071058.QT6GiGvk`, `071058.lFKSkhfX` e `071058.Xo2Lgyux`. Reverter apenas a guarda voltaria a permitir cobertura vazia. Sem mudanças em dados, testes legados ou ABI.
