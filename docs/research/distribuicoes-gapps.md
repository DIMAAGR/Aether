# Importação de distribuições GApps · levantamento

Pedido do mantenedor em 27/12/2026, marco M07.5. Nenhum código do Aether mudou. Os três originais foram baixados com autorização e testados só no laboratório. Decisões propostas no [ADR 115](../decisions/decisoes.md#adr-115--importação-de-distribuições-gapps). Tarefas AET-227 a AET-233. Dados em [evidências](../../tasks/evidencias/227/README.md).

## Resumo

1. **A causa é o empacotamento.** O Open GApps reescreve os APKs que têm bibliotecas comprimidas, e isso apaga a assinatura moderna.
2. **O ZIP não está todo perdido.** 38 dos 106 APKs continuam com assinatura v3 válida, inclusive o Google Play Services e o Services Framework. Play Store, Drive e Gmail foram reescritos.
3. **Os originais desses três existem** no repositório de origem do Open GApps, nas mesmas versões, com SHA-256 publicado. Baixados em 27/12/2026, conferem no hash e na assinatura.
4. **A assinatura não é o único obstáculo.** O Play Services original usa `sharedUserId`, assinatura com rotação e permissões de sistema. O Aether recusa hoje as duas primeiras.
5. **O Open GApps parou em 2022.** Para uso atual, o candidato mais adequado ao Android 15 é o MindTheGapps, com pacote de 15/09/2026.
6. **Autêntico não é o mesmo que autorizado.** Não encontrei fonte pública em que o Google autorize esse uso fora de aparelhos certificados.

## 1. O que o ZIP contém

| Item | Quantidade |
| --- | ---: |
| Componentes `.tar.lz` | 98 |
| Arquivos dentro deles | 191 |
| Tamanho aberto | 4,23 GB |
| APKs | 106, de 84 pacotes. Há variantes por densidade de tela |
| Arquivos de voz | 59 |
| Bibliotecas `.jar` de sistema | 6 |
| Bibliotecas nativas avulsas | 3 |
| Configurações XML de sistema | 17 |
| Fora dos componentes | 16: instalador, ferramentas ARM, listas e assinatura do ZIP |

O pacote é um instalador de recovery. Ele roda `installer.sh` como root e copia arquivos para a partição de sistema. O Aether não precisa executar nada disso.

### Assinaturas

| Estado | APKs |
| --- | ---: |
| Assinatura v3 válida | 38 |
| Somente v1, válida para o `apksigner` | 1, um overlay do próprio Open GApps |
| Assinatura moderna removida, v1 ainda confere na regra do Android 6 | 62 |
| Sem nenhuma assinatura aproveitável | 5: Docs, Sheets, Slides, Recorder e Street View |

Nos 62, a v1 diz quem assinou e que as entradas cobertas não mudaram. Ela serve para **identificar** o APK. Não serve para instalar, porque o próprio arquivo declara que tinha v2 ou v3.

### Configurações de sistema

| Arquivo | Conteúdo | Tratamento proposto |
| --- | --- | --- |
| `privapp-permissions-google.xml` | Permissões privilegiadas para 76 apps. Play Services 89, Play Store 34, Services Framework 19 | Nunca conceder. Só relatar o que falta |
| `default-permissions*.xml` | Permissões dadas sem perguntar | Ignorar. O usuário decide |
| `google-hiddenapi-package-whitelist.xml` | 93 apps liberados para APIs ocultas | Ignorar |
| `google.xml` e outros `sysconfig` | Exceções de energia, associações e links | Ignorar, salvo contrato provado |
| Bibliotecas `.jar` e seus XML | `maps`, `media.effects`, câmera, telefone e VR | Só com um app que exija e com contrato próprio |
| Overlays | Trocam recursos do sistema | Ignorar |

## 2. Por que a assinatura some

A [issue 913](https://github.com/opengapps/opengapps/issues/913) relata o caso em 2021. O mantenedor do projeto confirma ali que o build mexe nos APKs, que isso não atrapalha na partição de sistema e que, fora dela, se devem usar os arquivos do repositório.

O código confirma. `buildapk`, em [inc.buildhelper.sh](https://github.com/opengapps/opengapps/blob/master/scripts/inc.buildhelper.sh), faz isto quando há biblioteca comprimida e a API é 23 ou maior:

1. extrai `lib/`;
2. apaga `lib/` do APK com `zip -d`;
3. grava as bibliotecas de volta sem compressão.

O bloco v2/v3 fica entre os dados e o índice do ZIP e cobre o arquivo inteiro. O `zip` não o conhece e o descarta. APKs sem bibliotecas comprimidas não entram nesse caminho. Isso é coerente com os 38 preservados. Outros 26 perderam o bloco sem ter nenhuma biblioteca no pacote final. Esse trecho não explica esses casos, e a causa continua aberta.

**Não há como reconstruir.** O bloco traz assinaturas feitas com a chave privada do Google, e o arquivo original não pode ser deduzido do remontado. A única saída íntegra é obter o original.

## 3. App comum e componente de sistema

Lido no Android 15 r1, em `InstallPackageHelper`, `ParsingPackageUtils` e `ApkSignatureVerifier`.

| Ponto | App instalado | Componente da imagem |
| --- | --- | --- |
| Integridade | O APK inteiro é verificado. Com alvo 30 ou maior, exige v2 ou superior | `skipVerify`: lê o certificado sem conferir o conteúdo, porque a partição já é verificada |
| Permissões privilegiadas | Não recebe | Recebe se estiver em `priv-app` e na lista |
| Permissões iniciais | O usuário concede | Podem vir concedidas por arquivo |
| Remoção | Completa | Volta à versão da imagem |
| Visibilidade | `<queries>` | `forceQueryable` vale |

Por isso o pacote funciona num celular modificado e falha no `adb install` e no Aether. **Aqui não existe partição verificada que substitua a assinatura.** Aceitar os remontados “como sistema” tiraria a única garantia de origem.

## 4. O que o Aether responde hoje

`aether install --preflight` sobre os 39 APKs aceitos pelo `apksigner`. Cada linha é a primeira recusa.

| Resposta | APKs | Leitura |
| --- | ---: | --- |
| Sem tela inicial | 24 | Componentes de fundo. Falta um tipo de instalação sem launcher |
| `targetSdk` fora do perfil | 4 | Declaram alvo menor que o mínimo |
| `sharedUserId` | 3 | As três variantes do Play Services |
| Processo inválido | 3 | Câmera, Telefone e Play Games. A investigar |
| Nome de plataforma | 2 | Chrome e um módulo da SystemUI |
| Maior que 256 MiB | 1 | App Google, 329 MB |
| Só v1 | 1 | Overlay do Open GApps |
| Compatível | 1 | Papéis de parede |

Limites adicionais lidos no código:

- `install_profile` recusa assinatura com rotação. Play Services, Services Framework e Play Games têm rotação de `f0fd6c5b…` para `7ce83c1b…`.
- Biblioteca estática compartilhada não é suportada. Chrome e WebView exigem a Trichrome na versão exata 404413833.
- A instalação publica um app por vez. Atualiza preservando dados e recusa troca de signatário e downgrade. Não há transação de vários apps nem comando para voltar à versão anterior.

## 5. Originais e fontes

O repositório [opengapps/arm64](https://gitlab.opengapps.org/opengapps/arm64) usa Git LFS. Cada ponteiro traz o SHA-256 e o tamanho do original.

| App | Versão no ZIP | Commit | SHA-256 do original | Bytes |
| --- | --- | --- | --- | ---: |
| Play Store | 82921510 | `35c96bad0f` | `f2d8a99b166db268cd12f4351a7a582f4e6676cacc90a9b7be8fbde02f9343e2` | 49.634.784 |
| Drive | 212668145 | `4b534f3084` | `9a181825171b3ee25a9efaff39e8d49f18c612794a2e5ffb45316aa3d4a8e097` | 86.339.584 |
| Gmail | 63090659 | `f26fd92feb` | `852141a596f00b2b5182b938f513610518095e24cfa6c51cd2fe0bbbdf2cb8d1` | 99.872.077 |

Em 27/12/2026 os três foram baixados com autorização. O SHA-256 confere e o `apksigner` aceita os três. [Evidência](../../tasks/evidencias/231/README.md).

| Fonte | Autenticidade | Autorização |
| --- | --- | --- |
| Repositório do Open GApps | Conferível por SHA-256 e assinatura | Redistribuição por terceiros. O projeto diz que cada componente segue a própria licença |
| Imagens dos Pixel | Direto do Google | Os [termos](https://developers.google.com/android/images) limitam a aparelhos Nexus ou Pixel da própria pessoa e vedam redistribuir |
| Imagem do SDK | Direto do Google. Drive e Gmail usam chave de teste, recusada pelo microG | Os [termos do SDK](https://developer.android.com/studio/terms) vedam redistribuir e limitam o uso ao desenvolvimento |
| Play Store em aparelho certificado | Direto do Google | Uso previsto, mas não exporta APK |

O Aether não hospeda, não embute e não espelha componentes do Google. O usuário traz o arquivo. Se o público puder usar o recurso, os termos precisam de leitura jurídica. Isto não é parecer.

## 6. As quatro distribuições

| | Open GApps | MindTheGapps | NikGapps | BiTGApps |
| --- | --- | --- | --- | --- |
| Situação | Fontes ARM64 paradas em maio de 2022 | Ativa. Android 15 ARM64 em 15/09/2026, 507 MB | Ativa. Catálogo de Android 17 em 19/11/2026 | Ativa |
| Formato | ZIP com `.tar.lz` por componente | ZIP com a árvore `system/` direta | ZIP com um pacote por app em `AppSet/` | ZIP próprio, não lido |
| APKs no build | Reescreve os que têm bibliotecas comprimidas | O script só copia, com `cp -r`, e assina o ZIP externo | Não achei reescrita no código lido. Parte das ferramentas é externa | Declara não alterar. Não achei o código do build |
| Verificação publicada | Hash dos originais no LFS | SHA-256 do ZIP | SHA-256, API mínima, permissões e dependências por arquivo | Não encontrada |
| Prova da assinatura aqui | Feita nos 106 | Pendente | Pendente | Pendente |

O catálogo do NikGapps registra Play Services 25.34.34 com API mínima 35, Play Store 51.2.44 com mínima 31 e Drive 2.26.107 com mínima 26. Pela API mínima, esses três caberiam no Android 15. O Services Framework do mesmo catálogo exige API 37 e não cabe. O importador precisa conferir cada peça, não só a versão anunciada pelo pacote.

**Regra comum.** O formato só diz onde estão os arquivos. Nome da distribuição, assinatura do ZIP e catálogo nunca substituem a assinatura do APK.

## 7. Play Services originais no lugar do microG

O GrapheneOS informa que roda os componentes oficiais no sandbox comum, sem privilégio, com uma camada que os adapta. É afirmação do projeto, não medida aqui.

| Critério | microG | Original sem privilégio |
| --- | --- | --- |
| Assinatura | Precisa da exceção do [ADR 104](../decisions/decisoes.md#adr-104--provedor-dos-serviços-google) | Verdadeira. Dispensa a exceção |
| Conta em app do Google | Usa lista própria de chaves | A conferir |
| Tamanho do manifesto | 43 telas, 72 serviços | 467 telas, 384 serviços, 47 provedores e 257 permissões pedidas |
| Privilégio | Não exige lista de sistema | Pede 89 permissões privilegiadas, que serão negadas |
| Memória em 8 GB | A medir | A medir, provavelmente maior |
| Licença | Apache 2.0, distribuível | Do Google, não distribuível |

Bloqueios conhecidos, em ordem:

1. **Identidade.** Play Services e Services Framework pedem `sharedUserId="com.google.uid.shared"`. O [ADR 110](../decisions/decisoes.md#adr-110--processos-globais-declarados-vinculados-ao-manifesto-assinado-e-ao-uid-da-sessão) recusa. A proposta é provar primeiro cada pacote com seu próprio UID e dados separados, a opção de menor privilégio. Hipótese: algumas funções falharão.
2. **Assinatura com rotação.** A leitura já existe, a instalação recusa.
3. **Permissões negadas.** O código original pode encerrar ao receber uma recusa que nunca vê no sistema. A camada do GrapheneOS existe por isso.
4. **Módulos Dynamite**, que o Play Services baixa e carrega dentro de outros apps. Precisa respeitar W^X e a leitura entre apps.
5. **Certificação.** Conta, loja e Play Integrity podem recusar o aparelho. Nada será falsificado.

Os dois provedores usam o mesmo nome de pacote e não coexistem no mesmo ambiente. Trocar um pelo outro apaga a conta, com aviso antes.

## 8. Arquitetura proposta

```mermaid
flowchart LR
  Z[ZIP do usuário] --> R[Ler e inventariar]
  R --> C[Classificar cada peça]
  C --> O{Assinatura íntegra?}
  O -- sim --> P[Plano]
  O -- não --> B[Procurar original por hash]
  B -- verificado --> P
  B -- não achado --> X[Excluir e explicar]
  P --> A[Usuário confirma]
  A --> T[Preparar tudo]
  T --> V[Verificar de novo]
  V --> K[Publicar em grupo]
  K -- falha --> D[Desfazer]
```

| Etapa | Regra |
| --- | --- |
| Ler | Só leitura, com limite de tamanho, quantidade e expansão. Recusa caminho absoluto, `..` e link. Nenhum script ou binário do ZIP roda |
| Classificar | Instalável, recuperável por original, fornecido pelo Aether, configuração de sistema ou sem suporte. Toda exclusão tem motivo |
| Procurar original | Só com consentimento, mostrando origem e tamanho. Pacote, versão, SHA-256 do ponteiro e signatário da v1 precisam coincidir, e a v2/v3 precisa passar |
| Dependências | `sharedUserId`, biblioteca estática com versão exata, `uses-library`, splits, API e arquitetura. A dependência do Play Services não aparece no manifesto e vira aviso |
| Plano | Mostra apps, versões, espaço, permissões negadas e perdas. A confirmação vale para o hash do plano |
| Publicar | Diário em disco. Ou o conjunto inteiro entra, ou volta ao estado anterior, inclusive após queda |
| Atualizar | Mesmo signatário ou rotação válida, sem downgrade. Uma distribuição nova gera outro plano |
| Reverter | Código e dados voltam juntos, por cópia APFS feita antes. Código antigo sobre dados novos é recusado |

Donos, conforme o [RULES.md](../../RULES.md): leitura de lzip e tar em `shared`; formatos, classificação e dependências em `subsystems/android/package`; plano e transação em `core/app`; CLI e Settings só chamam o Core.

CLI proposta: `aether gapps inspect`, `plan`, `import`, `list`, `rollback` e `remove`. O Settings chama esses comandos, com a mesma confirmação.

## 9. Play Services sem privilégio: o que o GrapheneOS faz

Lido no código, ramo `17-qpr2`: [ganchos do framework](https://github.com/GrapheneOS/platform_frameworks_base/tree/17-qpr2/core/java/com/android/internal/gmscompat) e o app GmsCompat. É referência de comportamento. Nada será portado.

Em regra ele **não concede** as permissões privilegiadas. Adapta o que o app vê ao ser recusado. A exceção lida é `USE_ICC_AUTH_WITH_DEVICE_IDENTIFIER`, que o usuário liga por opção. O app GmsCompat vem na imagem e faz algumas operações em nome do Play Services.

| Problema | Causa raiz | Android com GMS na imagem | GrapheneOS | Só por ser um Android completo? | No Aether |
| --- | --- | --- | --- | --- | --- |
| Chamada privilegiada recusada | O código do Google não espera `SecurityException` | Tem a permissão | Ao receber a exceção, troca a resposta por vazio, nulo ou falso, em lista por classe e método | Não | O serviço é nosso. Cada operação responde o que o contrato prevê para quem não tem acesso. Sem lista por app e sem resposta neutra geral |
| Serviço de sistema ausente | O app testa se é nulo | Existe | Esconde quatro serviços que o app já testa | Sim, lá o serviço existe | `getSystemService` já devolve nulo para o que não publicamos |
| `gservices` e permissão `READ_GSERVICES` | Todo app do Google lê essas configurações | Services Framework, ou o Play Services desde o Android 15 | Provedor próprio, permissão declarada em app da imagem por causa da ordem de instalação | A ordem de instalação, sim. O provedor, não | Quem oferece é o provedor instalado. **Falha nossa hoje:** ver seção 11 |
| Recursos que dependem de privilégio | Ligados por configuração do servidor | Funcionam | Força o valor padrão de algumas configurações | Não | Não alterar por padrão. Decidir por caso, com prova |
| O app verifica a própria permissão | Teste antes de agir | Tem | Finge que tem, durante uma chamada, para serviços listados | Não | Não adotar. Mentir sobre permissão muda o resultado observável. Registrar cada caso |
| Módulos Dynamite | O código fica nos dados do Play Services | SELinux e permissões de arquivo permitem | Serviço de arquivos que entrega descritores abertos | Não | A sessão já entrega código de outro app por descritor. Estender só para leitura, com W^X |
| Processo congelado perde notificações | O sistema congela app em segundo plano | Isento | Mantém um serviço ligado ao processo principal | Sim | Não precisa de residente. Um evento de rede ou alarme acorda o provedor |
| Play Store instala sem perguntar | Usa permissão de instalador | Tem | Pede confirmação ao usuário | Não | Já temos sessão de instalação com confirmação do macOS |
| Aparência de app do sistema | A biblioteca cliente só confia em GMS da imagem | É da imagem | Marca `FLAG_SYSTEM` na resposta, para o Play Services e seus clientes | Não | Em aberto. Altera identidade observável e exige decisão própria |
| Services Framework ausente | Migração de banco na primeira abertura | Presente | Devolve o contexto do próprio Play Services | Não | Provar primeiro com o Services Framework original instalado |

A identidade no GrapheneOS vem de pacote, versão mínima e certificado conhecido, e a camada só liga para app **não** privilegiado. No Aether a assinatura já é verificada na instalação.

## 10. `sharedUserId` e rotação de assinatura no Android 15 r1

| Regra | Origem |
| --- | --- |
| Entrar no grupo exige certificado compatível com o dos membros. A linhagem precisa dar a capacidade `SHARED_USER_ID` ao certificado antigo | `SigningDetails.canJoinSharedUserId`, `ReconcilePackageUtils` |
| Atualizar com certificado rotacionado exige `INSTALLED_DATA` | `PackageManagerServiceUtils.verifySignatures` |
| Voltar a um certificado antigo exige `ROLLBACK` | Idem |
| Com `sharedUserMaxSdkVersion` abaixo da API do aparelho, a **instalação nova ignora o grupo** e recebe UID próprio | `ParsingPackageUtils`, `InstallPackageHelper` |
| Um app instalado não troca de grupo nem volta a um que deixou | `InstallPackageHelper` |

**Duas consequências.**

1. O Aether aceita atualização se a linhagem nova contiver o certificado antigo, **sem conferir `INSTALLED_DATA`** (`signers_compatible`, em `visual/container.rs`). É mais permissivo que o Android. A instalação ainda recusa rotação, mas a regra precisa ser corrigida antes de aceitá-la. Vai na [AET-235](../../tasks/235-identidade-compartilhada.md).
2. Comentários no código do GrapheneOS indicam que, desde o Android 15, o Services Framework não executa código e o Play Services pode sair do grupo. **Hipótese:** nas versões atuais o `sharedUserId` não bloqueia. Só o manifesto do APK atual confirma.

O suporte precisa ser genérico: grupo por nome e certificado, sem nome de pacote do Google.

## 11. O que nos trava hoje

| Falha | Causa | Tarefa |
| --- | --- | --- |
| Play Store original não passa do início | A sessão de fundo só procura provedor no processo da tela inicial. No microG ele está em outro | [AET-234](../../tasks/234-provedor-sob-demanda.md) |
| Token demora 10,9 s | Sobe dois processos em vez de um e reinspeciona o APK de 108 MB em três processos | AET-234 |
| Drive original não abre | Bibliotecas de 4 KiB e `extractNativeLibs=false`. A regra atual só aceita usar direto do APK se estiverem alinhadas a 16 KiB | [AET-236](../../tasks/236-bibliotecas-4k-sem-extracao.md) |
| Gmail original, Play Services e Services Framework | Rotação e `sharedUserId` | AET-235 |

**De onde vêm os 13 s.** Remedido em 10,91 s de mediana, N=3. [Tabela](../../tasks/evidencias/231/README.md#espera-do-pedido-de-token).

| Origem | Tempo | Parte |
| --- | ---: | ---: |
| QuickCore: criar a sessão e preparar os processos | 8,41 s | 77% |
| ART, framework e início do app, nos dois processos | 1,93 s | 18% |
| Rede | 0,44 s | 4% |
| microG | 0,22 s | 2% |

As partes são medianas somadas por origem. O IPC não aparece como custo próprio relevante: o microG recebe o pedido e o manda à rede em 0,22 s. Falta separar o que há dentro dos 8,41 s.

**Trabalho a eliminar**, em ordem de efeito esperado:

1. Processo da tela inicial numa sessão que não mostra tela. O Android inicia só o processo do componente pedido. Efeito esperado até 3,4 s, a provar.
2. Reinspeção do mesmo APK por processo. A verificação do arquivo executado continua obrigatória ([ADR 094](../decisions/decisoes.md#adr-094--tentativa-de-abertura-por-identidade-da-sessão)). A questão é fazê-la uma vez por sessão, sobre o mesmo descritor.
3. Sessão reaberta a cada nova tentativa do cliente, como nas sete da Play Store.
4. Carregar módulos Dynamite só quando um app os pedir.

## 12. MindTheGapps para Android 15

Fonte [vendor_gapps](https://gitlab.com/MindTheGapps/vendor_gapps), ramo `vic`, commit `e14b2276` de 13/09/2026. Ainda recebe mudanças, mas **os três componentes centrais são de setembro de 2024**.

| Componente | Bytes | SHA-256 publicado |
| --- | ---: | --- |
| Play Services | 168.192.577 | `38eb121872076788b3e2cba8006032ca4eaee569514403cf159d49f47a526d4d` |
| Play Store | 79.449.783 | `63192a372c0f5ff74219872a472371fb0d2eb5f7bf719d890bb8213d2ade6a9f` |
| Services Framework | 5.335.582 | `748a7b1eb1edf2ca7928fe9f1e1f69df16f913755da7b657e62f38a55f0bbff7` |

- Somam 253 MB, metade do ZIP de 507 MB, e podem ser obtidos separados.
- O build copia os APKs. Não achei reescrita. A assinatura só se prova com o arquivo.
- O README diz que parte dos APKs vem do APKMirror e não de imagem oficial. A origem declarada não basta: vale a assinatura.
- Não traz Drive nem Gmail. Eles viriam pela própria Play Store.
- O instalador roda como root, apaga apps existentes e oferece peças opcionais. Nada disso será executado.

## Não verificado

- Assinatura dos APKs de MindTheGapps, NikGapps e BiTGApps.
- Por que 26 APKs sem bibliotecas perderam o bloco.
- Play Services original no Aether, e qualquer tela da Play Store original.
- Se as versões de 2022 ainda são aceitas pelos servidores do Google.
- Memória e processador do Play Services original.
- `sharedUserId` nas versões atuais do Play Services.
- Assinatura, `sharedUserId` e versão dos três APKs centrais do MindTheGapps.
- Quanto dos 8,41 s é reinspeção do APK.
