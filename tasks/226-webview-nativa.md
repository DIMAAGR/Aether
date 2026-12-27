# AET-226 — WebView sobre o WebKit do macOS

**Estado** · Investigação feita em 27/12/2026. Implementação aguarda aprovação do mantenedor. Marco M07.5, trazida da [AET-181](181-web-integracao.md), que continua no M16 com o resto da integração web.

**Motivo** · O login do Google no microG cria uma `WebView` e o app fecha. [Evidência](evidencias/201/microg-login-sem-webview.txt). Bloqueia a [AET-201](201-contas-locais.md).

## O que o login precisa

Lido no [`LoginActivity`](https://github.com/microg/GmsCore/blob/v0.3.19.252432/play-services-core/src/main/java/org/microg/gms/auth/login/LoginActivity.java) do microG:

- abrir `accounts.google.com/EmbeddedSetup` com JavaScript;
- responder às chamadas que a página faz ao objeto `mm`, na mesma instrução;
- ao fim, ler o cookie `oauth_token`, que o microG troca pela conta.

## Caminhos comparados

| Caminho | Resultado |
| --- | --- |
| Navegador padrão | Abre a página, mas não conclui. O cookie fica no navegador, o objeto `mm` não existe nele e a página não tem endereço de volta para o app. Ler os cookies do navegador do usuário está fora de questão |
| **WebKit do macOS** em janela do Aether | Recomendado. Provado abaixo o que era incerto |
| WebView do Android | Extraída da imagem local, não executada. Chromium 124.0.6367.219, 208 MB em dois APKs, biblioteca de 134 MB alinhada a 16 KiB. Os renderizadores são serviços isolados e externos, com biblioteca estática compartilhada. É do Google e não pode ser redistribuída sem avaliação. Fica como reserva |

## Provado em 27/12/2026

Sem conta, sem janela e com armazenamento descartável. macOS 27.0, M3.

- O Google serviu a página de login completa ao WebKit (HTTP 200), com o agente do microG e também com o do Mac. [Imagem](evidencias/226/login-no-webkit.png).
- A página chamou `mm` 27 vezes, incluindo `showView`.
- O host lê os cookies da página por `WKHTTPCookieStore`.
- O host responde ao JavaScript na mesma instrução, inclusive quando a resposta demora 50 ms. Custo de 0,036 ms por chamada, em uma rodada.
- Memória em uma página local simples, em uma rodada: cerca de 22 MB nos três processos do WebKit.

Provas em [`tests/fixtures/web-probe`](../tests/fixtures/web-probe).

**Não provado.** Login até o fim, verificação em duas etapas, chaves de acesso, chegada do `oauth_token` e memória da página do Google. O Google pode recusar depois do e-mail.

## Proposta

1. **No Android.** O sistema anuncia `android.software.webview` e entrega um provedor do Aether no lugar do Chromium. As classes `WebViewFactoryProvider`, `WebViewProvider`, `WebSettings` e `CookieManager` são contratos do Android 15 r1, com cerca de 300 métodos. O que não for atendido responde com erro claro, sem fingir. Nada por nome de pacote.
2. **No Mac.** Um processo próprio, aberto sob demanda, cuida do `WKWebView`. A página aparece na área da `WebView` dentro da janela do app.
3. **Isolamento.** Dados separados por aplicativo. O app só recebe o que o Android daria: cookies da própria `WebView`, eventos e respostas da ponte. App sem permissão `INTERNET` não carrega página da rede.
4. **Senha.** É digitada na página do Google, dentro do WebKit. O Aether não a registra em log nem evidência.

## Critérios de aceite

- [ ] Página local em app de teste: carregar, clicar, digitar, voltar e ponte JavaScript nos dois sentidos.
- [ ] Negativos: app sem `INTERNET`, esquema recusado, cookie de outro app e método não atendido.
- [ ] Página acompanha tamanho, rolagem, foco e fechamento da janela.
- [ ] App que não usa `WebView` abre sem processo nem custo novo, medido antes e depois.
- [ ] microG chega à página de login. O login é feito pelo mantenedor.
- [ ] Markor abre a prévia.
- [ ] Avaliar no [Settings](182-configuracoes-android.md) a limpeza dos dados da web por app.
- [ ] ADR com a escolha.
