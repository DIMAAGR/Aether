# Ecossistema Google no Aether · levantamento

Fase 1 da [AET-187](../../tasks/187-ecossistema-google.md). Primeira parte, 23/12/2026. Só leitura e medição, sem implementação. O M07 continua aberto.

## O que muda o plano

1. **Falta uma peça anterior ao Google.** O Google Play Services é um app separado, chamado pelos outros com `bindService`. No QuickCore um serviço de outro pacote ou processo não existe ([services.rs](../../src/subsystems/android/activity/authority/services.rs), linha 2). Os três caminhos dependem disso.
2. **O microG esbarra no limite de assinatura.** A biblioteca do Google dentro do app confere a assinatura do Play Services. Por isso o microG pede *signature spoofing*, em que o sistema informa a assinatura do Google no lugar da dele ([wiki do microG](https://github.com/microg/GmsCore/wiki/Signature-Spoofing)). O pedido do mantenedor proíbe falsificar assinatura.
3. **O Play Services original roda sem privilégio.** O GrapheneOS o instala como app comum, com uma camada que o adapta ao sandbox, e informa compatibilidade quase completa, inclusive Play Store, compras e módulos Dynamite ([GrapheneOS](https://grapheneos.org/usage#sandboxed-google-play)). É afirmação do projeto, não medida aqui.
4. **A coorte atual quase não testa isso.** Dos 100 APKs auditados, 2 têm código do GMS na [matriz](../../tasks/evidencias/154/auditoria/matriz-resumo.tsv): Organic Maps e Fennec. São precisos apps próprios de teste.

## Fatos medidos

| Fato | Evidência |
| --- | --- |
| Uptodown e Material Files trazem GMS e Firebase, e os outros 6 apps instalados não | Busca de `com/google/android/gms` e `com/google/firebase` nos DEX dos 8 APKs |
| As duas cópias da biblioteca têm mensagens distintas para Play Services ausente e para assinatura inválida | Textos `they are missing` e `signature is invalid` nos DEX |
| `IAccountManager` e `ILocationManager` respondem como aparelho sem contas e sem localização | [absent.rs](../../src/subsystems/android/facades/absent.rs) |
| Não há `IWebViewUpdateService` em `src/` | Busca no código |
| O microG declara 72 serviços, 8 provedores, 10 receptores, 43 telas e os processos `:persistent` e `:ui` | [Manifesto](https://raw.githubusercontent.com/microg/GmsCore/master/play-services-core/src/main/AndroidManifest.xml), lido em 23/12/2026 |

## Capacidades

Coluna do microG conforme a [página de estado do projeto](https://github.com/microg/GmsCore/wiki/Implementation-Status), editada em 15/05/2025. Pode estar desatualizada. A última coluna é leitura do Aether, não prova.

| Capacidade | microG | Onde se resolve |
| --- | --- | --- |
| Contas e login | Parcial | AccountManager local. Login exige servidor do Google |
| Firebase Cloud Messaging | Completo | Serviço entre apps, rede e segundo plano. Servidor do Google |
| Localização (Fused) | Completo | Provedor local sobre o macOS, [AET-179](../../tasks/179-localizacao-mapas.md) |
| Mapas v2 | Quase todo | Renderização local, dados por rede |
| Cast | Parcial | Rede local e aparelho externo |
| Play Games | Parcial | Servidor do Google |
| ML Kit e Vision | Só código de barras | Módulos baixados ou modelo embutido no app |
| Geofencing, Fitness, Wearable, Nearby | Ausentes | Sem provedor aberto |
| Play Billing | Fora da página | Play Store original e conta. Compra é ação do usuário |
| Play Integrity | Quase todo | Ver abaixo |
| WebView, Cronet e Chromium | Não se aplica | [AET-181](../../tasks/181-web-integracao.md), M16 |
| Wallet, NFC, telefonia e DRM | Fora da página | Hardware ou certificação ausentes. Recusa declarada |

**Play Integrity.** O veredito é do servidor do Google. `MEETS_DEVICE_INTEGRITY` e `MEETS_STRONG_INTEGRITY` pressupõem aparelho certificado, e `MEETS_VIRTUAL_INTEGRITY` é do Google Play Games para PC ([documentação](https://developer.android.com/google/play/integrity/verdicts)). O Aether deve aceitar o veredito que vier. Apps que o exigem ficam declarados como incompatíveis.

**Licença.** O microG usa Apache 2.0. Os apps do Google exigem acordo próprio, separado da compatibilidade com o Android ([AOSP](https://source.android.com/docs/compatibility/overview)). O Aether não os distribui. Os [termos do Google Play](https://play.google.com/about/play-terms/), lidos em 23/12/2026, dizem que os serviços do sistema do Google são fornecidos em aparelhos Android certificados e pedem um dispositivo compatível. Não encontrei proibição expressa de outro ambiente, nem autorização. **Continua em aberto** e pede leitura jurídica antes de oferecer o recurso ao público.

## Apps que existem hoje

Página de cada app na loja dos Estados Unidos em 23/12/2026 ([lista](../../tasks/evidencias/187/disponibilidade.tsv), [programa](../../tasks/evidencias/187/disponibilidade.py)). Mostra que o app está publicado, não que roda no Aether.

| Grupo | Publicados | Observação |
| --- | ---: | --- |
| A · Básicos | 10 de 10 | |
| B · Produtividade | 10 de 10 | |
| C · Multimídia | 7 de 7 | |
| D · Navegação | 4 de 5 | Street View não tem página. Sai da lista |
| E · Web e IA | 6 de 6 | Lens sem atualização desde 05/08/2025. O pacote do NotebookLM aparece como Gemini Notebook |
| F · Comunicação | 8 de 8 | Fitbit aparece como Google Health |
| G · Infraestrutura | 4 de 6 | Play Store e Services Framework não têm página, pois acompanham o aparelho |

São 49 de 52 pacotes. Calculator, Clock e Tasks são bons primeiros candidatos por serem simples. É hipótese até conferir as dependências nos APKs.

## Os três caminhos

| Critério | 1. Originais, trazidos pelo usuário | 2. microG | 3. Contratos em Rust |
| --- | --- | --- | --- |
| Cobertura esperada | Maior | Média | Pequena, por operação |
| Assinatura | Verdadeira | Precisa ser informada como a do Google | O app chama o pacote do Google, então tem o mesmo problema |
| Manutenção | Acompanhar mudanças do Google | Do projeto microG | Toda do Aether |
| Memória no Mac de 8 GB | Provavelmente a maior, a medir | A medir | A menor |
| Privacidade | Código do Google em sandbox, com as permissões dadas | Código aberto, com a mesma rede do Google | Local |
| Licença | Termos do Google, em aberto | Apache 2.0 | Própria |
| Respeita os limites do pedido | Sim, sem distribuição | Não, enquanto exigir a assinatura trocada | Sim nos contratos do Android. Não ao imitar o pacote do Google |

**Decisão posterior, 23/12/2026.** O mantenedor escolheu o microG, com a exceção de assinatura no [ADR 104](../decisions/decisoes.md#adr-104--provedor-dos-serviços-google). O texto abaixo é a recomendação anterior.

**Recomendação.** Caminho 1 como provedor opcional, sem privilégio, e caminho 3 só para contratos do próprio Android: contas, localização, notificações e serviços entre apps. O microG fica fora enquanto valer o limite de assinatura. Proposta no [ADR 104](../decisions/decisoes.md#adr-104--provedor-dos-serviços-google).

## Ordem

1. [AET-200](../../tasks/200-servicos-entre-apps.md): um app chama o serviço e o provedor de outro.
2. [AET-201](../../tasks/201-contas-locais.md): contas locais, com autenticador próprio de teste.
3. Linha de base com 1, 2, 5 e 10 apps, antes de qualquer componente do Google.
4. Tarefas do provedor, depois da decisão do ADR 104 e da resposta sobre os termos.

## Falta nesta fase

- Obter APKs originais com autorização do mantenedor e ler as dependências de cada um.
- Parecer sobre os termos em ambiente não certificado.
- Mapear no Play Services original os serviços pedidos ao sistema.
- Medir a linha de base.
