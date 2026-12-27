# AET-226 — WebView sobre o WebKit do macOS

**Estado** · Investigação feita em 27/12/2026. Implementação aprovada pelo mantenedor em 27/12/2026 e em andamento, no laboratório. Marco M07.5, trazida da [AET-181](181-web-integracao.md), que continua no M16 com o resto da integração web.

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

## Desenho

Decisão e alternativas na [ADR 114](../docs/decisions/decisoes.md#adr-114--webview-sobre-o-webkit-do-macos).

| Parte | Onde | O que faz |
| --- | --- | --- |
| Provedor | `src/subsystems/android/web/provider` | Pacote `dev.aether.webview`, sem tela e sem permissão, construído do código do repositório. Suas classes rodam no processo do app |
| Registro | `facades`, `package/authority` | `webviewupdate` responde o provedor. `android.software.webview` só existe com o provedor instalado e conferido por SHA-256 |
| Canal | `src/subsystems/android/web` | Serviço Binder `aether_webview`. Mensagens numa só direção, em ordem, com tipo, página, pedido e JSON. Texto longo vai em pedaços |
| Janela | `src/platforms/macos/web_pages.swift` | `aether-web.dylib`, com o `WKWebView` dentro da janela do app. A janela só abre a biblioteca no primeiro uso |

- **Espera.** Uma leitura síncrona, como `getCookie`, espera no app. A autoridade da sessão nunca espera. Se a janela acabar, quem espera recebe vazio.
- **Ponte.** O objeto do app vira um objeto da página. A chamada usa `prompt()` com um prefixo secreto por página, e o app responde por reflexão só a métodos com `@JavascriptInterface`.
- **Rede.** Sem `INTERNET`, a página da rede é recusada antes do WebKit e bloqueada dentro dele. `file:` é recusado.
- **O próprio Mac.** `localhost` e os endereços de loopback são recusados em qualquer escrita (`0x7f.1`, um número só, IPv6). Um nome público que resolve para o Mac não é coberto quando o app tem `INTERNET`.
- **Dados.** Descartáveis: acabam com a janela. Guardar por app fica para depois.
- **Limites conhecidos.** A página fica acima dos diálogos do app. Desenhar a página num `Canvas`, `postWebMessage`, escolha de arquivos, baixar arquivos e serviço em segundo plano não são atendidos nesta versão.

### Matriz da primeira bateria

| Caso | Esperado |
| --- | --- |
| Página local por `loadDataWithBaseURL` | `onPageStarted`, `onPageFinished`, título e conteúdo na tela |
| Clique e texto na página | O app recebe os dois pela ponte |
| Ponte nos dois sentidos | Texto, número e booleano; `evaluateJavascript` devolve JSON |
| Voltar | `canGoBack`, `goBack` e a página anterior |
| Cookie | O app lê o que gravou, e o apagar funciona |
| Mudar tamanho e esconder | A página acompanha a área da `WebView` |
| Fechar | Sem processo de página sobrando |
| Negativo: sem `INTERNET` | Erro de rede, nenhuma conexão |
| Negativo: `file:` | Recusado |
| Negativo: método sem `@JavascriptInterface` | Indefinido na página |
| Negativo: cookie de outro app | Vazio |
| Negativo: sem provedor instalado | Igual a hoje |

## Resultado até aqui

27/12/2026, sem abrir janela nem app. O mantenedor usava o Mac.

- **Biblioteca do WebKit**, por [`library.swift`](../tests/fixtures/web-probe/library.swift), que fala com ela pelo canal: 71 de 71. Carga, título, ponte, peças longas, posição, histórico, `file:`, cookies, diálogo, JavaScript desligado, loopback e app sem `INTERNET`.
- **Sessão**: 117 testes unitários dos módulos afetados, com os do canal e dos dois serviços. Sem provedor, a resposta é a de um aparelho sem WebView. Outro UID não fala com as páginas.
- **App de teste** em [`webview-probe`](../tests/fixtures/webview-probe), nas versões com e sem `INTERNET`: compila. **Ainda não foi executado.**

O teste achou dois defeitos, já corrigidos:

- A navegação para `127.0.0.1` era bloqueada, mas o WebKit já tinha conectado ao servidor local. Agora nenhuma de 14 formas de pedido chega a ele.
- Sem `INTERNET`, a página que o próprio app escreve era recusada por causa do endereço que ela declara. Os casos passavam sobre uma página vazia, e por isso o teste agora confere o conteúdo antes.

**Falta.** Tudo que depende de app aberto: carga das classes do provedor no processo do app, UID de quem responde, posição na janela, clique, digitação, fechamento, custo para app sem `WebView` e microG.

## Critérios de aceite

- [ ] Página local em app de teste: carregar, clicar, digitar, voltar e ponte JavaScript nos dois sentidos.
- [ ] Negativos: app sem `INTERNET`, esquema recusado, cookie de outro app e método não atendido.
- [ ] Página acompanha tamanho, rolagem, foco e fechamento da janela.
- [ ] App que não usa `WebView` abre sem processo nem custo novo, medido antes e depois.
- [ ] microG chega à página de login. O login é feito pelo mantenedor.
- [ ] Markor abre a prévia.
- [ ] Avaliar no [Settings](182-configuracoes-android.md) a limpeza dos dados da web por app.
- [x] ADR com a escolha. [ADR 114](../docs/decisions/decisoes.md#adr-114--webview-sobre-o-webkit-do-macos).
